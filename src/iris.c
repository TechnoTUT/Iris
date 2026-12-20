// iris: receives Art-Net (ArtDmx) on UDP and sends one universe as
// DMX512 on a UART that drives an RS-485 transmitter.
//
//   iris -d /dev/ttyS2 -u 0
//
// Linux only (uses termios2 for the 250000 baud rate and the break ioctls).
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <getopt.h>
#include <ifaddrs.h>
#include <net/if.h>
#include <netinet/in.h>
#include <poll.h>
#include <sched.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

#include <asm/termbits.h> // struct termios2; do not include <termios.h> too

#define ARTNET_PORT 6454
#define OP_POLL 0x2000
#define OP_POLLREPLY 0x2100
#define OP_DMX 0x5000
#define POLLREPLY_LEN 239

#define DMX_BAUD 250000
#define BREAK_BAUD 90909 // one 0x00 byte = 99us low + 11us high (break + MAB)

struct cfg {
	const char *dev;
	int universe; // 15-bit Art-Net Port-Address
	int rate_hz;
	int channels; // 1..512 sent per frame
	int break_us;
	int mab_us;
	int baud_break; // 1: make the break with a slow 0x00 byte, 0: TIOCSBRK
	int timeout_s; // 0: hold the last frame when Art-Net stops
	int rt_prio; // 0: normal scheduling
	int port;
	const char *name;
	int verbose;
	const char *shm; // NULL: drive the UART here; else publish for the small core
};

// Frame handed to the Duo's small core, which drives the UART (duo-asp3). The
// block is in the memory reserved for that core. seq is odd while data changes.
// The same layout is in smallcore/duo/dmx/src/lib.rs.
#define SHM_PHYS 0x83ffe000UL
#define SHM_SIZE 4096
#define SHM_MAGIC 0x31584d44U // "DMX1"

struct shm_block {
	volatile uint32_t magic;
	volatile uint32_t seq;
	volatile uint32_t channels;
	volatile uint32_t reserved;
	volatile uint32_t data[128]; // 512 channels, little-endian
};

static volatile sig_atomic_t g_stop;
static void on_signal(int s) { (void)s; g_stop = 1; }

static int64_t now_ns(void)
{
	struct timespec ts;
	clock_gettime(CLOCK_MONOTONIC, &ts);
	return (int64_t)ts.tv_sec * 1000000000 + ts.tv_nsec;
}

static void sleep_until(int64_t t_ns)
{
	struct timespec ts = { t_ns / 1000000000, t_ns % 1000000000 };
	while (clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &ts, NULL) == EINTR && !g_stop)
		;
}

// ---- UART --------------------------------------------------------------

static int set_baud(int fd, int baud, int two_stop_bits)
{
	struct termios2 t;
	if (ioctl(fd, TCGETS2, &t) < 0)
		return -1;
	t.c_iflag = 0;
	t.c_oflag = 0;
	t.c_lflag = 0;
	t.c_cflag = BOTHER | CS8 | CLOCAL | CREAD | (two_stop_bits ? CSTOPB : 0);
	t.c_ispeed = t.c_ospeed = baud;
	return ioctl(fd, TCSETS2, &t);
}

static int uart_open(const char *dev)
{
	int fd = open(dev, O_WRONLY | O_NOCTTY);
	if (fd < 0) {
		fprintf(stderr, "open %s: %s\n", dev, strerror(errno));
		return -1;
	}
	if (set_baud(fd, DMX_BAUD, 1) < 0) {
		fprintf(stderr, "set %d baud on %s: %s\n", DMX_BAUD, dev, strerror(errno));
		close(fd);
		return -1;
	}
	return fd;
}

static void write_all(int fd, const uint8_t *p, size_t n)
{
	while (n > 0) {
		ssize_t w = write(fd, p, n);
		if (w < 0) {
			if (errno == EINTR || errno == EAGAIN)
				continue;
			perror("write");
			return;
		}
		p += w;
		n -= (size_t)w;
	}
}

