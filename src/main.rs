//! iris: receives Art-Net (ArtDmx) on UDP and sends one universe as DMX512 on a
//! UART that drives an RS-485 transmitter.
//!
//!   iris -d /dev/ttyS2 -u 0
//!
//! Linux only.

mod artnet;
mod cli;
mod http;
mod settings;
mod shm;
mod sys;
mod uart;

use std::net::{SocketAddr, UdpSocket};
use std::process::ExitCode;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use cli::Config;
use settings::Settings;

enum Output {
    Uart(uart::Uart),
    SmallCore(shm::Block),
}

impl Output {
    fn open(c: &Config) -> Option<Self> {
        match &c.shm {
            Some(path) => shm::Block::open(path)
                .map(Self::SmallCore)
                .map_err(|e| sys::log(format_args!("{}: {e}", path.display()))),
            None => uart::Uart::open(&c.device)
                .map(Self::Uart)
                .map_err(|e| sys::log(format_args!("{e}"))),
        }
        .ok()
    }

    /// `received` counts the ArtDmx packets taken so far.
    fn send(&mut self, c: &Config, received: u32, dmx: &[u8; 512]) {
        match self {
            Self::Uart(uart) => uart.send_frame(c, dmx),
            Self::SmallCore(block) => block.publish(c.channels, received, dmx),
        }
    }

    /// What the small core says; `None` when the UART is driven from here.
    fn core(&self) -> Option<shm::Core> {
        match self {
            Self::Uart(_) => None,
            Self::SmallCore(block) => Some(block.core()),
        }
    }

    /// Leaves the lights dark.
    fn blackout(mut self, c: &Config, received: u32) {
        let frames = match self {
            Self::Uart(_) => 3,
            Self::SmallCore(_) => 1, // the small core keeps sending it
        };
        for _ in 0..frames {
            self.send(c, received, &[0; 512]);
        }
    }
}

/// How long the small core's frame counter may stand still. It moves at the
/// frame rate, so this is long.
const CORE_STALL: Duration = Duration::from_secs(3);
/// Without -t, Art-Net counts as arriving for this long after a packet.
const RECEIVE_WINDOW: Duration = Duration::from_secs(5);

struct Node {
    socket: UdpSocket,
    dmx: [u8; 512],
    last_rx: Instant,
    /// False until the first ArtDmx for our universe.
    heard: bool,
    started: Instant,
    /// The small core's last frame counter, and when it last changed.
    core: Option<(shm::Core, Instant)>,
    packets: u32,
    settings: Settings,
    /// From the command line.
    default: Settings,
}

impl Node {
    /// Handles one datagram.
    fn receive(&mut self, c: &Config) {
        let mut buffer = [0; 1024];
        let Ok((n, from)) = self.socket.recv_from(&mut buffer) else {
            return;
        };
        match artnet::parse(&buffer[..n]) {
            Some(artnet::Packet::Dmx {
                address,
                sequence,
                data,
            }) if address == self.settings.universe => {
                self.dmx = [0; 512]; // a short packet means a short universe
                self.dmx[..data.len()].copy_from_slice(data);
                self.last_rx = Instant::now();
                self.heard = true;
                self.packets = self.packets.wrapping_add(1);
                if c.verbose {
                    sys::log(format_args!("ArtDmx seq={sequence} len={}", data.len()));
                }
            }
            Some(artnet::Packet::Poll) => self.answer_poll(c, from),
            Some(artnet::Packet::Address(address)) => {
                self.program(c, &address);
                self.answer_poll(c, from);
            }
            _ => {}
        }
    }

    fn program(&mut self, c: &Config, address: &artnet::Address) {
        let mut new = self.settings.clone();
        new.apply(address, &self.default);
        self.use_settings(c, new, "ArtAddress");
    }

    /// Notes whether the small core's frame counter moves.
    fn watch_core(&mut self, output: &Output) {
        let Some(now) = output.core() else { return };
        match &mut self.core {
            Some((seen, changed)) if seen.frames == now.frames => *seen = now,
            seen => *seen = Some((now, Instant::now())),
        }
    }

