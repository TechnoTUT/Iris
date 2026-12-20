//! What iris needs from Linux beyond the standard library.

use std::fmt;
use std::io::{self, Write};
use std::net::{Ipv4Addr, UdpSocket};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static STOP: AtomicBool = AtomicBool::new(false);

/// A line on stderr. Unlike `eprintln!`, a closed stderr is not fatal.
pub fn log(message: fmt::Arguments<'_>) {
    let _ = writeln!(io::stderr(), "{message}");
}

extern "C" fn on_signal(_: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}

/// Whether SIGINT or SIGTERM has arrived.
pub fn stopped() -> bool {
    STOP.load(Ordering::Relaxed)
}

pub fn catch_stop_signals() {
    let handler: extern "C" fn(libc::c_int) = on_signal;
    for signal in [libc::SIGINT, libc::SIGTERM] {
        // SAFETY: the handler only stores to an atomic; a zeroed sigaction
        // is valid and gets its fields set before use.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = handler as libc::sighandler_t;
            action.sa_flags = libc::SA_RESTART;
            libc::sigaction(signal, &action, std::ptr::null_mut());
        }
    }
}

/// SCHED_FIFO with locked memory.
pub fn set_realtime(priority: i32) -> io::Result<()> {
    // SAFETY: sched_param is plain integers; the pointer lives for the call.
    // The system call is made directly because musl's sched_setscheduler()
    // only returns ENOSYS.
    let result = unsafe {
        let mut param: libc::sched_param = std::mem::zeroed();
        param.sched_priority = priority;
        libc::syscall(libc::SYS_sched_setscheduler, 0, libc::SCHED_FIFO, &param)
    };
    let error = (result < 0).then(io::Error::last_os_error);
    // SAFETY: no pointers.
    unsafe { libc::mlockall(libc::MCL_CURRENT | libc::MCL_FUTURE) };
    error.map_or(Ok(()), Err)
}

/// Sleeps for `duration`, through signals unless one asks to stop.
pub fn sleep(duration: Duration) {
    // SAFETY: timespec is plain integers and clock_gettime fills it.
    let mut until: libc::timespec = unsafe { std::mem::zeroed() };
    // SAFETY: a valid place to write to.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut until) };
    let nanos = until.tv_nsec + i64::from(duration.subsec_nanos());
    // tv_sec is 64 bits on the 64-bit targets iris is built for.
    until.tv_sec += duration.as_secs() as i64 + nanos / 1_000_000_000;
    until.tv_nsec = (nanos % 1_000_000_000) as _;
    // SAFETY: an absolute sleep reads `until` and writes nothing.
    while unsafe {
        libc::clock_nanosleep(
            libc::CLOCK_MONOTONIC,
            libc::TIMER_ABSTIME,
            &until,
            std::ptr::null_mut(),
        )
    } == libc::EINTR
        && !stopped()
    {}
}

/// Waits up to `timeout`, rounded up to a millisecond, for a datagram.
pub fn readable(socket: &UdpSocket, timeout: Duration) -> bool {
    let millis = timeout.as_nanos().div_ceil(1_000_000);
    let mut fd = libc::pollfd {
        fd: socket.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one valid pollfd.
    let n = unsafe { libc::poll(&mut fd, 1, millis.try_into().unwrap_or(libc::c_int::MAX)) };
    n > 0 && fd.revents & libc::POLLIN != 0
}

/// A UDP socket on all addresses that may broadcast. `UdpSocket::bind` cannot
/// set SO_REUSEADDR before binding.
pub fn udp_bind(port: u16) -> io::Result<UdpSocket> {
    // SAFETY: no pointers.
    let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a new descriptor that nothing else owns.
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    let one: libc::c_int = 1;
    for option in [libc::SO_REUSEADDR, libc::SO_BROADCAST] {
        // SAFETY: the value and its size match.
        unsafe {
            libc::setsockopt(
                fd.as_raw_fd(),
                libc::SOL_SOCKET,
                option,
                std::ptr::from_ref(&one).cast(),
                size_of_val(&one) as libc::socklen_t,
            )
        };
    }
    // SAFETY: sockaddr_in is plain integers; the pointer and size match.
    let result = unsafe {
        let mut address: libc::sockaddr_in = std::mem::zeroed();
        address.sin_family = libc::AF_INET as libc::sa_family_t;
        address.sin_port = port.to_be();
        libc::bind(
            fd.as_raw_fd(),
            std::ptr::from_ref(&address).cast(),
            size_of_val(&address) as libc::socklen_t,
        )
    };
    if result < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(UdpSocket::from(fd))
}

/// The first IPv4 address that is not loopback, or 0.0.0.0.
pub fn first_ipv4() -> Ipv4Addr {
    let mut list = std::ptr::null_mut();
    // SAFETY: a valid place for the list pointer.
    if unsafe { libc::getifaddrs(&mut list) } < 0 {
        return Ipv4Addr::UNSPECIFIED;
    }
    let mut ip = Ipv4Addr::UNSPECIFIED;
    let mut next = list;
    // SAFETY: getifaddrs returned a list that is valid until freeifaddrs; an
    // AF_INET address is a sockaddr_in.
    unsafe {
        while let Some(interface) = next.as_ref() {
            next = interface.ifa_next;
            let address = interface.ifa_addr;
            if address.is_null()
                || libc::c_int::from((*address).sa_family) != libc::AF_INET
                || interface.ifa_flags & libc::IFF_LOOPBACK as libc::c_uint != 0
            {
                continue;
            }
            let address = address.cast::<libc::sockaddr_in>().read_unaligned();
            ip = Ipv4Addr::from(address.sin_addr.s_addr.to_ne_bytes());
            break;
        }
        libc::freeifaddrs(list);
    }
    ip
}
