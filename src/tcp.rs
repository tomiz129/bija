//! One bounded request/reply exchange. The host grants exactly one destination.
//! Return raw bytes so protocol framing stays in the Bija package.
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

const LIMIT: usize = 1024 * 1024;

fn remaining(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
        .ok_or_else(|| io::ErrorKind::TimedOut.into())
}

pub(super) fn exchange(host: &str, port: i64, request: &str) -> Result<Vec<u8>, String> {
    if host.is_empty()
        || host.len() > 253
        || !host
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
        || !(1..=65535).contains(&port)
    {
        return Err("Invalid TCP destination".into());
    }
    if request.len() > LIMIT {
        return Err("TCP request exceeds 1 MiB".into());
    }
    // Check before DNS. Never let an untrusted caller choose a second port.
    if std::env::var("BIJA_TCP").ok() != Some(format!("{host}:{port}")) {
        return Err("TCP destination not granted by BIJA_TCP".into());
    }
    transfer(host, port as u16, request.as_bytes()).map_err(|e| format!("TCP: {e}"))
}

fn transfer(host: &str, port: u16, mut request: &[u8]) -> io::Result<Vec<u8>> {
    let addresses = (host, port).to_socket_addrs()?;
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut result = Err(io::Error::from(io::ErrorKind::AddrNotAvailable));
    for addr in addresses {
        result = TcpStream::connect_timeout(&addr, remaining(deadline)?);
        if result.is_ok() {
            break;
        }
    }
    let mut socket = result?;
    while !request.is_empty() {
        socket.set_write_timeout(Some(remaining(deadline)?))?;
        let written = socket.write(request)?;
        if written == 0 {
            return Err(io::ErrorKind::WriteZero.into());
        }
        request = &request[written..];
    }
    let mut bytes = Vec::new();
    let mut buf = [0; 8192];
    loop {
        socket.set_read_timeout(Some(remaining(deadline)?))?;
        let size = socket.read(&mut buf)?;
        if size == 0 {
            return Ok(bytes);
        }
        if bytes.len() + size > LIMIT {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Response exceeds 1 MiB",
            ));
        }
        bytes.extend_from_slice(&buf[..size]);
    }
}