static void drain(int fd) { ioctl(fd, TCSBRK, 1); }

// One DMX frame: break, mark after break, start code 0, then the channels.
static void send_frame(int fd, const struct cfg *c, const uint8_t *dmx)
{
	uint8_t buf[513];

	buf[0] = 0; // start code
	memcpy(buf + 1, dmx, c->channels);

	if (c->baud_break) {
		const uint8_t zero = 0;
		set_baud(fd, BREAK_BAUD, 0);
		write_all(fd, &zero, 1);
		drain(fd);
		set_baud(fd, DMX_BAUD, 1);
	} else {
		ioctl(fd, TIOCSBRK, 0);
		sleep_until(now_ns() + (int64_t)c->break_us * 1000);
		ioctl(fd, TIOCCBRK, 0);
		sleep_until(now_ns() + (int64_t)c->mab_us * 1000);
	}
	write_all(fd, buf, (size_t)c->channels + 1);
	drain(fd);
}

// The block at SHM_PHYS of /dev/mem, or at the start of a regular file (tests).
static struct shm_block *shm_open_block(const char *path)
{
	int fd = open(path, O_RDWR | O_SYNC);
	struct stat st;
	off_t off = 0;
	void *m;

	if (fd < 0 || fstat(fd, &st) < 0) {
		perror(path);
		return NULL;
	}
	if (S_ISCHR(st.st_mode))
		off = SHM_PHYS;
	else if (ftruncate(fd, SHM_SIZE) < 0) {
		perror("ftruncate");
		return NULL;
	}
	m = mmap(NULL, SHM_SIZE, PROT_READ | PROT_WRITE, MAP_SHARED, fd, off);
	close(fd);
	if (m == MAP_FAILED) {
		perror("mmap");
		return NULL;
	}
	return m;
}

// Word accesses only: the mapping is uncached.
static void shm_publish(struct shm_block *b, const struct cfg *c, const uint8_t *dmx)
{
	uint32_t seq = b->seq | 1U;

	b->seq = seq;
	__sync_synchronize();
	b->channels = (uint32_t)c->channels;
	for (int i = 0; i < 128; i++) {
		uint32_t w;

		memcpy(&w, dmx + 4 * i, 4);
		b->data[i] = w;
	}
	__sync_synchronize();
	b->seq = seq + 1U;
	b->magic = SHM_MAGIC;
}

// ---- Art-Net -----------------------------------------------------------

static const uint8_t ARTNET_ID[8] = "Art-Net";

static void fill_text(uint8_t *dst, size_t n, const char *s)
{
	size_t l = strlen(s);

	memset(dst, 0, n);
	memcpy(dst, s, l < n ? l : n - 1);
}

static size_t build_poll_reply(uint8_t *r, const struct cfg *c, uint32_t ip_be, int packets_ok)
{
	char report[64];

	memset(r, 0, POLLREPLY_LEN);
	memcpy(r, ARTNET_ID, 8);
	r[8] = OP_POLLREPLY & 0xff;
	r[9] = OP_POLLREPLY >> 8;
	memcpy(r + 10, &ip_be, 4);
	r[14] = c->port & 0xff; // Art-Net port, little endian
	r[15] = c->port >> 8;
	r[17] = 1; // firmware version
	r[18] = (c->universe >> 8) & 0x7f; // NetSwitch
	r[19] = (c->universe >> 4) & 0x0f; // SubSwitch
	r[23] = 0xd2; // Status1: indicators normal, port-address by programming
	r[24] = 0xff; // ESTA manufacturer 0x7ff0: prototype / not registered
	r[25] = 0x7f;
	fill_text(r + 26, 18, c->name);
	fill_text(r + 44, 64, "dmx-gateway Art-Net to DMX512 (TechnoTUT)");
	snprintf(report, sizeof report, "#0001 [%04d] %s", packets_ok, "OK");
	fill_text(r + 108, 64, report);
	r[173] = 1; // NumPorts
	r[174] = 0x80; // port 1: output, DMX512
	r[182] = 0x80; // GoodOutputA: data is being transmitted
	r[190] = c->universe & 0x0f; // SwOut
	r[200] = 0x00; // Style: StNode
	r[212] = 0x0e; // Status2: DHCP-capable, 15-bit port-address
	return POLLREPLY_LEN;
}

