use std::net::{Ipv4Addr, UdpSocket};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tiny_http::{Header, Method, Response, Server};

static SESSION: AtomicUsize = AtomicUsize::new(0);
pub const LABELS: [&str; 3] = ["Overlay", "Web Local", "Web LAN"];

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Deserialize, serde::Serialize)]
pub enum Timing { Fixed, Adaptive, HumanLike }

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Deserialize)]
pub enum Control { Enabled(bool), Rank(u8), Delay(u8), Mode(Timing), AutoDelay(bool) }

#[derive(Clone, Copy, PartialEq, Eq)]
struct TimeControl {
    base: u32,
    increment: Option<u32>, // Unknown when inferred from the opening clocks.
    verified: bool,
}

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR ";

impl TimeControl {
    fn read(msg: &serde_json::Value) -> Option<Self> {
        let tc = &msg["timeControl"];
        let base = tc["base"].as_u64().filter(|n| (1..=86400).contains(n))?;
        let inc = tc["increment"].as_u64().filter(|&n| n <= 3600)?;
        Some(Self { base: base as u32, increment: Some(inc as u32), verified: false })
    }

    fn opening_clock(players: &serde_json::Value) -> Option<Self> {
        let [ours, theirs] = ["you", "opponent"].map(|side| seconds(&players[side]["clock"]).filter(|&s| s > 0.));
        let (clock, verified) = match (ours, theirs) {
            // The site can replace the two clocks in separate frames.
            (Some(a), Some(b)) if (a - b).abs() <= 5. => (a.max(b), true),
            (Some(a), None) | (None, Some(a)) => (a, false),
            _ => return None,
        };
        let base = [15, 30, 45, 60, 90, 120, 180, 240, 300, 420, 600, 900, 1200, 1500, 1800, 2700, 3600]
            .into_iter().find(|&n| (clock - n as f32).abs() <= 3.)?;
        Some(Self { base, increment: None, verified })
    }

    fn detect(msg: &serde_json::Value, previous: Option<Self>, start: bool) -> Option<Self> {
        let reported = Self::read(msg);
        let verified = previous.filter(|tc| tc.verified);
        // The same board can preview several formats before the first move.
        // After play starts, a countdown must never change a confirmed base.
        let opening = start || (verified.is_none() && home_pieces(msg["fen"].as_str().unwrap_or_default()) >= 30);
        let clocks = if opening { Self::opening_clock(&msg["players"]) } else { None };
        let current = match clocks {
            Some(tc) if tc.verified || verified.is_none() => Some(tc),
            _ => verified,
        };
        let Some(mut current) = current else {
            return reported.or(previous);
        };
        // Clocks establish seconds, but only a matching label tells us the increment.
        let matches = |tc: &Self| tc.base == current.base;
        current.increment = reported.filter(matches).or(previous.filter(matches)).and_then(|tc| tc.increment);
        Some(current)
    }

