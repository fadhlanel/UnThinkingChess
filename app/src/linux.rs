use crate::{chess, display, engine};
use sdl2::{event::Event, keyboard::Keycode, pixels::Color, rect::Rect};
use serde_json::{json, Value};
use std::io::Read;
use std::sync::{atomic::{AtomicI32, Ordering}, Mutex};
use std::time::{Duration, Instant};
use tiny_http::{Method, Response, Server};

static LEVEL: AtomicI32 = AtomicI32::new(1600);
static BOARD: Mutex<Option<(String, bool, Instant)>> = Mutex::new(None);
static RESULT: Mutex<Value> = Mutex::new(Value::Null);

fn snapshot() -> Value {
    let level = LEVEL.load(Ordering::Relaxed);
    let mut result = RESULT.lock().unwrap().clone();
    if result["level"] != level {
        result = json!({"status":"Waiting for board"});
    }
    result["engine"] = json!(engine::label(level));
    result
}

fn state() -> String { snapshot().to_string() }

fn receive(server: Server) {
    for mut req in server.incoming_requests() {
        let body = match (req.method().clone(), req.url().to_owned().as_str()) {
            (Method::Post, "/unchess-local/dom") => {
                let msg: Value = serde_json::from_reader(req.as_reader().take(65536)).unwrap_or_default();
                let mut board = BOARD.lock().unwrap();
                match msg["kind"].as_str() {
                    Some("tab_hidden") => *board = None,
                    Some("dom_sync") => {
                        *board = msg["fen"].as_str()
                            .filter(|_| msg["coachBlocked"] != true)
                            .map(|fen| (fen.to_owned(), msg["myColor"] == "b", Instant::now()));
                    }
                    _ => {}
                }
                "{}".into()
            }
            (Method::Get, "/unchess-local/status") => state(),
            (Method::Get, "/unchess-local/mods") => r#"{"mods":[]}"#.into(),
            _ => { let _ = req.respond(Response::empty(404)); continue; }
        };
        let _ = req.respond(Response::from_string(body)
            .with_header(tiny_http::Header::from_bytes("Content-Type", "application/json").unwrap()));
    }
}

fn analyze() {
    let mut previous = None;
    loop {
        std::thread::sleep(Duration::from_millis(80));
        let level = LEVEL.load(Ordering::Relaxed);
        let board = BOARD.lock().unwrap().clone()
            .filter(|(_, _, t)| t.elapsed().as_secs() < 12)
            .map(|(fen, black, _)| (fen, black, level));
        if board == previous { continue; }
        previous = board.clone();
        *RESULT.lock().unwrap() = Value::Null;
        let Some((fen, black, _)) = board else { continue };
        let Some(pos) = chess::Position::from_fen(&fen) else { continue };
        let kind = if level == 0 { engine::EngineKind::Stockfish } else { engine::EngineKind::Builtin };
        let engine = engine::Engine::new(engine::EngineConfig { kind, stockfish_path: None });
        let (depth, ms) = engine::limits(level, 8);
        let lines = engine.search(&pos, depth, ms);
        let rows: Vec<_> = lines.iter().map(|l| json!({
            "mv": l.mv.uci(), "eval": chess::format_eval(l.cp, l.mate),
            "pv": l.pv.iter().map(|m| m.uci()).collect::<Vec<_>>().join(" ")
        })).collect();
        let status = if !rows.is_empty() { "Live" } else if pos.legal_moves().is_empty() {
            "Game over"
        } else { "Stockfish unavailable" };
        let win = lines.first().map_or(50.0, |l| l.win);
        *RESULT.lock().unwrap() = json!({
            "level":level, "status":status, "fen":pos.to_fen(), "tab_active":true,
            "my_color":if black { "Black" } else { "White" },
            "eval_pct":if pos.turn == chess::Color::White { win } else { 100.0-win },
            "best_move":rows.first().map(|r| &r["mv"]), "eval":rows.first().map(|r| &r["eval"]),
            "lines":rows
        });
    }
}