    /// ArtDmx for our universe arrived lately.
    fn receiving(&self, c: &Config) -> bool {
        let window = match c.timeout_s {
            0 => RECEIVE_WINDOW,
            s => Duration::from_secs(s.into()),
        };
        self.heard && self.last_rx.elapsed() <= window
    }

    /// The small core is not sending: its state says so, or its counter
    /// stands still.
    fn fault(&self) -> bool {
        self.core
            .is_some_and(|(seen, changed)| seen.state != 2 || changed.elapsed() >= CORE_STALL)
    }

    /// `ok`, `idle` (no Art-Net for our universe) or `fault` (the small core
    /// does not send). A fault is answered with 503, so `curl -f` fails.
    fn health(&self, c: &Config) -> http::Answer {
        let now = Instant::now();
        let age = now.duration_since(self.last_rx);
        let receiving = self.receiving(c);
        let reason = self.fault().then_some("the small core is not sending");
        let mut core = String::new();
        if let Some((seen, changed)) = &self.core {
            let name = match seen.state {
                2 => "sending",
                1 => "no_clock",
                3 => "uart_stuck",
                _ => "unknown",
            };
            let moving = now.duration_since(*changed) < CORE_STALL;
            core = format!(
                ",\"core\":{{\"state\":\"{name}\",\"moving\":{moving},\"frames\":{}}}",
                seen.frames
            );
        }
        let status = match (reason, receiving) {
            (Some(_), _) => "fault",
            (None, false) => "idle",
            (None, true) => "ok",
        };
        let reason = reason
            .or((!receiving).then_some("no ArtDmx for this universe"))
            .map_or(String::new(), |r| {
                format!(",\"reason\":{}", http::string(r.as_bytes()))
            });
        let last = if self.heard {
            age.as_millis().to_string()
        } else {
            "null".into()
        };
        let body =
            format!(
            "{{\"status\":\"{status}\",\"uptime_s\":{},\"universe\":{},\"receiving\":{receiving},\
             \"artdmx_packets\":{},\"last_artdmx_ms\":{last},\"output\":\"{}\"{core}{reason}}}\n",
            now.duration_since(self.started).as_secs(),
            self.settings.universe,
            self.packets,
            if self.core.is_some() { "small-core" } else { "uart" },
        );
        let line = if status == "fault" {
            "503 Service Unavailable"
        } else {
            "200 OK"
        };
        (line, body)
    }

    fn web_request(&mut self, c: &Config, request: http::Request) {
        let answer = match request.kind {
            http::Kind::Health => self.health(c),
            http::Kind::Config(change) => {
                self.change_settings(c, change);
                ("200 OK", http::json(&self.settings))
            }
        };
        // The client may have given up.
        let _ = request.reply.send(answer);
    }

    fn change_settings(&mut self, c: &Config, change: Option<http::Change>) {
        if let Some(change) = change {
            let mut new = self.settings.clone();
            if change.reset {
                new.universe = self.default.universe;
            }
            new.universe = change.universe.unwrap_or(new.universe);
            new.name = change.name.unwrap_or(new.name);
            new.long_name = change.long_name.unwrap_or(new.long_name);
            self.use_settings(c, new, "HTTP");
        }
    }

    fn use_settings(&mut self, c: &Config, new: Settings, by: &str) {
        let before = std::mem::replace(&mut self.settings, new);
        if self.settings == before {
            return; // nothing to write to the SD card
        }
        if self.settings.universe != before.universe {
            self.dmx = [0; 512]; // the old universe is no longer ours
        }
        sys::log(format_args!(
            "{by}: universe {}, name {}",
            self.settings.universe,
            String::from_utf8_lossy(&self.settings.name)
        ));
        if let Some(path) = &c.state {
            if let Err(e) = self.settings.save(path, &self.default) {
                sys::log(format_args!("{}: {e}", path.display()));
            }
        }
    }

