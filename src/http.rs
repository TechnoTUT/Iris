//! A small HTTP API to read and change the settings, meant for curl:
//!
//!   curl http://NODE/config
//!   curl http://NODE/health
//!   curl -X PUT -d universe=1 -d name=stage-left http://NODE/config
//!
//! Only GET and PUT: a web page of another origin cannot send PUT without the
//! server's leave, which is never given. There is no authentication.
//!
//! The server has a thread of its own and hands every request to the main
//! loop, which owns the settings, so a slow client never delays a DMX frame.

use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::artnet::{LONG_NAME_LEN, SHORT_NAME_LEN};
use crate::settings::Settings;

const MAX_REQUEST: usize = 2048;
const DEADLINE: Duration = Duration::from_secs(2);

/// What a PUT asks for; `None` leaves a value alone.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub universe: Option<u16>,
    pub name: Option<Vec<u8>>,
    pub long_name: Option<Vec<u8>>,
    /// Back to the universe of the command line.
    pub reset: bool,
}

/// What a request is for.
#[derive(Debug, PartialEq, Eq)]
pub enum Kind {
    /// The settings; `Some` for PUT, which changes them first.
    Config(Option<Change>),
    /// How the node is doing, see `Node::health`.
    Health,
}

/// A status line and a JSON body.
pub type Answer = (&'static str, String);

/// One request for the main loop, which owns everything the answer needs.
pub struct Request {
    pub kind: Kind,
    pub reply: Sender<Answer>,
}

pub fn serve(port: u16) -> io::Result<Receiver<Request>> {
    let listener = TcpListener::bind(("0.0.0.0", port))?;
    let (requests, receiver) = mpsc::channel();
    // A small stack: -R locks the memory of the process into RAM.
    thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                // A broken connection is the client's business.
                let _ = handle(stream, &requests);
            }
        })?;
    Ok(receiver)
}

fn handle(mut stream: TcpStream, requests: &Sender<Request>) -> io::Result<()> {
    stream.set_write_timeout(Some(DEADLINE))?;
    let (status, body) = match read_request(&mut stream)? {
        Ok(kind) => {
            let (reply, answer) = mpsc::channel();
            match requests.send(Request { kind, reply }) {
                Ok(()) => match answer.recv_timeout(DEADLINE) {
                    Ok(answer) => answer,
                    Err(_) => error("503 Service Unavailable", "busy"),
                },
                Err(_) => error("503 Service Unavailable", "stopping"),
            }
        }
        Err((status, message)) => error(status, message),
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
}

type Refusal = (&'static str, &'static str);

/// Reads until the request is complete, for `DEADLINE` at the most.
fn read_request(stream: &mut TcpStream) -> io::Result<Result<Kind, Refusal>> {
    let until = Instant::now() + DEADLINE;
    let mut buffer = [0; MAX_REQUEST];
    let mut n = 0;
    loop {
        if let Some(result) = parse(&buffer[..n]) {
            return Ok(result);
        }
        let left = until.saturating_duration_since(Instant::now());
        if n == buffer.len() || left.is_zero() {
            return Ok(Err(("400 Bad Request", "request too long or too slow")));
        }
        stream.set_read_timeout(Some(left))?;
        match stream.read(&mut buffer[n..])? {
            0 => return Ok(Err(("400 Bad Request", "incomplete request"))),
            read => n += read,
        }
    }
}

/// `None` while more bytes are needed.
fn parse(request: &[u8]) -> Option<Result<Kind, Refusal>> {
    let end = request.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&request[..end]);
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, path) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    if path == "/health" {
        return Some(match method {
            "GET" => Ok(Kind::Health),
            _ => Err(("405 Method Not Allowed", "use GET")),
        });
    }
    if path != "/config" {
        return Some(Err(("404 Not Found", "the paths are /config and /health")));
    }
    match method {
        "GET" => Some(Ok(Kind::Config(None))),
        "PUT" => {
            let length = lines
                .filter_map(|l| l.split_once(':'))
                .find(|(key, _)| key.eq_ignore_ascii_case("content-length"))
                .and_then(|(_, value)| value.trim().parse::<usize>().ok());
            let Some(length) = length.filter(|&l| l <= MAX_REQUEST) else {
                return Some(Err(("400 Bad Request", "Content-Length is needed")));
            };
            let body = request.get(end + 4..end + 4 + length)?;
            Some(
                form(body)
                    .map(|c| Kind::Config(Some(c)))
                    .map_err(|m| ("400 Bad Request", m)),
            )
        }
        _ => Some(Err(("405 Method Not Allowed", "use GET or PUT"))),
    }
}