fn glyph(c: char) -> [u8; 7] {
    match c.to_ascii_uppercase() {
        'A' => [0x0e,0x11,0x11,0x1f,0x11,0x11,0x11], 'B' => [0x1e,0x11,0x11,0x1e,0x11,0x11,0x1e],
        'C' => [0x0f,0x10,0x10,0x10,0x10,0x10,0x0f], 'D' => [0x1e,0x11,0x11,0x11,0x11,0x11,0x1e],
        'E' => [0x1f,0x10,0x10,0x1e,0x10,0x10,0x1f], 'F' => [0x1f,0x10,0x10,0x1e,0x10,0x10,0x10],
        'G' => [0x0f,0x10,0x10,0x17,0x11,0x11,0x0f], 'H' => [0x11,0x11,0x11,0x1f,0x11,0x11,0x11],
        'I' => [0x1f,0x04,0x04,0x04,0x04,0x04,0x1f], 'J' => [0x01,0x01,0x01,0x01,0x11,0x11,0x0e],
        'K' => [0x11,0x12,0x14,0x18,0x14,0x12,0x11], 'L' => [0x10,0x10,0x10,0x10,0x10,0x10,0x1f],
        'M' => [0x11,0x1b,0x15,0x15,0x11,0x11,0x11], 'N' => [0x11,0x19,0x15,0x13,0x11,0x11,0x11],
        'O' => [0x0e,0x11,0x11,0x11,0x11,0x11,0x0e], 'P' => [0x1e,0x11,0x11,0x1e,0x10,0x10,0x10],
        'Q' => [0x0e,0x11,0x11,0x11,0x15,0x12,0x0d], 'R' => [0x1e,0x11,0x11,0x1e,0x14,0x12,0x11],
        'S' => [0x0f,0x10,0x10,0x0e,0x01,0x01,0x1e], 'T' => [0x1f,0x04,0x04,0x04,0x04,0x04,0x04],
        'U' => [0x11,0x11,0x11,0x11,0x11,0x11,0x0e], 'V' => [0x11,0x11,0x11,0x11,0x11,0x0a,0x04],
        'W' => [0x11,0x11,0x11,0x15,0x15,0x1b,0x11], 'X' => [0x11,0x11,0x0a,0x04,0x0a,0x11,0x11],
        'Y' => [0x11,0x11,0x0a,0x04,0x04,0x04,0x04], 'Z' => [0x1f,0x01,0x02,0x04,0x08,0x10,0x1f],
        '0' => [0x0e,0x11,0x13,0x15,0x19,0x11,0x0e], '1' => [0x04,0x0c,0x04,0x04,0x04,0x04,0x1f],
        '2' => [0x0e,0x11,0x01,0x02,0x04,0x08,0x1f], '3' => [0x1e,0x01,0x01,0x0e,0x01,0x01,0x1e],
        '4' => [0x02,0x06,0x0a,0x12,0x1f,0x02,0x02], '5' => [0x1f,0x10,0x1e,0x01,0x01,0x11,0x0e],
        '6' => [0x06,0x08,0x10,0x1e,0x11,0x11,0x0e], '7' => [0x1f,0x01,0x02,0x04,0x08,0x08,0x08],
        '8' => [0x0e,0x11,0x11,0x0e,0x11,0x11,0x0e], '9' => [0x0e,0x11,0x11,0x0f,0x01,0x02,0x0c],
        '-' => [0,0,0,0x1f,0,0,0], '+' => [0,0x04,0x04,0x1f,0x04,0x04,0],
        ':' => [0,0x04,0,0,0,0x04,0], '.' => [0,0,0,0,0,0x06,0x06],
        '/' => [0x01,0x02,0x04,0x08,0x10,0,0], '#' => [0x0a,0x0a,0x1f,0x0a,0x1f,0x0a,0x0a],
        '?' => [0x0e,0x11,0x01,0x02,0x04,0,0x04], '!' => [0x04,0x04,0x04,0x04,0x04,0,0x04],
        '(' => [0x02,0x04,0x08,0x08,0x08,0x04,0x02], ')' => [0x08,0x04,0x02,0x02,0x02,0x04,0x08],
        '\u{2192}' => [0,0x04,0x02,0x1f,0x02,0x04,0],
        ' ' => [0;7], _ => [0x1f,0x11,0x15,0x11,0x15,0x11,0x1f],
    }
}
fn text(canvas: &mut sdl2::render::Canvas<sdl2::video::Window>, value: &str, x: i32, y: i32, scale: i32, color: Color) -> Result<(), String> {
    canvas.set_draw_color(color);
    for (n, ch) in value.chars().enumerate() { for (row, bits) in glyph(ch).iter().enumerate() { for col in 0..5 { if bits & (1 << (4-col)) != 0 { canvas.fill_rect(Rect::new(x + n as i32 * 6 * scale + col * scale, y + row as i32 * scale, scale as u32, scale as u32))?; } } } }
    Ok(())
}