    // Approximate time budget for 40 moves. Delays are in tenths of a second.
    fn preset(self) -> (&'static str, u8) {
        match self.base + 40 * self.increment.unwrap_or(0) {
            0..=45 => ("Bullet", 3),
            46..=90 => ("Bullet", 5),
            91..=179 => ("Bullet", 7),
            180..=239 => ("Blitz", 10),
            240..=359 => ("Blitz", 12),
            360..=599 => ("Blitz", 15),
            600..=799 => ("Rapid", 20),
            800..=999 => ("Rapid", 23),
            1000..=1799 => ("Rapid", 25),
            _ => ("Rapid", 30),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct AutoPlay {
    pub enabled: bool,
    pub rank: u8,
    pub delay: u8, // tenths of a second
    pub auto_delay: bool,
    #[serde(skip)]
    time_control: Option<TimeControl>,
    pub mode: Timing,
    pub available: bool,
}

impl AutoPlay {
    pub fn automatic(self) -> bool {
        self.mode == Timing::HumanLike && self.auto_delay
    }

    pub fn base_delay(self) -> u8 {
        if self.automatic() {
            if let Some(tc) = self.time_control { return tc.preset().1; }
        }
        self.delay
    }

    pub fn time_label(self) -> String {
        let Some(tc) = self.time_control else { return "Time control unknown · Manual delay".into(); };
        let clock = format!("{}:{:02}", tc.base / 60, tc.base % 60);
        match tc.increment {
            Some(inc) => format!("{} · {clock} + {inc} s", tc.preset().0),
            None => format!("{} · {clock} estimated", tc.preset().0),
        }
    }

    pub fn buttons(self) -> [(Control, &'static str, bool); 7] {
        use Control::*;
        use Timing::*;
        [
            (Enabled(!self.enabled), if self.enabled { "Auto-Play   ON" } else { "Auto-Play   OFF" }, self.enabled),
            (Rank(1), "Best", self.rank == 1),
            (Rank(2), "2nd", self.rank == 2),
            (Rank(3), "3rd", self.rank == 3),
            (Mode(Fixed), "Fixed", self.mode == Fixed),
            (Mode(Adaptive), "Adaptive", self.mode == Adaptive),
            (Mode(HumanLike), "Human Like", self.mode == HumanLike),
        ]
    }

    pub fn hint(self) -> &'static str {
        match self.mode {
            Timing::Fixed => "Use the same delay on every turn.",
            Timing::Adaptive => "Shorten the delay as your clock runs low.",
            Timing::HumanLike => "Slower early or ahead on time, faster when behind.",
        }
    }
}

fn seconds(clock: &serde_json::Value) -> Option<f32> {
    let text = clock.as_str()?;
    if !text.contains(':') { return None; }
    let n = text.replace(',', ".").split(':').try_fold(0.0, |sum, part|
        Some(sum * 60.0 + part.parse::<f32>().ok()?))?;
    (n.is_finite() && n >= 0.).then_some(n)
}

// Reader FENs always use move number 1. Estimate development from the home ranks.
fn home_pieces(fen: &str) -> usize {
    fen.split_whitespace().next().unwrap_or_default().split('/')
        .enumerate().filter(|(i, _)| matches!(i, 0 | 1 | 6 | 7))
        .flat_map(|(_, rank)| rank.bytes()).filter(u8::is_ascii_alphabetic).count()
}

fn pace(fen: &str, players: &serde_json::Value, sample: u8) -> f32 {
    let opening = if home_pieces(fen) >= 26 { 1.4 } else { 1.0 };
    let lead = match (seconds(&players["you"]["clock"]), seconds(&players["opponent"]["clock"])) {
        (Some(ours), Some(theirs)) => ((ours - theirs) / (ours.max(theirs) * 0.25).max(10.)).clamp(-1., 1.),
        _ => 0.,
    };
    let roll = sample as f32 / 255.;
    let variation = if roll < 0.2 { 0.3 + roll } else if roll > 0.8 { 1.6 + (roll - 0.8) * 3. } else { 0.6 + roll };
    opening * variation * (1. + lead * 0.55)
}

struct Reader {
    config: AutoPlay,
    tab: String,
    game: Option<String>, // None in the picker; some live boards have an empty ID.
    at_start: bool,
    seen: Option<std::time::Instant>,
    position: String,
    pace: f32,
}
static READER: std::sync::Mutex<Reader> = std::sync::Mutex::new(Reader {
    config: AutoPlay { enabled:false, rank:1, delay:10, auto_delay:true, time_control:None, mode:Timing::Adaptive, available:false },
    tab:String::new(), game:None, at_start:false, seen:None,
    position:String::new(), pace:1.,
});

impl Reader {
    fn expire(&mut self) {
        if self.seen.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            self.config.enabled = false;
            self.config.available = false;
        }
    }
}

pub fn autoplay() -> AutoPlay {
    let mut r = READER.lock().unwrap();
    r.expire();
    r.config
}

pub fn autoplay_json() -> serde_json::Value {
    let ap = autoplay();
    let mut state = serde_json::json!(ap);
    state["base_delay"] = ap.base_delay().into();
    state["time_label"] = ap.time_label().into();
    state
}

pub fn control(action: Control) -> bool {
    let mut r = READER.lock().unwrap();
    r.expire();
    match action {
        Control::Enabled(on) if !on || r.config.available => r.config.enabled = on,
        Control::Rank(n @ 1..=3) => r.config.rank = n,
        Control::Delay(n @ 1..=30) => r.config.delay = n,
        Control::Mode(mode) => r.config.mode = mode,
        Control::AutoDelay(on) => r.config.auto_delay = on,
        _ => return false,
    }
    true
}

// Bind playback to the same visible Reader tab until it stops or disconnects.
pub fn reader(msg: &serde_json::Value, allowed: bool) -> Option<serde_json::Value> {
    let tab = msg["playTab"].as_str().filter(|s| !s.is_empty() && s.len() <= 64)?;
    let mut r = READER.lock().unwrap();
    r.expire();
    let fen = msg["fen"].as_str().unwrap_or_default();
    let preview = if msg["kind"] == "dom_diag" || msg["timePreview"] == true { TimeControl::read(msg) } else { None };
    let sync = msg["kind"] == "dom_sync" && preview.is_none();
    if r.tab != tab {
        if r.config.enabled { return None; }
        if !sync && (r.config.available || preview.is_none()) { return None; }
    }
    if preview.is_some() {
        r.config.time_control = preview;
        r.game = None;
        tab.clone_into(&mut r.tab);
    } else if sync {
        let game = msg["gameId"].as_str().unwrap_or_default();
        let start = fen.starts_with(START) && !msg["lastMove"].is_string();
        if r.tab != tab || r.game.as_deref() != Some(game) || (game.is_empty() && start && !r.at_start) {
            r.config.enabled = false;
            // Carry the picker's increment only into this tab's next opening.
            if r.tab != tab || r.game.is_some() || home_pieces(fen) < 30 {
                r.config.time_control = None;
            }
            r.position.clear();
            tab.clone_into(&mut r.tab);
            r.game = Some(game.to_owned());
        }
        r.at_start = start;
        r.config.time_control = TimeControl::detect(msg, r.config.time_control, start);
    }
    r.seen = Some(std::time::Instant::now());
    r.config.available = allowed && sync && msg["coachBlocked"] != true
        && msg["gameResult"].as_str().unwrap_or_default().is_empty();
    if !r.config.available || msg["stopPlay"] == true { r.config.enabled = false; }
    let ap = r.config;
    let mut delay = ap.base_delay();
    if ap.enabled && ap.mode == Timing::HumanLike && fen.split_whitespace().nth(1) == msg["myColor"].as_str() {
        // Sample once per turn. Reader polls every 50 ms and must see a stable target.
        if r.position != fen {
            let mut sample = [128];
            let _ = getrandom::getrandom(&mut sample);
            r.pace = pace(fen, &msg["players"], sample[0]);
            fen.clone_into(&mut r.position);
        }
        delay = (delay as f32 * r.pace).round().clamp(1., 30.) as u8;
    } else {
        r.position.clear();
    }
    // Reader 2.4.0 applies the live low-clock cap for both variable modes.
    Some(serde_json::json!({"enabled":ap.enabled, "rank":ap.rank, "delay":delay,
        "adaptive":ap.mode != Timing::Fixed}))
}

pub fn players(msg: &serde_json::Value) -> serde_json::Value {
    use serde_json::json;
    let read = |side: &str| {
        let player = &msg["players"][side];
        let field = |name: &str, len: usize| player[name].as_str().unwrap_or_default()
            .chars().filter(|c| !c.is_control()).take(len).collect::<String>();
        json!({"name":field("name", 48), "clock":field("clock", 16),
            "rating":player["rating"].as_u64().filter(|n| (100..=4000).contains(n))})
    };
    json!({"you":read("you"),"opponent":read("opponent")})
}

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

pub const REGULAR: &[u8] = include_bytes!("../../assets/fonts/SpaceGrotesk_400Regular.ttf");
pub const BOLD: &[u8] = include_bytes!("../../assets/fonts/SpaceGrotesk_700Bold.ttf");
static URL: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn reset() {
    let mut url = URL.lock().unwrap();
    SESSION.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| Some(n + 3 - n % 3)).unwrap();
    *url = None;
}

pub fn select(target: usize, state: fn() -> String) -> Result<Option<String>, String> {
    if target == 0 {
        reset();
        return Ok(None);
    }
    let mut current = URL.lock().unwrap();
    if mode() == target { return Ok(current.clone()); }
    let ip = match target {
        1 => Ipv4Addr::LOCALHOST,
        2 => lan_address()?,
        _ => return Err("Unknown display".into()),
    };
    let server = Server::http((ip, 8787)).or_else(|_| Server::http((ip, 0)))
        .map_err(|e| e.to_string())?;
    let host = server.server_addr().to_ip().unwrap().to_string();
    let mut bytes = [0; 20];
    getrandom::getrandom(&mut bytes).map_err(|e| e.to_string())?;
    let key = format!("{:032x}", u128::from_le_bytes(bytes[..16].try_into().unwrap()));
    let pin = format!("{:06}", u32::from_le_bytes(bytes[16..].try_into().unwrap()) % 1_000_000);
    let url = if target == 2 { format!("http://{host}/#{pin}") } else { format!("http://{host}/") };
    let share = if target == 2 { qr_svg(&url) } else { String::new() };
    let html = include_str!("../../tunnel/index.html").replace("__VERSION__", env!("CARGO_PKG_VERSION"));
    let owner_page = html.replace("__KEY__", &key)
        .replace("__PIN__", if target == 2 { &pin } else { "" })
        .replace("<!--QR-->", &share);
    let guest_page = html.replace("__KEY__", "").replace("__PIN__", "");
    let next = (SESSION.load(Ordering::Acquire) / 3 + 1) * 3 + target;
    SESSION.store(next, Ordering::Release);
    *current = Some(url.clone());
    std::thread::spawn(move || {
        let mut limiter = Attempts::default();
        while SESSION.load(Ordering::Acquire) == next {
            let Ok(Some(req)) = server.recv_timeout(Duration::from_millis(150)) else { continue };
            if SESSION.load(Ordering::Acquire) != next { break; }
            let Some(std::net::IpAddr::V4(peer)) = req.remote_addr().map(|a| a.ip()) else { continue };
            let owner = peer == ip;
            let allowed = owner || (target == 2 && peer.is_private());
            let header = |name: &'static str| req.headers().iter()
                .find(|h| h.field.equiv(name)).map(|h| h.value.as_str());
            let forbidden = || Response::from_data(b"Forbidden".to_vec()).with_status_code(403);
            let serve = |data: &[u8], kind: &str| Response::from_data(data.to_vec())
                .with_header(Header::from_bytes("Content-Type", kind).unwrap());
            let response = if !allowed || header("Host") != Some(host.as_str()) {
                forbidden()
            } else {
                match (req.method(), req.url()) {
                    (&Method::Get, "/") => {
                        let page = if owner { &owner_page } else { &guest_page };
                        serve(page.as_bytes(), "text/html; charset=utf-8")
                            .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap())
                    }
                    (&Method::Get, "/regular.ttf") => serve(REGULAR, "font/ttf"),
                    (&Method::Get, "/bold.ttf") => serve(BOLD, "font/ttf"),
                    (&Method::Get, "/font-license") =>
                        serve(include_bytes!("../../assets/fonts/OFL.txt"), "text/plain"),
                    (&Method::Post, "/pair") if target == 2 => {
                        match limiter.check(header("X-Board-Pin"), &pin) {
                            200 => serve(key.as_bytes(), "text/plain"),
                            code => forbidden().with_status_code(code),
                        }
                    }
                    (&Method::Get, "/state") if header("X-Board-Key") == Some(key.as_str()) =>
                        serve(state().as_bytes(), "application/json"),
                    (&Method::Post, "/autoplay") if header("X-Board-Key") == Some(key.as_str()) => {
                        match header("X-Board-Control").and_then(|s| serde_json::from_str(s).ok()) {
                            Some(action) if control(action) => serve(b"{}", "application/json"),
                            _ => forbidden().with_status_code(409),
                        }
                    }
                    _ => forbidden(),
                }
            };
            let _ = req.respond(response
                .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap())
                .with_header(Header::from_bytes("X-Frame-Options", "DENY").unwrap())
                .with_header(Header::from_bytes("Referrer-Policy", "no-referrer").unwrap()));
        }
    });
    Ok(Some(url))
}

