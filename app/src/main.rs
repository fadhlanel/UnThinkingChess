#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod chess;
mod display;
#[cfg(target_os = "windows")]
mod discord;
mod engine;
#[cfg(target_os = "windows")]
mod mods;
mod openings;
mod review;
#[cfg(target_os = "windows")]
mod settings;
mod theme;
#[cfg(target_os = "windows")]
mod ui;
#[cfg(target_os = "windows")]
mod updater;
#[cfg(target_os = "windows")]
mod win;

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
fn main() {
    if let Err(error) = linux::run() {
        eprintln!("UnThinkingChess Linux overlay failed: {error}");
        std::process::exit(1);
    }
}

#[cfg(all(not(target_os = "windows"), not(target_os = "linux")))]
fn main() {
    println!("UnThinkingChess overlay supports Windows and Linux only.");
    std::process::exit(0);
}

#[cfg(target_os = "windows")]
fn main() {
    imp::run();
}

#[cfg(target_os = "windows")]
mod imp {

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use crate::chess::{self, Color, Line, PieceKind, Position};
use crate::discord;
use crate::display;
use crate::engine;
use crate::mods;
use crate::openings::{self, Category};
use crate::settings;
use crate::theme;
use crate::ui::{self, Arrow, Badge, Hit, Row, Surface, UiState};
use crate::updater::{self, UpdateState};
use crate::win::*;

const PORT: u16 = 47821;
const EXT_ID: &str = "acjimjgicjhodpccndppppppbhonhloj";
const TAB_STALE_MS: u64 = 12000;
fn request_target(head: &str) -> Option<&str> {
    let mut parts = head.lines().next()?.split_whitespace();
    let _method = parts.next()?;
    parts.next()
}

fn tunnel_json(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn tunnel_state() -> String {
    let st = app().lock().unwrap();
    if st.state.review.outcome.is_none() && (!TAB_VISIBLE.load(Ordering::Relaxed) || unsafe { GetTickCount64() }.saturating_sub(LAST_DOM_MS.load(Ordering::Relaxed)) > TAB_STALE_MS) {
        return serde_json::json!({"status":"Keep the game visible in a separate window",
            "autoplay":display::autoplay()}).to_string();
    }
    let s = &st.state;
    let lines = s.rows.iter().map(|r| serde_json::json!({
        "uci": r.uci, "mv": r.mv, "eval": r.eval, "pv": r.pv
    })).collect::<Vec<_>>();
    serde_json::json!({
        "autoplay":display::autoplay(), "review":s.review.json(), "arrow_colors":s.arrow_colors, "fen":s.fen, "best_move":s.rows.first().map(|r| &r.uci),
        "eval":s.head_eval, "eval_pct":s.eval_white_pct, "players":s.players,
        "engine":if s.adaptive { format!("Human Auto {}",s.effective_elo) } else { engine::label(s.human_elo) },
        "status":s.status, "tab_active":st.tab_active, "my_color":s.my_color, "lines":lines
    }).to_string()
}

#[derive(Clone, Copy)]
struct BoardBox {
    x: i32,
    y: i32,
    cell: i32,
}

impl BoardBox {
    fn center(&self, sq: u8, flipped: bool) -> (f64, f64) {
        let f = (sq % 8) as i32;
        let r = (sq / 8) as i32;
        let col = if flipped { 7 - f } else { f };
        let row = if flipped { r } else { 7 - r };
        (
            self.x as f64 + (col as f64 + 0.5) * self.cell as f64,
            self.y as f64 + (row as f64 + 0.5) * self.cell as f64,
        )
    }
}

struct DomSnap {
    play: serde_json::Value,
    box_: BoardBox,
    pos: Position,
    my_color: Color,
    game_id: String,
    report: crate::review::Report,
    coach_blocked: bool,
    site: String,
}

struct App {
    arrows_hwnd: HWND,
    panel_hwnd: HWND,
    fab_hwnd: HWND,
    state: UiState,
    rendered_rev: u64,
    scale: f64,
    browser_fg: bool,
    tab_active: bool,
    panel_moved: bool,
    fab_moved: bool,
    fab_dragging: bool,
    fab_drag_moved: bool,
    fab_drag_start: POINT,
    fab_drag_origin: POINT,
    hover: Hit,
    fab_hover: bool,
    applied_excl: Option<bool>,
    reset_stats: bool,
}

unsafe impl Send for App {}

static APP: OnceLock<Mutex<App>> = OnceLock::new();
static DOM: OnceLock<Mutex<Option<DomSnap>>> = OnceLock::new();
static ENGINE_WAKE: OnceLock<Mutex<Option<std::thread::Thread>>> = OnceLock::new();
static LAST_DOM_MS: AtomicU64 = AtomicU64::new(0);
static LAST_PING_MS: AtomicU64 = AtomicU64::new(0);
static LAST_AFF_CHECK_MS: AtomicU64 = AtomicU64::new(0);
static TAB_VISIBLE: AtomicBool = AtomicBool::new(false);
static CAPTURE_VISIBLE: AtomicBool = AtomicBool::new(false);
static PANIC_HIDDEN: AtomicBool = AtomicBool::new(false);
static F8_PRESSED: AtomicBool = AtomicBool::new(false);
static F9_PRESSED: AtomicBool = AtomicBool::new(false);
static F10_PRESSED: AtomicBool = AtomicBool::new(false);

extern "system" {
    fn GetAsyncKeyState(vkey: i32) -> i16;
    fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> HANDLE;
    fn Process32FirstW(h_snapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> i32;
    fn Process32NextW(h_snapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(hwnd: HWND, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
}

#[repr(C)]
struct PROCESSENTRY32W {
    dw_size: u32,
    cnt_usage: u32,
    th32_process_id: u32,
    th32_default_heap_id: usize,
    th32_module_id: u32,
    cnt_threads: u32,
    th32_parent_process_id: u32,
    pc_pri_class_base: i32,
    dw_flags: u32,
    sz_exe_file: [u16; 260],
}

fn wake_engine() {
    if let Some(m) = ENGINE_WAKE.get() {
        if let Some(ref t) = *m.lock().unwrap() {
            t.unpark();
        }
    }
}

fn app() -> &'static Mutex<App> {
    APP.get_or_init(|| {
        Mutex::new(App {
            arrows_hwnd: null_mut(),
            panel_hwnd: null_mut(),
            fab_hwnd: null_mut(),
            state: UiState::default(),
            rendered_rev: u64::MAX,
            scale: 1.0,
            browser_fg: false,
            tab_active: false,
            panel_moved: false,
            fab_moved: false,
            fab_dragging: false,
            fab_drag_moved: false,
            fab_drag_start: POINT::default(),
            fab_drag_origin: POINT::default(),
            hover: Hit::None,
            fab_hover: false,
            applied_excl: None,
            reset_stats: false,
        })
    })
}

fn dom() -> &'static Mutex<Option<DomSnap>> {
    DOM.get_or_init(|| Mutex::new(None))
}

fn stealth_tag() -> u32 {
    let t = unsafe { GetTickCount64() };
    let pid = std::process::id() as u64;
    let mut h = 0xcbf29ce484222325u64 ^ t ^ (pid << 16);
    h = h.wrapping_mul(0x100000001b3);
    (h ^ (h >> 32)) as u32
}

fn recorder_running() -> bool {
    // Pure Win32 Toolhelp32 snapshot: zero child processes, zero cmd flash, <0.2ms
    unsafe {
        let snap = CreateToolhelp32Snapshot(0x00000002, 0);
        if snap.is_null() || snap == (-1isize) as HANDLE {
            return false;
        }
        let mut pe: PROCESSENTRY32W = std::mem::zeroed();
        pe.dw_size = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        const RECS: [&str; 6] = ["obs64.exe", "obs32.exe", "streamlabs", "bandicam", "xsplit", "sharex.exe"];
        let mut found = false;
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                let len = pe.sz_exe_file.iter().position(|&c| c == 0).unwrap_or(260);
                let name = String::from_utf16_lossy(&pe.sz_exe_file[..len]).to_ascii_lowercase();
                if RECS.iter().any(|r| name.contains(r)) {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        found
    }
}

fn open_url(url: &str) {
    let op = wide("open");
    let u = wide(url);
    unsafe {
        ShellExecuteW(null_mut(), op.as_ptr(), u.as_ptr(), null_mut(), null_mut(), 1);
    }
}

fn apply_affinity(st: &mut App) {
    let want = st.state.hide_shot || (st.state.hide_rec && recorder_running());
    if st.applied_excl == Some(want) { return; }
    st.applied_excl = Some(want);
    let aff = if CAPTURE_VISIBLE.load(Ordering::Relaxed) || !want { WDA_NONE } else { WDA_EXCLUDEFROMCAPTURE };
    unsafe {
        for hwnd in [st.arrows_hwnd, st.panel_hwnd, st.fab_hwnd] {
            if !hwnd.is_null() {
                if SetWindowDisplayAffinity(hwnd, aff) == 0 && aff == WDA_EXCLUDEFROMCAPTURE {
                    SetWindowDisplayAffinity(hwnd, 0x1);
                }
            }
        }
    }
}

fn render_all(force: bool) {
    let (s, sc, hover, fhover, show_ok, pmoved, fmoved, ah, ph, fh) = {
        let mut st = app().lock().unwrap();
        if !force && st.rendered_rev == st.state.rev { return; }
        apply_affinity(&mut st);
        st.rendered_rev = st.state.rev;
        let now = unsafe { GetTickCount64() };
        let last_ping = LAST_PING_MS.load(Ordering::Relaxed);
        let ping_fresh = last_ping != 0 && now.saturating_sub(last_ping) <= 3200;
        // Show panel & FAB on active supported tabs (Chess.com, Lichess, Duolingo) when supported_tabs_only is ON.
        let tabs_ok = !st.state.supported_tabs_only || ping_fresh;
        let show_ok = !PANIC_HIDDEN.load(Ordering::Relaxed)
            && (CAPTURE_VISIBLE.load(Ordering::Relaxed) || (st.browser_fg && tabs_ok));
        (
            st.state.clone(), st.scale, st.hover, st.fab_hover, show_ok,
            st.panel_moved, st.fab_moved, st.arrows_hwnd, st.panel_hwnd, st.fab_hwnd,
        )
    };
    SURFS.with(|cell| {
        let mut surfs = cell.borrow_mut();
        unsafe {
            ui::render_arrows(&mut surfs.0, ah, &s, sc, show_ok && display::mode() == 0 && (!s.arrows.is_empty() || s.badge.active));
            ui::render_panel(&mut surfs.1, ph, &s, sc, hover, show_ok, pmoved);
            ui::render_fab(&mut surfs.2, fh, &s, sc, fhover, show_ok, fmoved);
        }
    });
}

thread_local! {
    static SURFS: std::cell::RefCell<(Surface, Surface, Surface)> =
        std::cell::RefCell::new((Surface::new(), Surface::new(), Surface::new()));
}

const UPDATE_NOTICE: UINT = WM_APP + 2;
const UPDATE_ERROR: UINT = WM_APP + 3;

fn start_update(manual: bool) {
    let (channel, install, previous) = {
        let mut st = app().lock().unwrap();
        let s = &mut st.state;
        if s.update.busy() { return; }
        let previous = match &s.update {
            UpdateState::Available(release) => Some(release.clone()),
            _ => None,
        };
        let install = manual && previous.is_some();
        if install {
            s.update = UpdateState::Installing;
            s.update_status = "Downloading and verifying…".into();
        } else {
            s.update = UpdateState::Checking;
            s.update_status = format!("Checking {}…", s.update_channel.label());
        }
        s.rev = s.rev.wrapping_add(1);
        (s.update_channel, install, previous)
    };
    render_all(false);

    std::thread::spawn(move || {
        let mut notice = WM_APP + 1;
        let (state, status) = if install {
            let release = previous.unwrap();
            match updater::install(&release, CAPTURE_VISIBLE.load(Ordering::Relaxed)) {
                Ok(()) => std::process::exit(0),
                Err(error) => {
                    notice = UPDATE_ERROR;
                    (UpdateState::Idle, error)
                }
            }
        } else {
            match updater::check(channel) {
                Ok(Some(release)) => {
                    if previous.as_ref().map(|r| &r.version) != Some(&release.version) {
                        notice = UPDATE_NOTICE;
                    }
                    let msg = format!("v{} available · Update and restart", release.version);
                    (UpdateState::Available(release), msg)
                }
                Ok(None) => (UpdateState::Idle, format!("Up to date · v{}", updater::CURRENT_VERSION)),
                Err(error) => (UpdateState::Idle, format!("Check failed: {error}")),
            }
        };
        let ah = {
            let mut st = app().lock().unwrap();
            st.state.update = state;
            st.state.update_status = status;
            st.state.rev = st.state.rev.wrapping_add(1);
            st.arrows_hwnd
        };
        unsafe { PostMessageW(ah, notice, 0, 0); }
    });
}

unsafe fn show_update_notice(error: bool) {
    let message = {
        let st = app().lock().unwrap();
        if error {
            st.state.update_status.clone()
        } else if let UpdateState::Available(release) = &st.state.update {
            format!("UnThinkingChess v{} is available. You have v{}.\n\nUpdate and restart now?\nChoose No to update later from Home.",
                release.version, updater::CURRENT_VERSION)
        } else { return; }
    };
    let flags = if error { 0x30 } else { 0x40 | 0x04 | 0x100 }; // Yes/No, default No
    if MessageBoxW(null_mut(), wide(&message).as_ptr(), wide("UnThinkingChess Update").as_ptr(), flags) == 6 {
        start_update(true);
    }
}

fn handle_payload(body: &str) -> Option<String> {
    if body == "__MODS__" {
        let st = app().lock().unwrap();
        return Some(mods::to_json(&st.state.mods));
    }
    if body == "__THEME__" {
        let st = app().lock().unwrap();
        let base = theme::get(st.state.theme_idx);
        let th = if !st.state.custom_theme_path.is_empty() {
            theme::load_custom_overrides(&st.state.custom_theme_path, base)
        } else {
            base
        };
        return Some(theme::to_json(&th, st.state.text_pct, st.state.ui_pct, &st.state.custom_theme_path));
    }
    if body == "__RPC__" {
        let st = app().lock().unwrap();
        return Some(format!(
            "{{\"enabled\":{},\"site\":\"{}\",\"color\":\"{}\",\"phase\":\"{}\"}}",
            st.state.discord_rpc, st.state.site, st.state.my_color, st.state.phase
        ));
    }
    if body == "__STATUS__" {
        let now = unsafe { GetTickCount64() };
        let last = LAST_DOM_MS.load(Ordering::Relaxed);
        let age = if last == 0 { -1i64 } else { now.saturating_sub(last) as i64 };
        let st = app().lock().unwrap();
        let th_name = if !st.state.custom_theme_path.is_empty() { "Custom" } else { theme::get(st.state.theme_idx).name };
        let best_move = st.state.rows.first().map(|r| r.mv.as_str()).unwrap_or("");
        return Some(format!(
            "{{\"version\":{},\"theme\":{},\"discord_rpc\":{},\"depth\":{},\"human_elo\":{},\"dom_age_ms\":{},\"tab_active\":{},\"visible\":{},\"browser_fg\":{},\"site\":{},\"fen\":{},\"rows\":{},\"arrows\":{},\"best_move\":{},\"eval\":{},\"engine\":{},\"status\":{}}}",
            tunnel_json(updater::CURRENT_VERSION), tunnel_json(th_name), st.state.discord_rpc, st.state.depth, st.state.human_elo,
            age, st.tab_active, st.state.visible, st.browser_fg, tunnel_json(&st.state.site),
            tunnel_json(&st.state.fen), st.state.rows.len(), st.state.arrows.len(),
            tunnel_json(best_move), tunnel_json(&st.state.head_eval), tunnel_json(&st.state.engine_mode),
            tunnel_json(&st.state.status)
        ));
    }
    let payload: serde_json::Value = serde_json::from_str(body).ok()?;
    let kind = payload["kind"].as_str()?;
    if kind == "tab_ping" {
        let site = payload["site"].as_str().unwrap_or("Chess.com").to_owned();
        unsafe { LAST_PING_MS.store(GetTickCount64(), Ordering::Relaxed); }
        {
            let mut st = app().lock().unwrap();
            st.state.site = site.clone();
            discord::update(st.state.discord_rpc, &format!("UnThinkingChess v{}", updater::CURRENT_VERSION), &format!("Browsing {site}"));
        }
        return Some("{\"ok\":true}".into());
    }
    if matches!(kind, "tab_hidden" | "dom_diag") { display::reader(&payload, false); }
    if kind == "tab_hidden" {
        TAB_VISIBLE.store(false, Ordering::Relaxed);
        let ah = {
            let mut st = app().lock().unwrap();
            st.tab_active = false;
            st.state.arrows.clear();
            st.state.badge.active = false;
            st.state.rev = st.state.rev.wrapping_add(1);
            st.arrows_hwnd
        };
        if !ah.is_null() { unsafe { PostMessageW(ah, WM_APP + 1, 0, 0); } }
        return Some("{\"ok\":true}".into());
    }
    if kind == "dom_sync" {
        let fen = payload["fen"].as_str()?;
        let pos = Position::from_fen(fen)?;
        let my_color = if payload["myColor"] == "b" { Color::Black } else { Color::White };
        let x = payload["x"].as_f64().unwrap_or(0.0).round() as i32;
        let y = payload["y"].as_f64().unwrap_or(0.0).round() as i32;
        let cell = payload["cell"].as_f64().unwrap_or(64.0).round() as i32;
        if !(20..=2048).contains(&cell) || x.unsigned_abs() > 1_000_000 || y.unsigned_abs() > 1_000_000 { return None; }
        let coach_blocked = payload["coachBlocked"] == true;
        let site = payload["site"].as_str().unwrap_or("Chess.com").to_owned();
        let mut snap = DomSnap {
            play: serde_json::Value::Null,
            box_: BoardBox { x, y, cell },
            pos,
            my_color,
            game_id: format!("{site}/{}", payload["gameId"].as_str().unwrap_or_default()),
            report: crate::review::Report::read(&payload),
            coach_blocked,
            site: site.clone(),
        };
        let play = {
            let mut current = dom().lock().unwrap();
            if snap.report.play_ms.is_some() && !coach_blocked {
                if let Some(old) = current.as_ref().filter(|old| !old.coach_blocked &&
                    old.game_id == snap.game_id && old.pos == snap.pos &&
                    old.my_color == my_color && old.report == snap.report) {
                    snap.play = old.play.clone();
                }
            }
            let reply = snap.play.clone();
            *current = Some(snap);
            reply
        };
        unsafe {
            let t = GetTickCount64();
            LAST_DOM_MS.store(t, Ordering::Relaxed);
            LAST_PING_MS.store(t, Ordering::Relaxed);
        }
        TAB_VISIBLE.store(true, Ordering::Relaxed);
        let control;
        {
            let mut st = app().lock().unwrap();
            st.tab_active = true;
            st.state.site = site;
            control = display::reader(&payload, st.state.enabled && !PANIC_HIDDEN.load(Ordering::Relaxed) && play != "ended");
            st.state.players = if coach_blocked { serde_json::Value::Null } else { display::players(&payload) };
            if payload["playMs"].is_number() && (!st.state.enabled || PANIC_HIDDEN.load(Ordering::Relaxed)) {
                return Some(serde_json::json!({"ok":true,"play":"paused"}).to_string());
            }
        }
        wake_engine();
        return Some(serde_json::json!({"ok":true,"play":play,"control":control}).to_string());
    }
    if kind == "dom_diag" {
        let has_b = payload["hasBoard"] == true;
        let pcnt = payload["piecesCount"].as_f64().unwrap_or(0.0) as i32;
        let site = payload["site"].as_str().unwrap_or("Chess.com").to_owned();
        if !has_b || pcnt < 2 {
            // Stay hidden on home/lobby/non-game pages and empty decorative boards
            TAB_VISIBLE.store(false, Ordering::Relaxed);
            let ah = {
                let mut st = app().lock().unwrap();
                st.tab_active = false;
                st.state.site = site;
                st.state.arrows.clear();
                st.state.rows.clear();
                st.state.badge.active = false;
                st.state.rev = st.state.rev.wrapping_add(1);
                st.arrows_hwnd
            };
            if !ah.is_null() { unsafe { PostMessageW(ah, WM_APP + 1, 0, 0); } }
            return Some("{\"ok\":true}".into());
        }
        let msg = format!("Board found ({pcnt} pieces) \u{2014} waiting\u{2026}");
        unsafe {
            let t = GetTickCount64();
            LAST_DOM_MS.store(t, Ordering::Relaxed);
            LAST_PING_MS.store(t, Ordering::Relaxed);
        }
        TAB_VISIBLE.store(true, Ordering::Relaxed);
        let ah = {
            let mut st = app().lock().unwrap();
            st.tab_active = true;
            st.state.site = site;
            st.state.arrows.clear();
            st.state.badge.active = false;
            if st.state.rows.is_empty() && st.state.status != msg {
                st.state.status = msg;
            }
            st.state.rev = st.state.rev.wrapping_add(1);
            st.arrows_hwnd
        };
        if !ah.is_null() { unsafe { PostMessageW(ah, WM_APP + 1, 0, 0); } }
        return Some("{\"ok\":true}".into());
    }
    None
}

fn serve_http() {
    let Ok(listener) = TcpListener::bind(("127.0.0.1", PORT)) else { return; };
    for mut stream in listener.incoming().flatten() {
        std::thread::spawn(move || {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(1200)));
            let _ = stream.set_write_timeout(Some(Duration::from_millis(1200)));
            let mut raw = Vec::with_capacity(2048);
            let mut buf = [0u8; 2048];
            let mut hdr_end = None;
            let mut clen = 0usize;
            loop {
                let Ok(n) = stream.read(&mut buf) else { break; };
                if n == 0 { break; }
                raw.extend_from_slice(&buf[..n]);
                if hdr_end.is_none() {
                    if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        hdr_end = Some(pos);
                        let h = String::from_utf8_lossy(&raw[..pos]).to_ascii_lowercase();
                        for l in h.lines() {
                            if let Some(v) = l.strip_prefix("content-length:") {
                                clen = v.trim().parse().unwrap_or(0);
                            }
                        }
                    }
                }
                if let Some(he) = hdr_end {
                    if raw.len() >= he + 4 + clen { break; }
                }
                if raw.len() > 512 * 1024 { break; }
            }
            let Some(he) = hdr_end else { return; };
            let head = String::from_utf8_lossy(&raw[..he]);
            let body = String::from_utf8_lossy(&raw[(he + 4)..((he + 4 + clen).min(raw.len()))]);
            let target = request_target(&head).unwrap_or("");
            let path = target.split_once('?').map(|(p, _)| p).unwrap_or(target);
            let (code, status, reply, content_type) = if head.starts_with("OPTIONS ") {
                (204, "No Content", None, "application/json")
            } else if head.starts_with("GET ") && path.starts_with("/unchess-local/mods") {
                (200, "OK", handle_payload("__MODS__"), "application/json")
            } else if head.starts_with("GET ") && path.starts_with("/unchess-local/theme") {
                (200, "OK", handle_payload("__THEME__"), "application/json")
            } else if head.starts_with("GET ") && path.starts_with("/unchess-local/rpc") {
                (200, "OK", handle_payload("__RPC__"), "application/json")
            } else if head.starts_with("GET ") && path.starts_with("/unchess-local/") {
                (200, "OK", handle_payload("__STATUS__"), "application/json")
            } else if head.starts_with("POST ") && path.starts_with("/unchess-local/") {
                match handle_payload(&body) {
                    Some(r) => (200, "OK", Some(r), "application/json"),
                    None => (204, "No Content", None, "application/json"),
                }
            } else {
                (404, "Not Found", None, "text/plain")
            };
            let b = reply.as_deref().unwrap_or("");
            let resp = format!(
                "HTTP/1.1 {code} {status}\r\n\
                 Access-Control-Allow-Origin: *\r\n\
                 Access-Control-Allow-Private-Network: true\r\n\
                 Access-Control-Allow-Methods: POST, GET, OPTIONS\r\n\
                 Access-Control-Allow-Headers: content-type\r\n\
                 Content-Type: {content_type}\r\n\
                 Content-Length: {}\r\n\
                 Connection: close\r\n\r\n{}",
                b.len(), b
            );
            let _ = stream.write_all(resp.as_bytes());
        });
    }
}

fn engine_loop() {
    *ENGINE_WAKE.get_or_init(|| Mutex::new(None)).lock().unwrap() = Some(std::thread::current());
    let mut game = crate::review::Game::default();
    let mut cached_key: u64 = 0;
    let mut cached_lines: Vec<Line> = Vec::new();
    let mut notify_until: u64 = 0;

    loop {
        std::thread::park_timeout(Duration::from_millis(60));
        let now = unsafe { GetTickCount64() };
        let last_dom = LAST_DOM_MS.load(Ordering::Relaxed);
        if !TAB_VISIBLE.load(Ordering::Relaxed) || last_dom == 0 || now.saturating_sub(last_dom) > TAB_STALE_MS {
            continue;
        }
        let (bfg, enabled, show_opp, show_arrows, mc_en, best_only, depth, human_elo, bcat, bidx, sc, ah, reset_req, eng_mode, sf_path, adaptive) = {
            let mut st = app().lock().unwrap();
            let rr = st.reset_stats;
            if rr { st.reset_stats = false; }
            (
                st.browser_fg, st.state.enabled, st.state.show_opp, st.state.show_arrows,
                st.state.move_class, st.state.best_only, st.state.depth, st.state.human_elo,
                st.state.book_cat, st.state.book_idx, st.scale, st.arrows_hwnd, rr,
                st.state.engine_mode.clone(), st.state.stockfish_path.clone(),
                st.state.adaptive,
            )
        };
        if reset_req {
            game.review.clear_counts();
        }
        if !bfg && display::mode() == 0 { continue; }
        let engine_path = sf_path.clone();
        let mut engine = engine::Engine::new(engine::EngineConfig {
            kind: engine::EngineKind::parse(&eng_mode),
            stockfish_path: Some(sf_path).filter(|p| !p.trim().is_empty()),
        });

        let (bbox, observed, my_color, site, game_id, reported) = {
            let guard = dom().lock().unwrap();
            let Some(ref d) = *guard else { continue; };
            if d.coach_blocked || d.pos.sq.iter().all(|s| s.is_none()) {
                let blocked = d.coach_blocked;
                drop(guard);
                let mut st = app().lock().unwrap();
                st.state.arrows.clear();
                st.state.rows.clear();
                st.state.badge.active = false;
                st.state.status = if blocked { "Disabled in Play with Coach".into() } else { "Waiting for board pieces\u{2026}".into() };
                st.state.rev = st.state.rev.wrapping_add(1);
                continue;
            }
            (d.box_, d.pos.clone(), d.my_color, d.site.clone(), d.game_id.clone(), d.report.clone())
        };
        engine.time_cap = reported.play_ms;
        let change = game.observe(&observed, my_color, &game_id, &reported, &engine);
        let pos = game.position().clone();
        let changed = change.changed;
        let finished = game.review.outcome.is_some();
        let classify = !finished && (mc_en || adaptive || display::mode() != 0);
        if change.reset {
            cached_lines.clear();
            cached_key = 0;
            notify_until = 0;
        }

        let my_turn = pos.turn == my_color;
        let flipped = my_color == Color::Black;
        let mut note_up: Option<String> = None;
        let badge = game.review.badge.as_ref().filter(|_| mc_en && enabled).map(|grade| {
            let (cx, cy) = bbox.center(grade.to, flipped);
            Badge {
                active: true,
                x: (cx + bbox.cell as f64 * 0.32) / sc,
                y: (cy - bbox.cell as f64 * 0.32) / sc,
                radius: (bbox.cell as f64 * 0.17).max(8.0) / sc,
                color: grade.color,
                symbol: grade.symbol.to_string(),
            }
        }).unwrap_or_default();
        let mut opp_up: Option<String> = None;

        if changed {
            if let Some(played) = change.played {
                let mtxt = played.text;
                let who = if played.by == Color::White { "White" } else { "Black" };
                if played.by != my_color && !finished {
                    opp_up = Some(format!("Opponent played {mtxt} - Your turn"));
                    notify_until = now + 4500;
                } else {
                    opp_up = Some(String::new());
                    notify_until = 0;
                }
                if let Some((key, _, _, loss)) = played.grade.filter(|_| mc_en) {
                    note_up = Some(format!(
                        "{who} played {mtxt} \u{2014} {key}{}",
                        if loss < 0.5 { String::new() } else { format!(" (\u{2212}{}%)", loss.round() as i32) }
                    ));
                }
            }
        } else if notify_until != 0 && now > notify_until {
            opp_up = Some(String::new());
            notify_until = 0;
        }

        let active_turn = !finished && enabled && (my_turn || show_opp);
        let level = game.review.configure_auto(human_elo, adaptive.then_some(reported.ratings));
        let desired = if my_turn { game.review.desired_loss() } else { None };
        let (eff_d, eff_ms) = engine::limits(level, depth);
        use std::hash::{Hash, Hasher};
        let mut config = std::collections::hash_map::DefaultHasher::new();
        (level, &engine_path, classify, desired.is_some(), pos.ep, reported.play_ms).hash(&mut config);
        let search_key = config.finish() ^ pos.hash() ^ ((eff_d as u64) << 48) ^ ((bcat as u64) << 40) ^ ((bidx as u64) << 32);

        let mut lines = if active_turn || classify {
            if cached_key == search_key && (!cached_lines.is_empty() || human_elo == 0) {
                cached_lines.clone()
            } else {
                let found = engine.candidates(&pos, eff_d, eff_ms, desired.is_some());
                if reported.play_ms.is_none() && active_turn && human_elo > 0 && !found.is_empty() && changed {
                    let gap = found.get(1).map(|s| (found[0].win - s.win).abs()).unwrap_or(50.0);
                    let spread = found.get(2).map(|s| (found[0].win - s.win).abs()).unwrap_or(10.0);
                    let delay = if gap >= 18.0 || pos.legal_moves().len() <= 3 { 30 + (now % 60) }
                        else if spread < 3.0 { 160 + (now % 140) }
                        else { 70 + (now % 90) };
                    std::thread::sleep(Duration::from_millis(delay));
                }
                game.lines = if classify {
                    if reported.play_ms.is_some() || desired.is_some() || eff_d >= 7 || found.is_empty() { found.clone() } else { engine.search(&pos, 7, 450) }
                } else {
                    Vec::new()
                };
                cached_key = search_key;
                cached_lines = found.clone();
                found
            }
        } else {
            if changed {
                cached_key = 0;
                cached_lines.clear();
            }
            Vec::new()
        };

        // Keep lines STRICTLY sorted best-first so #1 is always >= #2 >= #3
        lines.sort_by(|a, b| {
            let sa = a.mate.map(|m| if m > 0 { 1_000_000 - m } else { -1_000_000 - m }).unwrap_or_else(|| a.cp.unwrap_or(0));
            let sb = b.mate.map(|m| if m > 0 { 1_000_000 - m } else { -1_000_000 - m }).unwrap_or_else(|| b.cp.unwrap_or(0));
            sb.cmp(&sa)
                .then_with(|| a.mv.from.cmp(&b.mv.from))
                .then_with(|| a.mv.to.cmp(&b.mv.to))
                .then_with(|| a.mv.promo.cmp(&b.mv.promo))
        });
        for (i, l) in lines.iter_mut().enumerate() { l.rank = (i + 1) as i32; }

        let evaluation = lines.first().cloned();
        if adaptive && my_turn {
            engine::human_order(&mut lines, level, game.choice_seed(), desired);
            lines.truncate(3);
        }
        // Optional opening book override promoted cleanly to #1
        if active_turn && human_elo != 0 && !lines.is_empty() {
            if let Some(bmv) = openings::lookup(&pos, bcat, bidx) {
                if let Some(p) = lines.iter().position(|l| l.mv == bmv) {
                    let mut ch = lines.remove(p);
                    ch.rank = 1;
                    lines.insert(0, ch);
                } else {
                    lines.insert(0, Line { rank: 1, mv: bmv, cp: Some(30), mate: None, win: 53.0, pv: vec![bmv] });
                    lines.truncate(3);
                }
                for (i, l) in lines.iter_mut().enumerate() { l.rank = (i + 1) as i32; }
            }
        }

        let (mut wm, mut bm, mut np, mut cnt) = (0, 0, 0, 0);
        for p in pos.sq.iter().flatten() {
            cnt += 1;
            let v = match p.kind {
                PieceKind::Pawn => 1, PieceKind::Knight | PieceKind::Bishop => 3,
                PieceKind::Rook => 5, PieceKind::Queen => 9, PieceKind::King => 0,
            };
            if p.kind != PieceKind::Pawn && p.kind != PieceKind::King { np += 1; }
            if p.color == Color::White { wm += v; } else { bm += v; }
        }
        let mat_diff = wm - bm;
        let mat_lbl = if mat_diff == 0 { "Even".into() }
            else if mat_diff > 0 { format!("White +{mat_diff}") }
            else { format!("Black +{}", -mat_diff) };
        let phase_lbl = if cnt >= 26 && np >= 10 { "Opening" } else if np <= 4 { "Endgame" } else { "Middlegame" };

        let look = [(0.115, 1.0, 0.14, 0.26), (0.078, 0.92, 0.12, 0.24), (0.062, 0.85, 0.10, 0.22)];
        let max_show = if best_only { 1 } else { 3 };
        let mut arrows = Vec::new();
        if active_turn && show_arrows {
            for (i, l) in lines.iter().take(max_show).enumerate() {
                let (fx, fy) = bbox.center(l.mv.from, flipped);
                let (tx, ty) = bbox.center(l.mv.to, flipped);
                let (dx, dy) = (tx - fx, ty - fy);
                let len = (dx * dx + dy * dy).sqrt();
                if len < 1.0 { continue; }
                let (w_m, op, tl, hd) = look[i];
                let c = bbox.cell as f64;
                arrows.push(Arrow {
                    x1: (fx + (dx / len) * c * tl) / sc,
                    y1: (fy + (dy / len) * c * tl) / sc,
                    x2: (tx - (dx / len) * c * hd) / sc,
                    y2: (ty - (dy / len) * c * hd) / sc,
                    width: (c * w_m) / sc,
                    opacity: op,
                });
            }
        }
        let rows: Vec<Row> = if active_turn {
            lines.iter().take(max_show).map(|l| Row {
                rank: l.rank,
                uci: l.mv.uci(),
                mv: chess::describe_move(&pos, l.mv),
                eval: chess::format_eval(l.cp, l.mate),
                pct: format!("{}%", l.win.round() as i32),
                pv: l.pv.iter().skip(1).take(3).map(|m| chess::sq_name(m.from) + "\u{2192}" + &chess::sq_name(m.to)).collect::<Vec<_>>().join(" "),
                best: l.rank == 1,
            }).collect()
        } else {
            Vec::new()
        };
        let eval_wp = if let Some(top) = evaluation.as_ref() {
            if let Some(m) = top.mate {
                let wm = if pos.turn == Color::White { m > 0 } else { m < 0 };
                if wm { 96.0 } else { 4.0 }
            } else {
                let wcp = if pos.turn == Color::White { top.cp.unwrap_or(0) } else { -top.cp.unwrap_or(0) };
                chess::win_from_cp(wcp).clamp(4.0, 96.0)
            }
        } else { 50.0 };

        // A position can change while Stockfish is running.
        if !TAB_VISIBLE.load(Ordering::Relaxed) { continue; }
        {
            let mut current = dom().lock().unwrap();
            let Some(d) = current.as_mut().filter(|d| !d.coach_blocked && d.game_id == game_id &&
                d.pos == observed && d.my_color == my_color && d.report == reported) else { continue; };
            let mut st = app().lock().unwrap();
            if st.state.human_elo != human_elo || st.state.stockfish_path != engine_path || st.state.adaptive != adaptive { continue; }
            if reported.play_ms.is_some() {
                d.play = if finished { serde_json::json!("ended") }
                    else if my_turn && enabled && st.state.enabled { serde_json::json!(engine::play_choices(&pos, &lines)) }
                    else { serde_json::Value::Null };
            }
            drop(current);
            st.state.effective_elo = level;
            st.state.site = site;
            st.state.my_turn = my_turn;
            st.state.panel_x = (bbox.x + bbox.cell * 8) as f64 / sc + 12.0;
            st.state.panel_y = bbox.y as f64 / sc;
            st.state.my_color = if my_color == Color::White { "White".into() } else { "Black".into() };
            st.state.phase = phase_lbl.into();
            st.state.material = mat_lbl;
            st.state.fen = pos.to_fen();
            if changed && badge.active && display::mode() == 0 {
                if let Some(g) = game.review.badge.as_mut().filter(|g| g.kind == "brilliant") {
                    g.at = std::time::Instant::now();
                    unsafe { SetTimer(ah, 3, 25, null_mut()); }
                }
            }
            if !st.state.review.notice.is_empty() && game.review.notice.is_empty() {
                st.state.note.clear();
            }
            st.state.review = game.review.clone();
            if change.reset || finished {
                st.state.opp_notify.clear();
                st.state.note.clear();
                st.state.badge.active = false;
            }
            st.state.eval_white_pct = eval_wp;
            st.state.head_eval = rows.first().map(|r| r.eval.clone()).unwrap_or_default();
            st.state.subtitle = if !my_turn { "OPPONENT MOVES" } else if adaptive { "SUGGESTIONS" } else { "BEST MOVES" }.into();
            st.state.status = if finished {
                game.review.summary()
            } else if active_turn && human_elo == 0 && rows.is_empty() && !pos.legal_moves().is_empty() {
                "Stockfish unavailable - check path".into()
            } else if !enabled {
                "Cheats paused \u{2014} enable in Home tab".into()
            } else if !my_turn && !show_opp {
                format!("Playing {} \u{00B7} Waiting for your move\u{2026}", st.state.my_color)
            } else {
                String::new()
            };
            st.state.rows = rows;
            st.state.arrows = arrows;
            if !game.review.notice.is_empty() {
                st.state.note = game.review.notice.into();
            } else if let Some(n) = note_up { st.state.note = n; }
            st.state.badge = badge;
            if let Some(o) = opp_up { st.state.opp_notify = o; }
            st.state.rev = st.state.rev.wrapping_add(1);
        }
        if !ah.is_null() { unsafe { PostMessageW(ah, WM_APP + 1, 0, 0); } }
    }
}

fn hit_test(hwnd: HWND, x: i32, y: i32) -> Hit {
    let mut r = RECT::default();
    unsafe { GetClientRect(hwnd, &mut r); }
    let fw = (r.right - r.left) as f32;
    let fh = (r.bottom - r.top) as f32;
    let (sc, s_snap) = {
        let st = app().lock().unwrap();
        let ui_sc = st.scale as f32 * (st.state.ui_pct.clamp(80, 130) as f32 / 100.0);
        (ui_sc, st.state.clone())
    };
    let b = ui::compute_hits(&s_snap, fw, sc, fh);
    let (fx, fy) = (x as f32, y as f32);
    if ui::in_rect(&b.kill, fx, fy) { return Hit::Kill; }
    if ui::in_rect(&b.close, fx, fy) { return Hit::Close; }
    if ui::in_rect(&b.tabs[0], fx, fy) { return Hit::TabHome; }
    if ui::in_rect(&b.tabs[1], fx, fy) { return Hit::TabChess; }
    if ui::in_rect(&b.tabs[2], fx, fy) { return Hit::TabCheats; }
    if ui::in_rect(&b.tabs[3], fx, fy) { return Hit::TabMods; }
    if ui::in_rect(&b.tabs[4], fx, fy) { return Hit::TabSettings; }
    if s_snap.active_tab == 0 {
        if ui::in_rect(&b.hero, fx, fy) { return Hit::HeroToggle; }
        if ui::in_rect(&b.discord_rpc, fx, fy) { return Hit::DiscordRpcToggle; }
        if ui::in_rect(&b.check_update, fx, fy) { return Hit::CheckUpdate; }
        if ui::in_rect(&b.update_channel, fx, fy) { return Hit::UpdateChannelToggle; }
        if ui::in_rect(&b.website, fx, fy) { return Hit::Website; }
    } else if s_snap.active_tab == 1 {
        if ui::in_rect(&b.move_class, fx, fy) { return Hit::MoveClassToggle; }
        if ui::in_rect(&b.reset_stats, fx, fy) { return Hit::ResetStats; }
    } else if s_snap.active_tab == 4 {
        for i in 0..6 {
            if ui::in_rect(&b.set_themes[i], fx, fy) { return Hit::SetTheme(i); }
        }
        if ui::in_rect(&b.set_custom, fx, fy) { return Hit::SetThemeCustom; }
        if ui::in_rect(&b.set_text_m, fx, fy) { return Hit::SetTextMinus; }
        if ui::in_rect(&b.set_text_p, fx, fy) { return Hit::SetTextPlus; }
        if ui::in_rect(&b.set_ui_m, fx, fy) { return Hit::SetUiMinus; }
        if ui::in_rect(&b.set_ui_p, fx, fy) { return Hit::SetUiPlus; }
        if ui::in_rect(&b.set_tabs_only, fx, fy) { return Hit::SetTabsOnly; }
        if ui::in_rect(&b.set_hotkey_ui, fx, fy) { return Hit::SetHotkeyUi; }
        if ui::in_rect(&b.set_hotkey_pause, fx, fy) { return Hit::SetHotkeyPause; }
        if ui::in_rect(&b.set_hotkey_hide, fx, fy) { return Hit::SetHotkeyHide; }
        for (i, rect) in b.set_display.iter().enumerate() {
            if ui::in_rect(rect, fx, fy) { return Hit::SetDisplay(i); }
        }
        if ui::in_rect(&b.set_sf_path, fx, fy) { return Hit::SetStockfishPath; }
        for (i, rc) in b.arrow_colors.iter().enumerate() {
            if ui::in_rect(rc, fx, fy) { return Hit::SetArrowColor(i); }
        }
        if ui::in_rect(&b.reset_colors, fx, fy) { return Hit::ResetArrowColors; }
        if ui::in_rect(&b.set_reset, fx, fy) { return Hit::SetReset; }
    } else if s_snap.active_tab == 3 {
        if s_snap.mod_cfg_idx.is_some() {
            if ui::in_rect(&b.cfg_back, fx, fy) { return Hit::CfgBack; }
            if ui::in_rect(&b.cfg_primary, fx, fy) { return Hit::CfgPrimary; }
            if ui::in_rect(&b.cfg_minus, fx, fy) { return Hit::CfgSliderMinus; }
            if ui::in_rect(&b.cfg_plus, fx, fy) { return Hit::CfgSliderPlus; }
            if ui::in_rect(&b.cfg_b1, fx, fy) { return Hit::CfgBool1; }
            if ui::in_rect(&b.cfg_b2, fx, fy) { return Hit::CfgBool2; }
            if ui::in_rect(&b.cfg_reset, fx, fy) { return Hit::CfgReset; }
            if ui::in_rect(&b.cfg_done, fx, fy) { return Hit::CfgDone; }
        } else {
            if ui::in_rect(&b.mod_filters[0], fx, fy) { return Hit::ModFilterAll; }
            if ui::in_rect(&b.mod_filters[1], fx, fy) { return Hit::ModFilterChess; }
            if ui::in_rect(&b.mod_filters[2], fx, fy) { return Hit::ModFilterLichess; }
            if ui::in_rect(&b.mod_filters[3], fx, fy) { return Hit::ModFilterDuolingo; }
            if ui::in_rect(&b.mod_add, fx, fy) { return Hit::ModAdd; }
            for (idx, tr, cr, dr) in &b.mod_rows {
                if ui::in_rect(tr, fx, fy) { return Hit::ModToggle(*idx); }
                if ui::in_rect(cr, fx, fy) { return Hit::ModConfig(*idx); }
                if ui::in_rect(dr, fx, fy) { return Hit::ModDelete(*idx); }
            }
        }
    } else if s_snap.picker_open {
        if ui::in_rect(&b.pk_gambit, fx, fy) { return Hit::PkGambit; }
        if ui::in_rect(&b.pk_defense, fx, fy) { return Hit::PkDefense; }
        if ui::in_rect(&b.pk_strategy, fx, fy) { return Hit::PkStrategy; }
        if ui::in_rect(&b.pk_auto, fx, fy) { return Hit::PkAuto; }
        for i in 0..20 { if ui::in_rect(&b.pk_items[i], fx, fy) { return Hit::PkItem(i); } }
    } else {
        if ui::in_rect(&b.opp, fx, fy) { return Hit::OppToggle; }
        if ui::in_rect(&b.arrows, fx, fy) { return Hit::ArrowsToggle; }
        if ui::in_rect(&b.shot, fx, fy) { return Hit::HideShot; }
        if ui::in_rect(&b.rec, fx, fy) { return Hit::HideRec; }
        let ap = display::autoplay();
        use display::Control::*;
        for (rect, action) in b.play.iter().zip([Enabled(!ap.enabled), Rank(1), Rank(2), Rank(3), Adaptive(!ap.adaptive)]) {
            if ui::in_rect(rect, fx, fy) { return Hit::Play(action); }
        }
        let track = b.play[5];
        if ui::in_rect(&track, fx, fy) {
            return Hit::Play(Delay(1 + ((fx-track.x)*29./track.width).round() as u8));
        }
        if ui::in_rect(&b.best, fx, fy) { return Hit::BestOnly; }
        if ui::in_rect(&b.pv, fx, fy) { return Hit::Pv; }
        if ui::in_rect(&b.eval, fx, fy) { return Hit::EvalBar; }
        if ui::in_rect(&b.depth, fx, fy) { return Hit::Depth; }
        if ui::in_rect(&b.adaptive, fx, fy) { return Hit::Adaptive; }
        for (rect, level) in b.levels.iter().zip(engine::LEVELS) {
            if ui::in_rect(rect, fx, fy) { return Hit::Level(level); }
        }
        if ui::in_rect(&b.picker, fx, fy) { return Hit::PickerBtn; }
        if ui::in_rect(&b.fen, fx, fy) { return Hit::CopyFen; }
    }
    Hit::None
}

unsafe extern "system" fn panel_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE,
        WM_NCHITTEST => {
            let mut p = POINT { x: (lp & 0xFFFF) as i16 as i32, y: ((lp >> 16) & 0xFFFF) as i16 as i32 };
            ScreenToClient(hwnd, &mut p);
            let sc = app().lock().unwrap().scale as f32;
            if (p.y as f32) <= ui::HEAD_H * sc {
                let h = hit_test(hwnd, p.x, p.y);
                if h == Hit::Close || h == Hit::Kill { return HTCLIENT; }
                return HTCAPTION;
            }
            HTCLIENT
        }
        WM_MOUSEMOVE => {
            let x = (lp & 0xFFFF) as i16 as i32;
            let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
            let over = hit_test(hwnd, x, y);
            if wp & 1 != 0 {
                if let Hit::Play(action @ display::Control::Delay(_)) = over { display::control(action); }
            }
            let ch = {
                let mut st = app().lock().unwrap();
                if st.hover != over { st.hover = over; true } else { false }
            };
            if over != Hit::None {
                let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                TrackMouseEvent(&mut tme);
            }
            if ch { render_all(true); }
            0
        }
        WM_MOUSELEAVE => {
            let ch = {
                let mut st = app().lock().unwrap();
                if st.hover != Hit::None { st.hover = Hit::None; true } else { false }
            };
            if ch { render_all(true); }
            0
        }
        WM_LBUTTONUP => {
            let x = (lp & 0xFFFF) as i16 as i32;
            let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
            let t = hit_test(hwnd, x, y);
            if t == Hit::None { return 0; }
            if t == Hit::Kill {
                if matches!(app().lock().unwrap().state.update, UpdateState::Installing) { return 0; }
                let (ah, ph, fh) = {
                    let st = app().lock().unwrap();
                    (st.arrows_hwnd, st.panel_hwnd, st.fab_hwnd)
                };
                for h in [ah, ph, fh] {
                    if !h.is_null() { ShowWindow(h, SW_HIDE); }
                }
                std::process::exit(0);
            }
            if t == Hit::CheckUpdate {
                start_update(true);
                return 0;
            }
            if t == Hit::Website {
                open_url("https://github.com/fadhlanel/UnThinkingChess");
                return 0;
            }
            if let Hit::SetDisplay(mode) = t {
                match display::select(mode, tunnel_state) {
                    Ok(Some(url)) => {
                        app().lock().unwrap().state.visible = false;
                        copy_clipboard(&url);
                        open_url(&url);
                    }
                    Ok(None) => {}
                    Err(error) => {
                        MessageBoxW(hwnd, wide(&format!("Web unavailable. {error}")).as_ptr(), wide("UnThinkingChess").as_ptr(), 0);
                    }
                }
                wake_engine();
                render_all(true);
                return 0;
            }
            if let Hit::SetArrowColor(i) = t {
                let rgb = app().lock().unwrap().state.arrow_palette(true)[i];
                if let Some(color) = pick_color(hwnd, rgb) {
                    let mut st = app().lock().unwrap();
                    st.state.arrow_colors[i] = Some(color);
                    settings::save(&st.state);
                    st.state.rev = st.state.rev.wrapping_add(1);
                }
                render_all(true);
                return 0;
            }
            if t == Hit::SetThemeCustom {
                if let Some(path) = pick_file(hwnd, "Load Custom Theme", &[("Theme Files (*.json;*.txt)", "*.json;*.txt"), ("All Files", "*.*")]) {
                    let mut st = app().lock().unwrap();
                    st.state.custom_theme_path = path;
                    settings::save(&st.state);
                    st.state.rev = st.state.rev.wrapping_add(1);
                }
                render_all(true);
                return 0;
            }
            if t == Hit::SetStockfishPath {
                if let Some(path) = pick_file(hwnd, "Select Stockfish", &[("Executables (*.exe)", "*.exe"), ("All Files", "*.*")]) {
                    let mut st = app().lock().unwrap();
                    st.state.stockfish_path = path;
                    settings::save(&st.state);
                    st.state.rev = st.state.rev.wrapping_add(1);
                }
                render_all(true);
                return 0;
            }
            if t == Hit::ModAdd {
                if let Some(path) = pick_file(hwnd, "Select JS Mod", &[("JavaScript (*.js)", "*.js"), ("All Files", "*.*")]) {
                    let mut st = app().lock().unwrap();
                    mods::add_js_mod(&mut st.state.mods, &path);
                    st.state.rev = st.state.rev.wrapping_add(1);
                }
                render_all(true);
                return 0;
            }
            if t == Hit::CfgPrimary {
                let (cfg_idx, kind) = {
                    let st = app().lock().unwrap();
                    let ci = st.state.mod_cfg_idx;
                    let k = ci.and_then(|i| st.state.mods.get(i)).map(|m| m.cfg_kind.clone()).unwrap_or_default();
                    (ci, k)
                };
                if let Some(idx) = cfg_idx {
                    if kind == "riv" {
                        if let Some(path) = pick_file(hwnd, "Select Rive Coach (.riv)", &[("Rive Animation (*.riv)", "*.riv"), ("All Files", "*.*")]) {
                            let fname = std::path::Path::new(&path).file_name().and_then(|s| s.to_str()).unwrap_or("custom.riv").to_string();
                            let mut st = app().lock().unwrap();
                            if let Some(m) = st.state.mods.get_mut(idx) {
                                m.cfg_value = fname;
                                m.js_path = path;
                            }
                            mods::save_mods(&st.state.mods);
                            st.state.rev = st.state.rev.wrapping_add(1);
                        }
                    } else if kind == "file" {
                        if let Some(path) = pick_file(hwnd, "Select JS Mod", &[("JavaScript (*.js)", "*.js"), ("All Files", "*.*")]) {
                            let fname = std::path::Path::new(&path).file_name().and_then(|s| s.to_str()).unwrap_or("custom.js").to_string();
                            let mut st = app().lock().unwrap();
                            if let Some(m) = st.state.mods.get_mut(idx) {
                                m.cfg_value = fname;
                                m.js_path = path;
                            }
                            mods::save_mods(&st.state.mods);
                            st.state.rev = st.state.rev.wrapping_add(1);
                        }
                    } else {
                        let mut st = app().lock().unwrap();
                        if let Some(m) = st.state.mods.get_mut(idx) {
                            mods::cycle_preset(m);
                        }
                        mods::save_mods(&st.state.mods);
                        st.state.rev = st.state.rev.wrapping_add(1);
                    }
                }
                render_all(true);
                return 0;
            }
            {
                let mut st = app().lock().unwrap();
                match t {
                    Hit::Close => { st.state.visible = false; st.state.bind_pending = usize::MAX; }
                    Hit::TabHome => { st.state.active_tab = 0; st.state.mod_cfg_idx = None; st.state.bind_pending = usize::MAX; }
                    Hit::TabChess => { st.state.active_tab = 1; st.state.mod_cfg_idx = None; st.state.bind_pending = usize::MAX; }
                    Hit::TabCheats => { st.state.active_tab = 2; st.state.mod_cfg_idx = None; st.state.bind_pending = usize::MAX; }
                    Hit::TabMods => { st.state.active_tab = 3; st.state.bind_pending = usize::MAX; }
                    Hit::TabSettings => { st.state.active_tab = 4; st.state.mod_cfg_idx = None; }
                    Hit::SetTheme(i) => {
                        st.state.custom_theme_path.clear();
                        st.state.theme_idx = i % theme::THEMES.len();
                        settings::save(&st.state);
                    }
                    Hit::SetTextMinus => { st.state.text_pct = (st.state.text_pct - 5).clamp(85, 125); settings::save(&st.state); }
                    Hit::SetTextPlus => { st.state.text_pct = (st.state.text_pct + 5).clamp(85, 125); settings::save(&st.state); }
                    Hit::SetUiMinus => { st.state.ui_pct = (st.state.ui_pct - 5).clamp(80, 130); settings::save(&st.state); }
                    Hit::SetUiPlus => { st.state.ui_pct = (st.state.ui_pct + 5).clamp(80, 130); settings::save(&st.state); }
                    Hit::SetTabsOnly => { st.state.supported_tabs_only = !st.state.supported_tabs_only; settings::save(&st.state); }
                    Hit::SetHotkeyUi => { st.state.bind_pending = if st.state.bind_pending == 0 { usize::MAX } else { 0 }; }
                    Hit::SetHotkeyPause => { st.state.bind_pending = if st.state.bind_pending == 1 { usize::MAX } else { 1 }; }
                    Hit::SetHotkeyHide => { st.state.bind_pending = if st.state.bind_pending == 2 { usize::MAX } else { 2 }; }
                    Hit::SetDisplay(_) => unreachable!(),
                    Hit::SetArrowColor(_) => unreachable!(),
                    Hit::ResetArrowColors => {
                        st.state.arrow_colors = [None; 3];
                        settings::save(&st.state);
                    }
                    Hit::SetReset => {
                        st.state.arrow_colors = [None; 3];
                        st.state.theme_idx = 0;
                        st.state.custom_theme_path.clear();
                        st.state.text_pct = 100;
                        st.state.ui_pct = 100;
                        st.state.supported_tabs_only = true;
                        st.state.hotkey_ui = 0x77;
                        st.state.hotkey_pause = 0x78;
                        st.state.hotkey_hide = 0x79;
                        st.state.engine_mode = "builtin".into();
                        st.state.stockfish_path.clear();
                        st.state.human_elo = 1600;
                        st.state.adaptive = true;
                        st.state.effective_elo = 1600;
                        display::reset();
                        st.state.bind_pending = usize::MAX;
                        settings::save(&st.state);
                    }
                    Hit::HeroToggle => st.state.enabled = !st.state.enabled,
                    Hit::DiscordRpcToggle => {
                        st.state.discord_rpc = !st.state.discord_rpc;
                        settings::save(&st.state);
                        let st_txt = if st.state.site.is_empty() {
                            "Idle".into()
                        } else {
                            format!("Playing {} \u{00B7} {}", st.state.my_color, st.state.site)
                        };
                        discord::update(st.state.discord_rpc, &format!("UnThinkingChess v{}", updater::CURRENT_VERSION), &st_txt);
                    }
                    Hit::UpdateChannelToggle => {
                        if st.state.update.busy() { return 0; }
                        st.state.update = UpdateState::Idle;
                        st.state.update_channel = match st.state.update_channel {
                            updater::UpdateChannel::Nightly => updater::UpdateChannel::Releases,
                            updater::UpdateChannel::Releases => updater::UpdateChannel::Nightly,
                        };
                        st.state.update_status = format!("v{} \u{00B7} {}", updater::CURRENT_VERSION, st.state.update_channel.label());
                    }
                    Hit::MoveClassToggle => {
                        st.state.move_class = !st.state.move_class;
                        settings::save(&st.state);
                    }
                    Hit::ResetStats => {
                        st.state.review.clear_counts();
                        st.reset_stats = true;
                    }
                    Hit::OppToggle => st.state.show_opp = !st.state.show_opp,
                    Hit::ArrowsToggle => st.state.show_arrows = !st.state.show_arrows,
                    Hit::HideShot => st.state.hide_shot = !st.state.hide_shot,
                    Hit::HideRec => st.state.hide_rec = !st.state.hide_rec,
                    Hit::Play(action) => {
                        if !display::control(action) { st.state.note = "Open a game with Reader 2.4.0 and resume analysis".into(); }
                    }
                    Hit::BestOnly => st.state.best_only = !st.state.best_only,
                    Hit::Pv => st.state.show_pv = !st.state.show_pv,
                    Hit::EvalBar => st.state.show_eval = !st.state.show_eval,
                    Hit::Depth => st.state.depth = match st.state.depth { 6 => 7, 7 => 8, 8 => 9, _ => 6 },
                    Hit::Adaptive | Hit::Level(_) => {
                        let level = match t {
                            Hit::Level(level) => { st.state.adaptive = false; level }
                            _ => {
                                st.state.adaptive = !st.state.adaptive;
                                if st.state.human_elo == 0 { 1600 } else { st.state.human_elo }
                            }
                        };
                        st.state.human_elo = level;
                        st.state.effective_elo = level;
                        st.state.engine_mode = if st.state.human_elo == 0 { "stockfish" } else { "builtin" }.into();
                        st.state.rows.clear();
                        st.state.arrows.clear();
                        settings::save(&st.state);
                    }
                    Hit::PickerBtn => st.state.picker_open = !st.state.picker_open,
                    Hit::PkAuto => { st.state.book_cat = Category::Auto; st.state.book_idx = 0; st.state.picker_open = false; }
                    Hit::PkGambit => { st.state.book_cat = Category::Gambit; st.state.book_idx = 0; }
                    Hit::PkDefense => { st.state.book_cat = Category::Defense; st.state.book_idx = 0; }
                    Hit::PkStrategy => { st.state.book_cat = Category::Strategy; st.state.book_idx = 0; }
                    Hit::PkItem(i) => {
                        if st.state.book_cat == Category::Auto { st.state.book_cat = Category::Gambit; }
                        st.state.book_idx = i;
                        st.state.picker_open = false;
                    }
                    Hit::ModFilterAll => st.state.mod_filter = mods::ModFilter::All,
                    Hit::ModFilterChess => st.state.mod_filter = mods::ModFilter::Chess,
                    Hit::ModFilterLichess => st.state.mod_filter = mods::ModFilter::Lichess,
                    Hit::ModFilterDuolingo => st.state.mod_filter = mods::ModFilter::Duolingo,
                    Hit::ModConfig(idx) => { st.state.mod_cfg_idx = Some(idx); }
                    Hit::CfgBack | Hit::CfgDone => {
                        mods::save_mods(&st.state.mods);
                        st.state.mod_cfg_idx = None;
                    }
                    Hit::CfgSliderMinus => {
                        if let Some(i) = st.state.mod_cfg_idx {
                            if let Some(m) = st.state.mods.get_mut(i) {
                                m.slider_val = (m.slider_val - m.slider_step).clamp(m.slider_min, m.slider_max);
                            }
                            mods::save_mods(&st.state.mods);
                        }
                    }
                    Hit::CfgSliderPlus => {
                        if let Some(i) = st.state.mod_cfg_idx {
                            if let Some(m) = st.state.mods.get_mut(i) {
                                m.slider_val = (m.slider_val + m.slider_step).clamp(m.slider_min, m.slider_max);
                            }
                            mods::save_mods(&st.state.mods);
                        }
                    }
                    Hit::CfgBool1 => {
                        if let Some(i) = st.state.mod_cfg_idx {
                            if let Some(m) = st.state.mods.get_mut(i) { m.bool1 = !m.bool1; }
                            mods::save_mods(&st.state.mods);
                        }
                    }
                    Hit::CfgBool2 => {
                        if let Some(i) = st.state.mod_cfg_idx {
                            if let Some(m) = st.state.mods.get_mut(i) { m.bool2 = !m.bool2; }
                            mods::save_mods(&st.state.mods);
                        }
                    }
                    Hit::CfgReset => {
                        if let Some(i) = st.state.mod_cfg_idx {
                            if let Some(m) = st.state.mods.get_mut(i) { mods::reset_defaults(m); }
                            mods::save_mods(&st.state.mods);
                        }
                    }
                    Hit::ModToggle(i) => {
                        if let Some(m) = st.state.mods.get_mut(i) { m.enabled = !m.enabled; }
                        mods::save_mods(&st.state.mods);
                    }
                    Hit::ModDelete(i) => {
                        if i < st.state.mods.len() { st.state.mods.remove(i); }
                        mods::save_mods(&st.state.mods);
                    }
                    Hit::CopyFen => {
                        let f = st.state.fen.clone();
                        if !f.is_empty() { copy_clipboard(&f); st.state.note = "FEN copied".into(); }
                    }
                    Hit::None | Hit::Kill | Hit::CheckUpdate | Hit::Website | Hit::ModAdd | Hit::CfgPrimary | Hit::SetThemeCustom | Hit::SetStockfishPath => {}
                }
                st.hover = Hit::None;
                st.state.rev = st.state.rev.wrapping_add(1);
            }
            wake_engine();
            render_all(true);
            0
        }
        WM_EXITSIZEMOVE => { app().lock().unwrap().panel_moved = true; 0 }
        WM_ERASEBKGND => 1,
        WM_DESTROY => { PostQuitMessage(0); 0 }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn fab_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE,
        WM_LBUTTONDOWN => {
            let mut pt = POINT::default();
            let mut r = RECT::default();
            GetCursorPos(&mut pt);
            GetWindowRect(hwnd, &mut r);
            {
                let mut st = app().lock().unwrap();
                st.fab_dragging = true;
                st.fab_drag_moved = false;
                st.fab_drag_start = pt;
                st.fab_drag_origin = POINT { x: r.left, y: r.top };
            }
            SetCapture(hwnd);
            0
        }
        WM_MOUSEMOVE => {
            let (drag, hov) = {
                let mut st = app().lock().unwrap();
                if !st.fab_dragging {
                    let ch = !st.fab_hover;
                    if ch { st.fab_hover = true; }
                    (false, ch)
                } else { (true, false) }
            };
            if !drag {
                if hov {
                    let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    TrackMouseEvent(&mut tme);
                    render_all(true);
                }
                return 0;
            }
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            let mv_to = {
                let mut st = app().lock().unwrap();
                let (dx, dy) = (pt.x - st.fab_drag_start.x, pt.y - st.fab_drag_start.y);
                if !st.fab_drag_moved && (dx.abs() > 4 || dy.abs() > 4) { st.fab_drag_moved = true; }
                if st.fab_drag_moved {
                    let (vx, vy, vw, vh) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
                    let mut r = RECT::default();
                    GetWindowRect(hwnd, &mut r);
                    let (w, h) = (r.right - r.left, r.bottom - r.top);
                    st.fab_moved = true;
                    Some(((st.fab_drag_origin.x + dx).clamp(vx, (vx + vw - w).max(vx)), (st.fab_drag_origin.y + dy).clamp(vy, (vy + vh - h).max(vy))))
                } else { None }
            };
            if let Some((nx, ny)) = mv_to { SetWindowPos(hwnd, HWND_TOPMOST, nx, ny, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE); }
            0
        }
        WM_MOUSELEAVE => {
            let ch = { let mut st = app().lock().unwrap(); if st.fab_hover { st.fab_hover = false; true } else { false } };
            if ch { render_all(true); }
            0
        }
        WM_LBUTTONUP => {
            let click = {
                let mut st = app().lock().unwrap();
                if st.fab_dragging {
                    st.fab_dragging = false;
                    let c = !st.fab_drag_moved;
                    if c { st.state.visible = !st.state.visible; st.state.rev = st.state.rev.wrapping_add(1); }
                    Some(c)
                } else { None }
            };
            if click.is_some() {
                ReleaseCapture();
                if click == Some(true) { render_all(true); }
            }
            0
        }
        WM_ERASEBKGND => 1,
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn capture_bound_key() -> Option<u8> {
    for vk in 0x08u8..=0xFEu8 {
        if matches!(vk, 0x10..=0x12 | 0x1B | 0x5B..=0x5D | 0xA0..=0xA5) {
            continue;
        }
        if GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 {
            return Some(vk);
        }
    }
    None
}

unsafe extern "system" fn arrows_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE,
        WM_NCHITTEST => HTTRANSPARENT,
        WM_DISPLAYCHANGE => { render_all(true); 0 }
        WM_TIMER => {
            if wp == 2 { start_update(false); }
            if wp == 3 {
                let animate = {
                    let st = app().lock().unwrap();
                    display::mode() == 0 && st.state.badge.active && st.state.review.badge.as_ref()
                        .is_some_and(|g| g.kind == "brilliant" && g.at.elapsed().as_millis() < 1400)
                };
                if !animate { KillTimer(hwnd, 3); }
                render_all(true);
            }
            if wp == 1 {
                let now = GetTickCount64();

                // Stealth hotkeys (no focus steal): configurable toggle UI, pause/resume, panic hide
                let (hk_ui, hk_pause, hk_hide, bind_pending) = {
                    let st = app().lock().unwrap();
                    (st.state.hotkey_ui, st.state.hotkey_pause, st.state.hotkey_hide, st.state.bind_pending)
                };
                let mut need_render = false;
                if bind_pending <= 2 {
                    if GetAsyncKeyState(0x1B) as u16 & 0x8000 != 0 {
                        let mut st = app().lock().unwrap();
                        st.state.bind_pending = usize::MAX;
                        st.state.rev = st.state.rev.wrapping_add(1);
                        need_render = true;
                    } else if let Some(vk) = capture_bound_key() {
                        let mut st = app().lock().unwrap();
                        match bind_pending {
                            0 => { st.state.hotkey_ui = vk; F8_PRESSED.store(true, Ordering::Relaxed); }
                            1 => { st.state.hotkey_pause = vk; F9_PRESSED.store(true, Ordering::Relaxed); }
                            _ => { st.state.hotkey_hide = vk; F10_PRESSED.store(true, Ordering::Relaxed); }
                        }
                        st.state.bind_pending = usize::MAX;
                        settings::save(&st.state);
                        st.state.rev = st.state.rev.wrapping_add(1);
                        need_render = true;
                    }
                } else {
                    let f8 = GetAsyncKeyState(hk_ui as i32) as u16 & 0x8000 != 0;
                    let f9 = GetAsyncKeyState(hk_pause as i32) as u16 & 0x8000 != 0;
                    let f10 = GetAsyncKeyState(hk_hide as i32) as u16 & 0x8000 != 0;
                    if f8 && !F8_PRESSED.swap(true, Ordering::Relaxed) {
                        if PANIC_HIDDEN.swap(false, Ordering::Relaxed) {
                            let mut st = app().lock().unwrap();
                            st.state.visible = true;
                            st.state.rev = st.state.rev.wrapping_add(1);
                        } else {
                            let mut st = app().lock().unwrap();
                            st.state.visible = !st.state.visible;
                            st.state.rev = st.state.rev.wrapping_add(1);
                        }
                        need_render = true;
                    } else if !f8 {
                        F8_PRESSED.store(false, Ordering::Relaxed);
                    }
                    if f9 && !F9_PRESSED.swap(true, Ordering::Relaxed) {
                        let mut st = app().lock().unwrap();
                        st.state.enabled = !st.state.enabled;
                        st.state.rev = st.state.rev.wrapping_add(1);
                        need_render = true;
                        drop(st);
                        wake_engine();
                    } else if !f9 {
                        F9_PRESSED.store(false, Ordering::Relaxed);
                    }
                    if f10 && !F10_PRESSED.swap(true, Ordering::Relaxed) {
                        let ph = !PANIC_HIDDEN.load(Ordering::Relaxed);
                        PANIC_HIDDEN.store(ph, Ordering::Relaxed);
                        let mut st = app().lock().unwrap();
                        st.state.rev = st.state.rev.wrapping_add(1);
                        need_render = true;
                    } else if !f10 {
                        F10_PRESSED.store(false, Ordering::Relaxed);
                    }
                }

                // Re-enforce capture exclusion every 3s against DWM/fullscreen resets
                let last_aff = LAST_AFF_CHECK_MS.load(Ordering::Relaxed);
                if now.saturating_sub(last_aff) > 3000 {
                    LAST_AFF_CHECK_MS.store(now, Ordering::Relaxed);
                    let mut st = app().lock().unwrap();
                    st.applied_excl = None;
                    apply_affinity(&mut st);
                }

                let last_dom = LAST_DOM_MS.load(Ordering::Relaxed);
                let last_ping = LAST_PING_MS.load(Ordering::Relaxed);
                let fresh_tab = TAB_VISIBLE.load(Ordering::Relaxed) && last_dom != 0 && now.saturating_sub(last_dom) <= TAB_STALE_MS;
                let fresh_ping = last_ping != 0 && now.saturating_sub(last_ping) <= 3200;
                let (own, prev_fg, prev_tab) = {
                    let st = app().lock().unwrap();
                    ([st.arrows_hwnd, st.panel_hwnd, st.fab_hwnd], st.browser_fg, st.tab_active)
                };
                let fg = CAPTURE_VISIBLE.load(Ordering::Relaxed) || is_browser_foreground(&own);
                let fg_eff = fg && (CAPTURE_VISIBLE.load(Ordering::Relaxed) || fresh_ping);
                let prev_eff = prev_fg && (CAPTURE_VISIBLE.load(Ordering::Relaxed) || last_ping != 0 && now.saturating_sub(last_ping) <= 3200);
                if fg != prev_fg || fg_eff != prev_eff || fresh_tab != prev_tab || need_render {
                    let mut st = app().lock().unwrap();
                    st.browser_fg = fg;
                    st.tab_active = fresh_tab;
                    if !fresh_tab {
                        st.state.arrows.clear();
                        st.state.badge.active = false;
                    }
                    drop(st);
                    render_all(true);
                }
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_DESTROY => { PostQuitMessage(0); 0 }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn native_host_loop() {
    let mut stdin = std::io::stdin().lock();
    let mut lbuf = [0u8; 4];
    loop {
        if stdin.read_exact(&mut lbuf).is_err() { break; }
        let len = u32::from_le_bytes(lbuf) as usize;
        if len == 0 || len > 1024 * 1024 { break; }
        let mut msg = vec![0u8; len];
        if stdin.read_exact(&mut msg).is_err() { break; }
        if let Ok(mut sock) = TcpStream::connect(("127.0.0.1", PORT)) {
            let _ = sock.set_write_timeout(Some(Duration::from_millis(800)));
            let req = format!(
                "POST /unchess-local/dom HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                msg.len()
            );
            let _ = sock.write_all(req.as_bytes());
            let _ = sock.write_all(&msg);
        }
    }
}

pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    let capture_visible = args.iter().any(|a| a == "--capture-visible");
    if args.get(1).map(String::as_str) == Some("--restart-update") {
        if let Err(error) = updater::restart_after_exit(capture_visible) {
            unsafe { MessageBoxW(null_mut(), wide(&error).as_ptr(), wide("UnThinkingChess Update").as_ptr(), 0x30); }
        }
        return;
    }
    if let Some(pos) = args.iter().position(|a| a == "--gen-blocks") {
        if let (Some(exe), Some(out)) = (args.get(pos + 1), args.get(pos + 2)) {
            if let Ok(txt) = updater::generate_blocks_manifest(std::path::Path::new(exe), updater::CURRENT_VERSION) {
                let _ = std::fs::write(out, txt);
            }
        }
        return;
    }
    if args.iter().any(|a| a == "--native-host" || a.starts_with("chrome-extension://")) {
        native_host_loop();
        return;
    }
    let updated = args.get(1).map(String::as_str) == Some("--after-update");
    if updated {
        if let Some(pid) = args.get(2).and_then(|p| p.parse::<u32>().ok()).filter(|p| *p != 0) {
            // Compatibility with releases that launched the new image directly.
            unsafe {
                let handle = OpenProcess(0x00100000, 0, pid);
                if !handle.is_null() {
                    let wait = WaitForSingleObject(handle, 30000);
                    CloseHandle(handle);
                    if wait != 0 { return; }
                }
            }
        }
    }
    register_native_host(EXT_ID);
    unsafe {
        let mtx = CreateMutexW(null_mut(), 1, wide("Local\\WinSync_UnChessV2").as_ptr());
        if !mtx.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        CAPTURE_VISIBLE.store(capture_visible, Ordering::Relaxed);
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let mut gp_tok: usize = 0;
        let gp_in = GdiplusStartupInput { GdiplusVersion: 1, DebugEventCallback: null_mut(), SuppressBackgroundThread: 0, SuppressExternalCodecs: 0 };
        if GdiplusStartup(&mut gp_tok, &gp_in, null_mut()) != 0 { return; }

        let scr = GetDC(null_mut());
        let dpi = GetDeviceCaps(scr, LOGPIXELSX);
        ReleaseDC(null_mut(), scr);
        let scale = if dpi > 0 { dpi as f64 / 96.0 } else { 1.0 };

        let tag = stealth_tag();
        let inst = GetModuleHandleW(null_mut());
        let c_arr = wide(&format!("HwndLayerA_{tag:x}"));
        let c_pan = wide(&format!("HwndLayerP_{tag:x}"));
        let c_fab = wide(&format!("HwndLayerF_{tag:x}"));
        let ttl = wide("");
        let wc_a = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, style: 0, lpfnWndProc: Some(arrows_proc),
            cbClsExtra: 0, cbWndExtra: 0, hInstance: inst, hIcon: null_mut(), hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(), lpszMenuName: null_mut(), lpszClassName: c_arr.as_ptr(), hIconSm: null_mut(),
        };
        let wc_p = WNDCLASSEXW { lpfnWndProc: Some(panel_proc), lpszClassName: c_pan.as_ptr(), ..wc_a };
        let wc_f = WNDCLASSEXW { lpfnWndProc: Some(fab_proc), hCursor: LoadCursorW(null_mut(), IDC_HAND), lpszClassName: c_fab.as_ptr(), ..wc_a };
        if RegisterClassExW(&wc_a) == 0 || RegisterClassExW(&wc_p) == 0 || RegisterClassExW(&wc_f) == 0 { return; }

        let (vx, vy, vw, vh) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
        let arrows = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, c_arr.as_ptr(), ttl.as_ptr(), WS_POPUP, vx, vy, vw, vh, null_mut(), null_mut(), inst, null_mut());
        let panel = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, c_pan.as_ptr(), ttl.as_ptr(), WS_POPUP, 80, 80, 310, 260, null_mut(), null_mut(), inst, null_mut());
        let fab = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, c_fab.as_ptr(), ttl.as_ptr(), WS_POPUP, 20, 120, 40, 40, null_mut(), null_mut(), inst, null_mut());
        if arrows.is_null() || panel.is_null() || fab.is_null() { return; }

        disable_shadow(arrows);
        disable_shadow(panel);
        disable_shadow(fab);

        {
            let mut st = app().lock().unwrap();
            st.arrows_hwnd = arrows;
            st.panel_hwnd = panel;
            st.fab_hwnd = fab;
            st.scale = scale;
            st.state.mods = mods::load_mods();
            settings::load(&mut st.state);
            apply_affinity(&mut st);
        }

        ShowWindow(arrows, SW_HIDE);
        ShowWindow(panel, SW_HIDE);
        ShowWindow(fab, SW_HIDE);
        SetTimer(arrows, 1, 100, null_mut());
        SetTimer(arrows, 2, 6 * 60 * 60 * 1000, null_mut());

        std::thread::Builder::new().name("http".into()).spawn(serve_http).ok();
        std::thread::Builder::new().name("engine".into()).stack_size(8 * 1024 * 1024).spawn(engine_loop).ok();
        discord::start();
        if updated {
            let refreshed = std::env::current_exe().and_then(|exe|
                updater::refresh_extensions(exe.parent().unwrap(), args.get(3..9).unwrap_or_default())
            );
            if !matches!(refreshed, Ok(false)) {
                let message = if refreshed.is_ok() {
                    "Update installed. Reload UnChess Reader in your browser, then refresh the chess tab."
                } else {
                    "App updated. Extension sync failed. Check for modified files or write restrictions in ext and ext-ff."
                };
                std::thread::spawn(move || {
                    MessageBoxW(null_mut(), wide(message).as_ptr(), wide("UnThinkingChess Update").as_ptr(), 0x40);
                });
            }
        }
        start_update(false);

        let mut msg = std::mem::zeroed::<MSG>();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.hwnd == arrows && matches!(msg.message, UPDATE_NOTICE | UPDATE_ERROR) {
                render_all(false);
                show_update_notice(msg.message == UPDATE_ERROR);
                continue;
            }
            if msg.hwnd == arrows && msg.message == WM_APP + 1 {
                render_all(false);
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        SURFS.with(|c| { let mut s = c.borrow_mut(); s.0.release(); s.1.release(); s.2.release(); });
        ui::release_logo();
        ui::release_fonts();
        GdiplusShutdown(gp_tok);
        if !mtx.is_null() { CloseHandle(mtx); }
    }
}
}