/// `key=value&key=value`, percent-encoded or not.
fn form(body: &[u8]) -> Result<Change, &'static str> {
    let mut change = Change::default();
    for pair in body.split(|&b| b == b'&').filter(|p| !p.is_empty()) {
        let at = pair.iter().position(|&b| b == b'=').ok_or("key=value")?;
        let value = decode(&pair[at + 1..]);
        match &pair[..at] {
            b"universe" => {
                let n = std::str::from_utf8(&value)
                    .ok()
                    .and_then(|v| v.parse().ok());
                let n = n.filter(|&n: &u16| n <= 0x7fff);
                change.universe = Some(n.ok_or("universe must be 0..32767")?);
            }
            b"name" => change.name = Some(name(value, SHORT_NAME_LEN)?),
            b"long_name" => change.long_name = Some(name(value, LONG_NAME_LEN)?),
            b"reset" => change.reset = true,
            _ => return Err("unknown key: universe, name, long_name or reset"),
        }
    }
    if change == Change::default() {
        return Err("nothing to change");
    }
    Ok(change)
}

/// A name that fits its field in ArtPollReply.
fn name(value: Vec<u8>, len: usize) -> Result<Vec<u8>, &'static str> {
    if value.is_empty() || value.len() >= len || value.iter().any(u8::is_ascii_control) {
        return Err("a name is 1 to 17 bytes, a long name 1 to 63, without control characters");
    }
    Ok(value)
}

fn decode(value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len());
    let mut at = 0;
    while at < value.len() {
        let hex = || {
            let digits = std::str::from_utf8(value.get(at + 1..at + 3)?).ok()?;
            u8::from_str_radix(digits, 16).ok()
        };
        match (value[at], hex()) {
            (b'%', Some(byte)) => {
                out.push(byte);
                at += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                at += 1;
            }
            (byte, _) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    out
}

pub fn string(value: &[u8]) -> String {
    let mut out = String::from("\"");
    for c in String::from_utf8_lossy(value).chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn json(s: &Settings) -> String {
    format!(
        "{{\"universe\":{},\"name\":{},\"long_name\":{}}}\n",
        s.universe,
        string(&s.name),
        string(&s.long_name)
    )
}

fn error(status: &'static str, message: &str) -> Answer {
    (
        status,
        format!("{{\"error\":{}}}\n", string(message.as_bytes())),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(body: &str) -> Option<Result<Kind, Refusal>> {
        parse(
            format!(
                "PUT /config HTTP/1.1\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .as_bytes(),
        )
    }

    #[test]
    fn put_takes_a_form_body() {
        let Some(Ok(Kind::Config(Some(c)))) = put("universe=32767&name=a+b%21") else {
            panic!("refused");
        };
        assert_eq!((c.universe, c.name), (Some(32767), Some(b"a b!".to_vec())));
    }

    #[test]
    fn bad_values_are_refused() {
        for body in [
            "",
            "universe=32768",
            "universe=x",
            "name=",
            "name=%0a",
            "name=123456789012345678",
            "color=red",
        ] {
            assert!(matches!(put(body), Some(Err(_))), "{body}");
        }
    }

    #[test]
    fn incomplete_requests_wait_and_other_methods_are_refused() {
        assert!(parse(b"GET /config HTTP/1.1\r\n").is_none());
        assert!(parse(b"PUT /config HTTP/1.1\r\nContent-Length: 9\r\n\r\nuni").is_none());
        assert_eq!(
            parse(b"GET /config HTTP/1.1\r\n\r\n"),
            Some(Ok(Kind::Config(None)))
        );
        assert_eq!(
            parse(b"GET /health HTTP/1.1\r\n\r\n"),
            Some(Ok(Kind::Health))
        );
        let put_health = parse(b"PUT /health HTTP/1.1\r\n\r\n");
        assert!(matches!(
            put_health,
            Some(Err(("405 Method Not Allowed", _)))
        ));
        let post = parse(b"POST /config HTTP/1.1\r\n\r\n");
        assert!(matches!(post, Some(Err(("405 Method Not Allowed", _)))));
        let other = parse(b"GET / HTTP/1.1\r\n\r\n");
        assert!(matches!(other, Some(Err(("404 Not Found", _)))));
    }

    #[test]
    fn json_escapes_the_names() {
        assert_eq!(string(b"a\"b\\"), r#""a\"b\\""#);
    }
}
