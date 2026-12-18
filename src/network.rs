//! Direct printing over a RAW/JetDirect TCP socket (typically port 9100), without going
//! through the system's print service. iOS does it natively, because the Network framework
//! waits for the local network permission and plain sockets do not.

use std::io::{Error, ErrorKind, Read, Result, Write};
use std::net::{IpAddr, Ipv6Addr, Shutdown, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use crate::status::{is_reply, Replies};

/// Limit to connect to each of the addresses of the printer.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Limit without the printer accepting any data, whatever the size of the job.
const STALL_TIMEOUT: Duration = Duration::from_secs(20);
/// Windows takes a single write whole, whatever its size, even if the printer reads nothing:
/// a stalled printer is only noticed from the next write on.
const CHUNK_SIZE: usize = 16 * 1024;
/// Limit for the printer to close its side once it has the whole job.
const CLOSE_TIMEOUT: Duration = Duration::from_millis(500);
/// Limit for the printer to answer each status request.
const REPLY_TIMEOUT: Duration = Duration::from_millis(1500);

/// A printer identified as `host:port`. The host is an IPv4 address, a host name or an
/// IPv6 address in brackets, as in `[fe80::1]:9100`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NetworkAddress {
    host: String,
    port: u16,
}

impl NetworkAddress {
    /// `None` if `identifier` is something else: a system printer, a MAC address, USB...
    pub(crate) fn parse(identifier: &str) -> Option<Self> {
        let (host, port) = identifier.trim().rsplit_once(':')?;

        // `parse` alone would also accept "+9100".
        if !port.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let port = port.parse().ok().filter(|port| *port != 0)?;

        let host = match host.strip_prefix('[') {
            Some(rest) => {
                let ipv6 = rest.strip_suffix(']')?;
                // The zone is not part of the address: "fe80::1%wlan0".
                let address = ipv6.split_once('%').map_or(ipv6, |(address, _)| address);
                address.parse::<Ipv6Addr>().ok()?;
                ipv6
            }
            None => Some(host).filter(|host| is_host_name_or_ipv4(host))?,
        };

        Some(Self {
            host: host.to_string(),
            port,
        })
    }
}

impl std::fmt::Display for NetworkAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.host.contains(':') {
            write!(f, "[{}]:{}", self.host, self.port)
        } else {
            write!(f, "{}:{}", self.host, self.port)
        }
    }
}

fn is_host_name_or_ipv4(host: &str) -> bool {
    let labels_are_valid = host.trim_end_matches('.').split('.').all(|label| {
        !label.is_empty()
            && !label.starts_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    });
    // Something like "192.168.1.300" is a typo, not a name to look up.
    let looks_like_ipv4 = host
        .bytes()
        .all(|byte| byte.is_ascii_digit() || byte == b'.');
    labels_are_valid && (!looks_like_ipv4 || host.parse::<IpAddr>().is_ok())
}

/// Sends `data` to the printer and waits until it has been handed over.
pub(crate) fn print(address: &NetworkAddress, data: &[u8]) -> Result<()> {
    print_with_timeout(address, data, STALL_TIMEOUT)
}

pub(crate) fn print_with_timeout(
    address: &NetworkAddress,
    data: &[u8],
    stall_timeout: Duration,
) -> Result<()> {
    log::debug!("Sending {} bytes to {}", data.len(), address);
    let mut stream = connect(address)?;

    // Applies to each write, so a long job only fails when it stops moving.
    stream.set_write_timeout(Some(stall_timeout))?;
    let sent = data
        .chunks(CHUNK_SIZE)
        .try_for_each(|chunk| stream.write_all(chunk));
    sent.map_err(|err| match err.kind() {
        // Unix reports a write timeout as `WouldBlock`.
        ErrorKind::WouldBlock | ErrorKind::TimedOut => Error::new(
            ErrorKind::TimedOut,
            format!("The network printer {address} stopped accepting data"),
        ),
        _ => err,
    })?;

    close(stream);
    Ok(())
}

/// Asks for the real-time status (`DLE EOT 1` to `4`).
pub(crate) fn read_status(address: &NetworkAddress) -> Result<Replies> {
    read_status_with_timeout(address, REPLY_TIMEOUT)
}

pub(crate) fn read_status_with_timeout(
    address: &NetworkAddress,
    reply_timeout: Duration,
) -> Result<Replies> {
    let mut stream = connect(address)?;
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(reply_timeout))?;

    // The answers do not say which request they belong to, so they go one at a time.
    let mut replies = Replies::default();
    for (request, reply) in (1..).zip(&mut replies) {
        stream.write_all(&[0x10, 0x04, request])?;
        *reply = read_reply(&mut stream, reply_timeout)?;
    }
    Ok(replies)
}

/// `None` if the printer does not answer in time.
fn read_reply(stream: &mut TcpStream, timeout: Duration) -> Result<Option<u8>> {
    let deadline = Instant::now() + timeout;
    let mut received = [0; 64];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(None);
        }
        stream.set_read_timeout(Some(left))?;
        match stream.read(&mut received) {
            Ok(0) => {
                return Err(Error::new(
                    ErrorKind::UnexpectedEof,
                    "The printer closed the connection instead of reporting its status",
                ))
            }
            Ok(count) => {
                if let Some(reply) = received[..count].iter().find(|byte| is_reply(**byte)) {
                    return Ok(Some(*reply));
                }
            }
            Err(err) => match err.kind() {
                ErrorKind::WouldBlock | ErrorKind::TimedOut => return Ok(None),
                ErrorKind::Interrupted => {}
                _ => return Err(err),
            },
        }
    }
}

fn connect(address: &NetworkAddress) -> Result<TcpStream> {
    let explain = |err: Error| {
        Error::new(
            err.kind(),
            format!("Could not connect to the network printer {address}: {err}"),
        )
    };

    let mut last_error = Error::new(ErrorKind::NotFound, "the name has no addresses");
    let candidates = (address.host.as_str(), address.port)
        .to_socket_addrs()
        .map_err(explain)?;
    for candidate in candidates {
        match TcpStream::connect_timeout(&candidate, CONNECT_TIMEOUT) {
            Ok(stream) => return Ok(stream),
            Err(err) => last_error = err,
        }
    }
    Err(explain(last_error))
}

/// Closes the connection once the job is sent. If the printer sent something (some report
/// their status on their own) and it is not read, the system resets the connection and the
/// end of the job is lost. Errors no longer matter: all the data is already out.
fn close(mut stream: TcpStream) {
    if stream.shutdown(Shutdown::Write).is_err() {
        return;
    }
    let deadline = Instant::now() + CLOSE_TIMEOUT;
    let mut ignored = [0; 256];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || stream.set_read_timeout(Some(left)).is_err() {
            return;
        }
        match stream.read(&mut ignored) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
    }
}