#[derive(Default)]
struct Attempts(std::collections::VecDeque<std::time::Instant>);

impl Attempts {
    fn check(&mut self, attempt: Option<&str>, pin: &str) -> u16 {
        self.0.retain(|t| t.elapsed() < Duration::from_secs(60));
        if self.0.len() >= 6 { return 429; }
        if attempt == Some(pin) { return 200; }
        self.0.push_back(std::time::Instant::now());
        403
    }
}

fn qr_svg(url: &str) -> String {
    use qrcodegen::{QrCode, QrCodeEcc};
    use std::fmt::Write;
    let Ok(qr) = QrCode::encode_text(url, QrCodeEcc::Medium) else { return String::new() };
    let size = qr.size() + 8;
    let mut path = String::new();
    for y in 0..qr.size() {
        for x in 0..qr.size() {
            if qr.get_module(x, y) { let _ = write!(path, "M{} {}h1v1h-1z", x, y); }
        }
    }
    format!(r#"<svg viewBox="-4 -4 {size} {size}" shape-rendering="crispEdges" role="img" aria-label="Scan to join"><path d="{path}"/></svg>"#)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpStream;

    #[test]
    fn pairing_is_limited() {
        let mut attempts = Attempts::default();
        assert_eq!(attempts.check(Some("012345"), "012345"), 200);
        for _ in 0..6 { assert_eq!(attempts.check(None, "012345"), 403); }
        assert_eq!(attempts.check(Some("012345"), "012345"), 429);
    }

    #[test]
    fn human_timing_accounts_for_development_and_both_clocks() {
        use serde_json::json;
        let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w - - 0 1";
        let middle = "r1bq1rk1/ppp2ppp/2np1n2/4p3/2B1P3/2NP1N2/PPP2PPP/R1BQ1RK1 w - - 0 1";
        let clocks = |ours, theirs| json!({"you":{"clock":ours},"opponent":{"clock":theirs}});
        let even = clocks("1:00", "1:00");
        let normal = pace(middle, &even, 128);
        assert!(pace(start, &even, 128) > normal);
        assert!(pace(middle, &clocks("1:00","0:40"), 128) > normal);
        assert!(pace(middle, &clocks("0:40","1:00"), 128) < normal);
        assert_eq!(pace(middle, &clocks("1:00",""), 128), normal);
        assert!(pace(middle, &even, 10) < normal && pace(middle, &even, 240) > normal);
        assert_eq!(seconds(&json!("0:04,5")), Some(4.5));
        assert_eq!(seconds(&json!("1:02:03")), Some(3723.));
    }

    #[test]
    fn presets_include_increment_and_reject_invalid_time_controls() {
        use serde_json::json;
        for (base, increment, expected) in [
            (30, 0, ("Bullet", 3)), (60, 0, ("Bullet", 5)), (120, 1, ("Bullet", 7)),
            (180, 0, ("Blitz", 10)), (180, 2, ("Blitz", 12)), (300, 5, ("Blitz", 15)),
            (600, 0, ("Rapid", 20)), (600, 5, ("Rapid", 23)), (900, 10, ("Rapid", 25)),
        ] {
            let msg = json!({"timeControl":{"base":base,"increment":increment}});
            assert_eq!(TimeControl::read(&msg).unwrap().preset(), expected);
        }
        for invalid in [json!({"base":0,"increment":0}), json!({"base":60,"increment":-1}),
                        json!({"base":u64::MAX,"increment":0}), json!({"base":300})] {
            assert!(TimeControl::read(&json!({"timeControl":invalid})).is_none());
        }
    }

    #[test]
    fn opening_clocks_correct_a_stale_format_and_keep_only_matching_increments() {
        use serde_json::json;
        let mut board = json!({"fen":format!("{START}w - - 0 1"),"timeControl":{"base":600,"increment":5}});
        let mut tc = TimeControl::detect(&board, None, true);
        assert_eq!(tc.unwrap().preset(), ("Rapid", 23));
        for (ours, theirs, expected) in [
            ("10:00", "10:00", ("Rapid", 23)),
            ("1:00", "10:00", ("Rapid", 23)), // One DOM clock still belongs to the previous game.
            ("0:59.4", "1:00", ("Bullet", 5)),
            ("", "", ("Bullet", 5)),
            ("3:00", "2:59", ("Blitz", 10)),
        ] {
            board["players"] = json!({"you":{"clock":ours},"opponent":{"clock":theirs}});
            tc = TimeControl::detect(&board, tc, true);
            assert_eq!(tc.unwrap().preset(), expected);
        }
        board["timeControl"] = json!({"base":180,"increment":2});
        tc = TimeControl::detect(&board, tc, true);
        assert_eq!(tc.unwrap().preset(), ("Blitz", 12));
        board["fen"] = json!("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b - - 0 1");
        board["timeControl"] = json!({"base":600,"increment":5});
        board["players"] = json!({"you":{"clock":"0:59"},"opponent":{"clock":"1:00"}});
        assert_eq!(TimeControl::detect(&board, tc, false).unwrap().preset(), ("Blitz", 12));
        assert_eq!(TimeControl::detect(&board, None, false).unwrap().preset(), ("Bullet", 5));
    }

    #[test]
    fn local_board_requires_key_and_scopes_playback_to_one_tab() {
        let url = select(1, || r#"{"status":"test"}"#.into()).unwrap().unwrap();
        let host = url.strip_prefix("http://").unwrap().trim_end_matches('/');
        assert!(host.starts_with("127.0.0.1:"));
        let request = |method: &str, target: &str, key: &str| {
            let mut conn = TcpStream::connect(host).unwrap();
            conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            write!(conn, "{method} /{target} HTTP/1.1\r\nHost: {host}\r\nX-Board-Key: {key}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            let mut response = String::new();
            conn.read_to_string(&mut response).unwrap();
            response
        };
        let page = request("GET", "", "none");
        assert!(page.contains("Cache-Control: no-store"));
        assert!(page.contains("id=\"autoDelay\"") && page.contains("data-mode=\"HumanLike\""));
        let key = page.split_once("data-key=\"").unwrap().1.split('"').next().unwrap();
        assert_eq!(key.len(), 32);
        assert!(request("GET", "state", key).contains(r#"{"status":"test"}"#));
        for target in ["state", "unchess-local/status"] {
            assert!(request("GET", target, "invalid").starts_with("HTTP/1.1 403"));
        }
        assert!(request("POST", "state", key).starts_with("HTTP/1.1 403"));
        assert!(request("POST", "autoplay", "invalid").starts_with("HTTP/1.1 403"));
        assert!(request("POST", "autoplay", key).starts_with("HTTP/1.1 409"));
        let board = serde_json::json!({"playTab":"a","kind":"dom_sync"});
        reader(&board,true);
        let header = format!("{key}\r\nX-Board-Control: {{\"Enabled\":true}}");
        assert!(request("POST", "autoplay", &header).starts_with("HTTP/1.1 200"));
        assert_eq!(reader(&board,true).unwrap()["enabled"], true);
        let mut turn = serde_json::json!({"playTab":"a","kind":"dom_sync","myColor":"w",
            "fen":"4k3/8/8/8/8/8/4P3/4K3 w - - 0 1","players":{"you":{"clock":"1:00"},"opponent":{"clock":"0:30"}}});
        let timing = format!("{key}\r\nX-Board-Control: {{\"Mode\":\"HumanLike\"}}");
        assert!(request("POST", "autoplay", &timing).starts_with("HTTP/1.1 200"));
        assert_eq!(autoplay().mode, Timing::HumanLike);
        let first = reader(&turn,true).unwrap();
        turn["players"]["you"]["clock"] = serde_json::json!("0:29");
        assert_eq!(reader(&turn,true).unwrap(), first);
        assert_eq!(first["adaptive"], true);
        assert!((1..=30).contains(&first["delay"].as_u64().unwrap()));
        assert!(control(Control::Mode(Timing::Fixed)));
        assert_eq!(reader(&turn,true).unwrap()["adaptive"], false);
        assert!(control(Control::Mode(Timing::Adaptive)));
        assert_eq!(reader(&turn,true).unwrap()["delay"], 10);
        assert!(reader(&serde_json::json!({"playTab":"b","kind":"dom_sync"}),true).is_none());
        assert!(!control(Control::Delay(31)));
        assert!(!control(Control::Rank(0)));
        reader(&serde_json::json!({"playTab":"a","kind":"tab_hidden"}),false);
        assert!(!autoplay().enabled);
        use serde_json::json;
        assert!(control(Control::Mode(Timing::HumanLike)));
        assert!(control(Control::Delay(14)));
        let mut lobby = json!({"playTab":"a","kind":"dom_diag","timeControl":{"base":600,"increment":0}});
        reader(&lobby,false);
        assert_eq!(autoplay().base_delay(), 20);
        lobby["timeControl"]["base"] = json!(60);
        reader(&lobby,false);
        assert_eq!(autoplay().base_delay(), 5);
        assert!(!control(Control::Enabled(true)));
        lobby["kind"] = json!("dom_sync");
        lobby["timePreview"] = json!(true);
        lobby["timeControl"] = json!({"base":180,"increment":2});
        reader(&lobby,true);
        assert!(!autoplay().available);
        let new_game = json!({"playTab":"a","kind":"dom_sync","gameId":"blitz","fen":format!("{START}w - - 0 1"),
            "players":{"you":{"clock":"2:59.9"},"opponent":{"clock":"3:00"}}});
        reader(&new_game,true);
        assert_eq!(autoplay().base_delay(), 12);
        assert!(autoplay().available);
        turn["gameId"] = json!("late");
        reader(&turn,true);
        assert_eq!(autoplay().base_delay(), 14); // Late join without metadata.
        turn["gameId"] = json!("rapid");
        turn["fen"] = json!(format!("{START}w - - 0 1"));
        turn["players"] = json!({"you":{"clock":"9:59"},"opponent":{"clock":"10:00"}});
        reader(&turn,true);
        assert_eq!(autoplay_json()["base_delay"], 20);
        assert!(autoplay().time_label().contains("estimated"));
        turn["fen"] = json!("r1bq1rk1/ppp2ppp/2np1n2/4p3/2B1P3/2NP1N2/PPP2PPP/R1BQ1RK1 w - - 0 1");
        turn["players"] = json!({"you":{"clock":"1:00"},"opponent":{"clock":"0:58"}});
        reader(&turn,true);
        assert_eq!(autoplay().base_delay(), 20);
        turn["timeControl"] = json!({"base":600,"increment":5});
        reader(&turn,true);
        assert_eq!(autoplay().base_delay(), 23);
        let manual = format!("{key}\r\nX-Board-Control: {{\"AutoDelay\":false}}");
        assert!(request("POST", "autoplay", &manual).starts_with("HTTP/1.1 200"));
        assert_eq!(autoplay().base_delay(), 14);
        assert!(control(Control::AutoDelay(true)));
        assert!(control(Control::Enabled(true)));
        turn["gameId"] = json!("bullet");
        turn["fen"] = json!(format!("{START}w - - 0 1"));
        reader(&turn,true);
        assert!(!autoplay().enabled);
        assert_eq!(autoplay().base_delay(), 5);
        for mode in [Timing::Fixed, Timing::Adaptive] {
            assert!(control(Control::Mode(mode)));
            assert_eq!(autoplay().base_delay(), 14);
        }
        assert!(control(Control::Delay(10)));
        reader(&json!({"playTab":"a","kind":"tab_hidden"}),false);
        reset();
        assert_eq!(mode(), 0);
    }
}