static uint32_t first_ipv4(void)
{
	struct ifaddrs *ifa, *p;
	uint32_t ip = 0;

	if (getifaddrs(&ifa) < 0)
		return 0;
	for (p = ifa; p; p = p->ifa_next) {
		if (!p->ifa_addr || p->ifa_addr->sa_family != AF_INET || (p->ifa_flags & IFF_LOOPBACK))
			continue;
		ip = ((struct sockaddr_in *)p->ifa_addr)->sin_addr.s_addr;
		break;
	}
	freeifaddrs(ifa);
	return ip;
}

static int udp_open(int port)
{
	int fd = socket(AF_INET, SOCK_DGRAM | SOCK_CLOEXEC, 0), one = 1;
	struct sockaddr_in a = { .sin_family = AF_INET, .sin_port = htons(port), .sin_addr.s_addr = htonl(INADDR_ANY) };

	if (fd < 0)
		return -1;
	setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one);
	setsockopt(fd, SOL_SOCKET, SO_BROADCAST, &one, sizeof one);
	if (bind(fd, (struct sockaddr *)&a, sizeof a) < 0) {
		fprintf(stderr, "bind udp/%d: %s\n", port, strerror(errno));
		close(fd);
		return -1;
	}
	return fd;
}

// ---- main --------------------------------------------------------------

static void usage(const char *a0)
{
	fprintf(stderr,
		"usage: %s [options]\n"
		"  -d DEV    UART that drives the RS-485 transmitter (default /dev/ttyS2)\n"
		"  -u N      Art-Net Port-Address to output, 0..32767 (default 0)\n"
		"  -r HZ     DMX frame rate, 1..44 (default 40)\n"
		"  -c N      channels sent per frame, 24..512 (default 512)\n"
		"  -B US     break length in us, at least 88 (default 120)\n"
		"  -M US     mark after break in us, at least 8 (default 16)\n"
		"  -b        make the break with a slow 0x00 byte instead of TIOCSBRK\n"
		"  -t SEC    send zeros when no Art-Net arrives for SEC seconds (default: hold)\n"
		"  -R PRIO   use SCHED_FIFO with this priority (1..99)\n"
		"  -p PORT   UDP port (default 6454)\n"
		"  -n NAME   node short name in ArtPollReply (default dmx-gateway)\n"
		"  -v        log to stderr\n"
		"  -S PATH   do not drive a UART: hand the frames to the Duo's small core\n"
		"            through shared memory (PATH is /dev/mem); -B, -M and -b are unused\n",
		a0);
}

