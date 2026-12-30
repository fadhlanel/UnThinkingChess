use std::net::{Ipv4Addr, UdpSocket};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tiny_http::{Header, Method, Response, Server};

static SESSION: AtomicUsize = AtomicUsize::new(0);
pub const LABELS: [&str; 3] = ["Overlay", "Web Local", "Web LAN"];

pub fn mode() -> usize {
    SESSION.load(Ordering::Acquire) % 3
}

fn lan_address() -> Result<Ipv4Addr, String> {
    // Route lookup only. No packets are sent.
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    socket.connect("192.0.2.1:80").map_err(|e| e.to_string())?;
    match socket.local_addr().map_err(|e| e.to_string())?.ip() {
        std::net::IpAddr::V4(ip) if ip.is_private() => Ok(ip),
        _ => Err("No private LAN address".into()),
    }
}

pub fn cycle(state: fn() -> String) -> Result<Option<String>, String> {
    let next = SESSION.load(Ordering::Acquire) + 1;
    if next % 3 == 0 {
        SESSION.store(next, Ordering::Release);
        return Ok(None);
    }
    let ip = if next % 3 == 1 { Ipv4Addr::LOCALHOST } else { lan_address()? };
    let mut bytes = [0; 16];
    getrandom::getrandom(&mut bytes).map_err(|e| e.to_string())?;
    let token = format!("{:032x}", u128::from_le_bytes(bytes));
    let server = Server::http((ip, 0)).map_err(|e| e.to_string())?;
    let page = format!("/tunnel?token={token}");
    let api = format!("/tunnel/state?token={token}");
    let url = format!("http://{}{page}", server.server_addr().to_ip().unwrap());
    SESSION.store(next, Ordering::Release);
    std::thread::spawn(move || {
        while SESSION.load(Ordering::Acquire) == next {
            let Ok(Some(req)) = server.recv_timeout(Duration::from_millis(150)) else { continue };
            if SESSION.load(Ordering::Acquire) != next { break; }
            let allowed = req.remote_addr().is_some_and(|a| match a.ip() {
                std::net::IpAddr::V4(addr) => addr.is_loopback() || addr.is_private(),
                _ => false,
            });
            let response = if !allowed || req.method() != &Method::Get {
                Response::from_string("Forbidden").with_status_code(403)
            } else if req.url() == page {
                Response::from_string(include_str!("../../tunnel/index.html"))
                    .with_header(Header::from_bytes("Content-Type", "text/html; charset=utf-8").unwrap())
            } else if req.url() == api {
                Response::from_string(state())
                    .with_header(Header::from_bytes("Content-Type", "application/json").unwrap())
            } else {
                Response::from_string("Forbidden").with_status_code(403)
            };
            let _ = req.respond(response
                .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap())
                .with_header(Header::from_bytes("Referrer-Policy", "no-referrer").unwrap()));
        }
    });
    Ok(Some(url))
}

pub fn reset() {
    SESSION.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| Some(n + 3 - n % 3)).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpStream;

    #[test]
    fn local_board_requires_token_and_rejects_control_requests() {
        let url = cycle(|| r#"{"status":"test"}"#.into()).unwrap().unwrap();
        let (host, path) = url.strip_prefix("http://").unwrap().split_once('/').unwrap();
        assert!(host.starts_with("127.0.0.1:"));
        let request = |method: &str, target: &str| {
            let mut conn = TcpStream::connect(host).unwrap();
            conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            write!(conn, "{method} /{target} HTTP/1.1\r\nHost: {host}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            let mut response = String::new();
            conn.read_to_string(&mut response).unwrap();
            response
        };
        let api = path.replace("tunnel?", "tunnel/state?");
        assert!(request("GET", path).contains("UnThinkingChess"));
        assert!(request("GET", &api).contains(r#"{"status":"test"}"#));
        for target in ["tunnel", "tunnel/state?token=invalid", "unchess-local/status"] {
            assert!(request("GET", target).starts_with("HTTP/1.1 403"));
        }
        assert!(request("POST", &api).starts_with("HTTP/1.1 403"));
        reset();
        assert_eq!(mode(), 0);
    }
}
