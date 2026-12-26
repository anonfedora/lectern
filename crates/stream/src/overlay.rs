//! A small web server that gives OBS the words, as a transparent page.
//!
//! By default only this computer can reach it. For OBS on another computer it opens
//! to the local network, and then every request needs the key in the address.

use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

const PAGE: &str = include_str!("../assets/overlay.html");
const FONTS: [(&str, &[u8]); 4] = [
    ("fira.woff2", include_bytes!("../assets/fira-sans-latin-500-normal.woff2")),
    ("fira-ext.woff2", include_bytes!("../assets/fira-sans-latin-ext-500-normal.woff2")),
    ("gentium.woff2", include_bytes!("../assets/gentium-book-plus-latin-400-normal.woff2")),
    ("gentium-ext.woff2", include_bytes!("../assets/gentium-book-plus-latin-ext-400-normal.woff2")),
];
const MOST: usize = 32;

struct Shared { last: Mutex<String>, viewers: Mutex<Vec<SyncSender<String>>>, open: AtomicUsize, stop: AtomicBool, key: Option<String>, media: PathBuf }

pub struct Overlay { shared: Arc<Shared>, at: SocketAddr }

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

impl Overlay {
    /// `key` opens it to the local network. Without one, this computer only.
    pub fn start(port: u16, key: Option<String>, media: PathBuf) -> std::io::Result<Self> {
        let ip = if key.is_some() { Ipv4Addr::UNSPECIFIED } else { Ipv4Addr::LOCALHOST };
        let l = TcpListener::bind((ip, port))?;
        let at = l.local_addr()?;
        let shared = Arc::new(Shared { last: Mutex::new("{}".into()), viewers: Mutex::default(), open: AtomicUsize::new(0), stop: AtomicBool::new(false), key, media });
        let s = shared.clone();
        std::thread::spawn(move || for c in l.incoming() {
            if s.stop.load(Ordering::SeqCst) { return; }
            let Ok(c) = c else { continue };
            if s.open.fetch_add(1, Ordering::SeqCst) >= MOST { s.open.fetch_sub(1, Ordering::SeqCst); let _ = c.shutdown(Shutdown::Both); continue; }
            let s = s.clone();
            std::thread::spawn(move || { let _ = serve(c, &s); s.open.fetch_sub(1, Ordering::SeqCst); });
        });
        Ok(Self { shared, at })
    }

    pub fn port(&self) -> u16 { self.at.port() }

    /// Never waits. A viewer that can't keep up simply gets the next one.
    pub fn show(&self, v: &Value) {
        let t = v.to_string();
        *lock(&self.shared.last) = t.clone();
        lock(&self.shared.viewers).retain(|x| !matches!(x.try_send(t.clone()), Err(std::sync::mpsc::TrySendError::Disconnected(_))));
    }

    /// How many OBS sources, or browsers, have the page open.
    pub fn viewers(&self) -> usize { lock(&self.shared.viewers).len() }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        lock(&self.shared.viewers).clear();
        // Wakes the waiting listener so it can finish and free the port.
        let _ = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.at.port())), Duration::from_millis(300));
    }
}

/// This computer's address on the local network. Nothing is sent.
pub fn lan_address() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    s.local_addr().ok().map(|a| a.ip()).filter(|i| !i.is_loopback() && !i.is_unspecified())
}

fn serve(mut c: TcpStream, s: &Shared) -> std::io::Result<()> {
    c.set_read_timeout(Some(Duration::from_secs(5)))?;
    c.set_write_timeout(Some(Duration::from_secs(5)))?;
    let from_here = c.peer_addr()?.ip().is_loopback();
    let mut r = BufReader::new(c.try_clone()?.take(16_384));
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut host = String::new();
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h.trim().is_empty() { break; }
        if let Some((k, v)) = h.split_once(':') { if k.eq_ignore_ascii_case("host") { host = v.trim().to_lowercase(); } }
    }
    let mut w = line.split_whitespace();
    let (method, target) = (w.next().unwrap_or(""), w.next().unwrap_or("/"));
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let q: HashMap<&str, &str> = query.split('&').filter_map(|p| p.split_once('=')).collect();
    // The lettering is public, and a stylesheet can't pass the key along.
    if let Some(f) = path.strip_prefix("/font/").and_then(|n| FONTS.iter().find(|f| f.0 == n)) { return reply(&mut c, "200 OK", "font/woff2", f.1); }
    // A page on the internet could point its own name at this computer. Our real name gives it away.
    let ours = matches!(host.rsplit_once(':').map_or(host.as_str(), |h| h.0), "127.0.0.1" | "localhost");
    let has_key = s.key.as_deref().is_some_and(|k| q.get("key").is_some_and(|g| same(g, k)));
    if !(has_key || from_here && ours) { return reply(&mut c, "403 Forbidden", "text/plain; charset=utf-8", b"This address needs its key. Copy the whole address from Lectern."); }
    if method != "GET" { return reply(&mut c, "405 Method Not Allowed", "text/plain", b""); }
    match path {
        "/" | "/overlay" => reply(&mut c, "200 OK", "text/html; charset=utf-8", PAGE.as_bytes()),
        "/events" => events(c, s),
        _ => {
            if let Some(n) = path.strip_prefix("/media/").filter(|n| !n.is_empty() && !n.contains("..") && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')) {
                let kind = match n.rsplit('.').next().unwrap_or("") { "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "webp" => "image/webp", "gif" => "image/gif", "svg" => "image/svg+xml", _ => "" };
                if !kind.is_empty() { if let Ok(b) = std::fs::read(s.media.join(n)) { return reply(&mut c, "200 OK", kind, &b); } }
            }
            reply(&mut c, "404 Not Found", "text/plain", b"")
        }
    }
}