int main(int argc, char **argv)
{
	struct cfg c = { "/dev/ttyS2", 0, 40, 512, 120, 16, 0, 0, 0, ARTNET_PORT, "dmx-gateway", 0, NULL };
	uint8_t dmx[512] = { 0 }, pkt[1024], reply[POLLREPLY_LEN];
	int opt, uart, sock, packets = 0;
	struct shm_block *block = NULL;
	int64_t next_frame, last_rx;

	while ((opt = getopt(argc, argv, "d:u:r:c:B:M:bt:R:p:n:S:vh")) != -1) {
		switch (opt) {
		case 'd': c.dev = optarg; break;
		case 'u': c.universe = atoi(optarg); break;
		case 'r': c.rate_hz = atoi(optarg); break;
		case 'c': c.channels = atoi(optarg); break;
		case 'B': c.break_us = atoi(optarg); break;
		case 'M': c.mab_us = atoi(optarg); break;
		case 'b': c.baud_break = 1; break;
		case 't': c.timeout_s = atoi(optarg); break;
		case 'R': c.rt_prio = atoi(optarg); break;
		case 'p': c.port = atoi(optarg); break;
		case 'n': c.name = optarg; break;
		case 'v': c.verbose = 1; break;
		case 'S': c.shm = optarg; break;
		default: usage(argv[0]); return opt == 'h' ? 0 : 2;
		}
	}
	if (c.universe < 0 || c.universe > 32767 || c.rate_hz < 1 || c.rate_hz > 44 ||
	    c.channels < 24 || c.channels > 512 || c.break_us < 88 || c.mab_us < 8) {
		usage(argv[0]);
		return 2;
	}
	c.channels += c.channels & 1; // DMX512-A: keep the slot count even

	signal(SIGINT, on_signal);
	signal(SIGTERM, on_signal);

	if (c.rt_prio > 0) {
		struct sched_param sp = { .sched_priority = c.rt_prio };
		if (sched_setscheduler(0, SCHED_FIFO, &sp) < 0)
			perror("sched_setscheduler (continuing without)");
		mlockall(MCL_CURRENT | MCL_FUTURE);
	}
	if (c.shm) {
		block = shm_open_block(c.shm);
		uart = -1;
	} else {
		uart = uart_open(c.dev);
	}
	sock = udp_open(c.port);
	if ((c.shm ? !block : uart < 0) || sock < 0)
		return 1;

	last_rx = next_frame = now_ns();
	while (!g_stop) {
		int64_t t = now_ns();
		int wait_ms = next_frame > t ? (int)((next_frame - t + 999999) / 1000000) : 0;
		struct pollfd pf = { sock, POLLIN, 0 };

		if (poll(&pf, 1, wait_ms) > 0 && (pf.revents & POLLIN)) {
			struct sockaddr_in from;
			socklen_t fl = sizeof from;
			ssize_t n = recvfrom(sock, pkt, sizeof pkt, 0, (struct sockaddr *)&from, &fl);

			if (n >= 12 && !memcmp(pkt, ARTNET_ID, 8)) {
				int op = pkt[8] | pkt[9] << 8;

				if (op == OP_DMX && n >= 18) {
					int addr = pkt[14] | (pkt[15] & 0x7f) << 8;
					int len = pkt[16] << 8 | pkt[17];

					if (addr == c.universe && len > 0 && len <= 512 && n >= 18 + len) {
						memset(dmx, 0, sizeof dmx); // a short packet means a short universe
						memcpy(dmx, pkt + 18, len);
						last_rx = now_ns();
						packets++;
						if (c.verbose)
							fprintf(stderr, "ArtDmx seq=%d len=%d\n", pkt[12], len);
					}
				} else if (op == OP_POLL) {
					uint32_t ip = first_ipv4();
					size_t rl = build_poll_reply(reply, &c, ip, packets);
					struct sockaddr_in to = from;

					// Art-Net controllers listen on 6454. A different -p is for
					// tests: answer to the sender's own source port.
					if (c.port == ARTNET_PORT)
						to.sin_port = htons(ARTNET_PORT);
					sendto(sock, reply, rl, 0, (struct sockaddr *)&to, sizeof to);
				}
			}
		}

		t = now_ns();
		if (t >= next_frame) {
			uint8_t zeros[512] = { 0 };
			int silent = c.timeout_s > 0 && t - last_rx > (int64_t)c.timeout_s * 1000000000;

			if (block)
				shm_publish(block, &c, silent ? zeros : dmx);
			else
				send_frame(uart, &c, silent ? zeros : dmx);
			next_frame += 1000000000 / c.rate_hz;
			if (next_frame < t) // fell behind; do not burst
				next_frame = t + 1000000000 / c.rate_hz;
		}
	}

	// Leave the lights dark: three frames of zeros.
	memset(dmx, 0, sizeof dmx);
	if (block) {
		shm_publish(block, &c, dmx); // the small core keeps sending it
	} else {
		for (int i = 0; i < 3; i++)
			send_frame(uart, &c, dmx);
		close(uart);
	}
	close(sock);
	return 0;
}