    fn answer_poll(&self, c: &Config, mut to: SocketAddr) {
        let reply = artnet::poll_reply(
            self.settings.universe,
            c.port,
            &self.settings.name,
            &self.settings.long_name,
            self.settings != self.default,
            sys::first_ipv4().octets(),
            self.packets,
            match (self.fault(), self.receiving(c)) {
                (true, _) => artnet::Report::Fault,
                (false, false) => artnet::Report::Idle,
                (false, true) => artnet::Report::Ok,
            },
        );
        // Art-Net controllers listen on 6454. A different -p is for tests:
        // answer to the sender's own source port.
        if c.port == artnet::PORT {
            to.set_port(artnet::PORT);
        }
        let _ = self.socket.send_to(&reply, to);
    }
}

fn run(c: &Config, mut output: Output, socket: UdpSocket, web: Option<Receiver<http::Request>>) {
    let period = Duration::from_secs(1) / c.rate_hz;
    let timeout = Duration::from_secs(c.timeout_s.into());
    let mut next_frame = Instant::now();
    let default = Settings {
        universe: c.universe,
        name: c.name.clone(),
        long_name: artnet::LONG_NAME.into(),
    };
    let settings = match &c.state {
        Some(path) => Settings::load(path, &default).unwrap_or_else(|e| {
            sys::log(format_args!("{}: {e}", path.display()));
            default.clone()
        }),
        None => default.clone(),
    };
    let mut node = Node {
        settings,
        default,
        socket,
        dmx: [0; 512],
        last_rx: next_frame,
        heard: false,
        started: next_frame,
        core: output.core().map(|core| (core, next_frame)),
        packets: 0,
    };

    while !sys::stopped() {
        let wait = next_frame.saturating_duration_since(Instant::now());
        if sys::readable(&node.socket, wait) {
            node.receive(c);
        }

        while let Some(request) = web.as_ref().and_then(|web| web.try_recv().ok()) {
            node.web_request(c, request);
        }

        let now = Instant::now();
        if now >= next_frame {
            let silent = !timeout.is_zero() && now.duration_since(node.last_rx) > timeout;
            let dmx = if silent { &[0; 512] } else { &node.dmx };
            output.send(c, node.packets, dmx);
            node.watch_core(&output);
            next_frame += period;
            if next_frame < now {
                next_frame = now + period; // fell behind; do not burst
            }
        }
    }
    output.blackout(c, node.packets);
}

fn main() -> ExitCode {
    let mut args = std::env::args_os();
    let program = args.next().unwrap_or_else(|| "iris".into());
    let config = match cli::parse(args) {
        Ok(config) => config,
        Err(error) => {
            let program = program.to_string_lossy();
            match error {
                cli::Error::UnknownOption(option) => {
                    sys::log(format_args!("{program}: invalid option -- '{option}'"));
                }
                cli::Error::MissingValue(option) => sys::log(format_args!(
                    "{program}: option requires an argument -- '{option}'"
                )),
                cli::Error::Help | cli::Error::OutOfRange => {}
            }
            sys::log(format_args!(
                "usage: {} [options]\n{}",
                program,
                cli::USAGE.trim_end()
            ));
            return ExitCode::from(if error == cli::Error::Help { 0 } else { 2 });
        }
    };

    sys::catch_stop_signals();
    // Before the real-time priority, which a new thread would inherit.
    let web = match config.web_port.map(http::serve).transpose() {
        Ok(web) => web,
        Err(e) => {
            sys::log(format_args!("bind tcp (-w, continuing without): {e}"));
            None
        }
    };
    if config.rt_priority > 0 {
        if let Err(e) = sys::set_realtime(config.rt_priority) {
            sys::log(format_args!("sched_setscheduler (continuing without): {e}"));
        }
    }
    let output = Output::open(&config);
    let socket = sys::udp_bind(config.port)
        .map_err(|e| sys::log(format_args!("bind udp/{}: {e}", config.port)));
    match (output, socket) {
        (Some(output), Ok(socket)) => {
            run(&config, output, socket, web);
            ExitCode::SUCCESS
        }
        _ => ExitCode::FAILURE,
    }
}