/// Takes the same time whether the first letter is wrong or the last.
fn same(a: &str, b: &str) -> bool { a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0 }

fn reply(c: &mut TcpStream, status: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    write!(c, "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; style-src 'unsafe-inline'; script-src 'unsafe-inline'\r\nConnection: close\r\n\r\n", body.len())?;
    c.write_all(body)
}

fn events(mut c: TcpStream, s: &Shared) -> std::io::Result<()> {
    write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: keep-alive\r\n\r\nretry: 1000\n\n")?;
    let (tx, rx) = sync_channel(16);
    let now = { let mut v = lock(&s.viewers); let last = lock(&s.last).clone(); v.push(tx); last };
    write!(c, "data: {now}\n\n")?;
    loop {
        match rx.recv_timeout(Duration::from_secs(4)) {
            Ok(mut t) => { while let Ok(newer) = rx.try_recv() { t = newer; } write!(c, "data: {t}\n\n")?; }
            // The page takes silence to mean Lectern has gone, and clears itself.
            Err(RecvTimeoutError::Timeout) => write!(c, "event: beat\ndata: 1\n\n")?,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        c.flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ask(port: u16, target: &str, host: &str) -> String {
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        write!(c, "GET {target} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
        let mut b = Vec::new();
        let _ = c.read_to_end(&mut b);
        String::from_utf8_lossy(&b).into_owned()
    }

    #[test]
    fn serves_this_computer_only() {
        let d = std::env::temp_dir().join(format!("lectern-overlay-{}", std::process::id()));
        std::fs::create_dir_all(d.join("media")).unwrap();
        std::fs::write(d.join("media/1-0.png"), b"PIC").unwrap();
        std::fs::write(d.join("secret.png"), b"SECRET").unwrap();
        let o = Overlay::start(0, None, d.join("media")).unwrap();
        let p = o.port();
        assert!(ask(p, "/overlay", &format!("127.0.0.1:{p}")).starts_with("HTTP/1.1 200"));
        assert!(ask(p, "/overlay", "evil.example").starts_with("HTTP/1.1 403"));
        assert!(ask(p, "/media/1-0.png", "localhost").ends_with("PIC"));
        for t in ["/media/../secret.png", "/media/..%2fsecret.png", "/media/", "/etc/passwd"] { assert!(ask(p, t, "localhost").starts_with("HTTP/1.1 404"), "{t}"); }
        drop(o);
        std::thread::sleep(Duration::from_millis(100));
        assert!(TcpListener::bind(("127.0.0.1", p)).is_ok(), "the port is free again");
    }

    #[test]
    fn the_network_needs_the_key() {
        let o = Overlay::start(0, Some("abc123".into()), PathBuf::new()).unwrap();
        let p = o.port();
        assert!(ask(p, "/overlay", "192.168.1.4").starts_with("HTTP/1.1 403"));
        assert!(ask(p, "/overlay?key=abc124", "192.168.1.4").starts_with("HTTP/1.1 403"));
        assert!(ask(p, "/overlay?key=abc123", "192.168.1.4").starts_with("HTTP/1.1 200"));
        assert!(ask(p, "/events?key=no", "192.168.1.4").starts_with("HTTP/1.1 403"));
        assert!(ask(p, "/font/fira.woff2", "192.168.1.4").starts_with("HTTP/1.1 200"), "lettering works without it");
    }

    #[test]
    fn words_arrive_and_late_viewers_get_the_latest() {
        let o = Overlay::start(0, None, PathBuf::new()).unwrap();
        o.show(&json!({"body": "first"}));
        let c = TcpStream::connect(("127.0.0.1", o.port())).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        write!(&c, "GET /events HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
        let mut r = BufReader::new(&c).lines().map_while(Result::ok).filter(|l| l.starts_with("data: {"));
        assert!(r.next().unwrap().contains("first"));
        o.show(&json!({"body": "second"}));
        assert!(r.next().unwrap().contains("second"));
        assert_eq!(o.viewers(), 1);
        // A flood must not hold up the projector.
        let t = std::time::Instant::now();
        for i in 0..20_000 { o.show(&json!({"body": i})); }
        assert!(t.elapsed() < Duration::from_secs(1));
    }
}