pub fn run() -> Result<(), String> {
    let server = Server::http("127.0.0.1:47821").map_err(|e| e.to_string())?;
    std::thread::spawn(move || receive(server));
    std::thread::spawn(analyze);
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let window = video.window("UnThinkingChess", 460, 170).position_centered()
        .borderless().always_on_top().build().map_err(|e| e.to_string())?;
    let mut canvas = window.into_canvas().present_vsync().build().map_err(|e| e.to_string())?;
    let mut events = sdl.event_pump()?;
    let mut note = String::new();
    let engine_button = Rect::new(18, 89, 204, 34);
    let display_button = Rect::new(234, 89, 208, 34);
    loop {
        for event in events.poll_iter() {
            match event {
                Event::Quit { .. } | Event::KeyDown { keycode: Some(Keycode::Escape), .. } => return Ok(()),
                Event::MouseButtonDown { x, y, .. } if engine_button.contains_point((x,y)) => {
                    LEVEL.store(engine::next_level(LEVEL.load(Ordering::Relaxed)), Ordering::Relaxed);
                }
                Event::MouseButtonDown { x, y, .. } if display_button.contains_point((x,y)) => {
                    note.clear();
                    match display::cycle(state) {
                        Ok(Some(url)) => {
                            if let Err(e) = video.clipboard().set_clipboard_text(&url) { eprintln!("{e}"); }
                            else { note = "Link copied".into(); }
                            println!("{url}");
                            if std::process::Command::new("xdg-open").arg(url).spawn().is_err() {
                                note = "Open link from terminal".into();
                            }
                        }
                        Ok(None) => {}
                        Err(e) => { display::reset(); note = e; }
                    }
                }
                _ => {}
            }
        }
        let data = snapshot();
        let field = |key: &str| data[key].as_str().unwrap_or("-");
        let white = Color::RGB(230,230,230);
        let green = Color::RGB(149,202,96);
        canvas.set_draw_color(Color::RGB(36,35,31));
        canvas.clear();
        text(&mut canvas, "UNTHINKINGCHESS", 18, 14, 2, green)?;
        text(&mut canvas, field("status"), 18, 39, 2, white)?;
        if display::mode() == 0 {
            text(&mut canvas, &format!("BEST: {}  EVAL: {}",field("best_move"),field("eval")),18,62,2,green)?;
        } else {
            text(&mut canvas, "BOARD IN BROWSER", 18,62,2,green)?;
        }
        canvas.set_draw_color(Color::RGB(67,70,58));
        canvas.fill_rect(engine_button)?;
        canvas.fill_rect(display_button)?;
        text(&mut canvas, field("engine"), 30,99,2,white)?;
        text(&mut canvas, display::LABELS[display::mode()], 246,99,2,white)?;
        text(&mut canvas, &format!("ESC CLOSE    {note}"),18,142,1,white)?;
        canvas.present();
        std::thread::sleep(Duration::from_millis(16));
    }
}
