use crate::{chess, display, engine};
use sdl2::{event::Event, keyboard::Keycode, pixels::Color, rect::Rect};
use serde_json::{json, Value};
use std::io::Read;
use std::sync::{atomic::{AtomicI32, Ordering}, Mutex};
use std::time::{Duration, Instant};
use tiny_http::{Method, Response, Server};

static LEVEL: AtomicI32 = AtomicI32::new(1600);
#[derive(Clone, PartialEq)]
struct Board {
    fen: String,
    black: bool,
    id: String,
    result: String,
}
static BOARD: Mutex<Option<(Board, Instant)>> = Mutex::new(None);
static RESULT: Mutex<Value> = Mutex::new(Value::Null);

fn snapshot() -> Value {
    let level = LEVEL.load(Ordering::Relaxed);
    let mut result = RESULT.lock().unwrap().clone();
    if result["level"] != level && result["review"]["outcome"].is_null() {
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
                            .map(|fen| (Board {
                                fen: fen.to_owned(),
                                black: msg["myColor"] == "b",
                                id: format!("{}/{}", msg["site"].as_str().unwrap_or_default(),
                                    msg["gameId"].as_str().unwrap_or_default()),
                                result: msg["gameResult"].as_str().unwrap_or_default().to_owned(),
                            }, Instant::now()));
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
    let mut game = crate::review::Game::default();
    loop {
        std::thread::sleep(Duration::from_millis(80));
        let level = LEVEL.load(Ordering::Relaxed);
        let board = BOARD.lock().unwrap().clone()
            .filter(|(_, t)| t.elapsed().as_secs() < 12)
            .map(|(board, _)| (board, level));
        if board == previous { continue; }
        previous = board.clone();
        let Some((board, _)) = board else {
            if game.review.outcome.is_none() { *RESULT.lock().unwrap() = Value::Null; }
            continue;
        };
        let Some(pos) = chess::Position::from_fen(&board.fen) else { continue };
        let black = board.black;
        let me = if black { chess::Color::Black } else { chess::Color::White };
        let kind = if level == 0 { engine::EngineKind::Stockfish } else { engine::EngineKind::Builtin };
        let engine = engine::Engine::new(engine::EngineConfig { kind, stockfish_path: None });
        let (depth, ms) = engine::limits(level, 8);
        game.observe(&pos, me, &board.id, &board.result, &engine);
        let finished = game.review.outcome.is_some();
        let lines = if finished { Vec::new() } else { engine.search(&pos, depth, ms) };
        game.lines = if !lines.is_empty() && depth < 7 {
            engine.search(&pos, 7, 450)
        } else { lines.clone() };
        let rows: Vec<_> = lines.iter().map(|l| json!({
            "mv": l.mv.uci(), "eval": chess::format_eval(l.cp, l.mate),
            "pv": l.pv.iter().skip(1).take(3).map(|m| m.uci()).collect::<Vec<_>>().join(" ")
        })).collect();
        let status = if !rows.is_empty() { "Live" } else if finished {
            "Game over"
        } else { "Stockfish unavailable" };
        let win = lines.first().map_or(50.0, |l| l.win);
        *RESULT.lock().unwrap() = json!({
            "review":game.review.json(), "level":level, "status":status, "fen":pos.to_fen(), "tab_active":true,
            "my_color":if black { "Black" } else { "White" },
            "eval_pct":if pos.turn == chess::Color::White { win } else { 100.0-win },
            "best_move":rows.first().map(|r| &r["mv"]), "eval":rows.first().map(|r| &r["eval"]),
            "lines":rows
        });
    }
}

type Canvas = sdl2::render::Canvas<sdl2::video::Window>;
use fontdue::Font;
use sdl2::pixels::PixelFormatEnum;
use sdl2::render::BlendMode;

const PAPER: Color = Color::RGB(246, 246, 246);
const INK: Color = Color::RGB(14, 14, 14);
const MUTED: Color = Color::RGB(175, 175, 175);

fn label(canvas: &mut Canvas, font: &Font, text: &str, size: f32, color: Color,
         rect: Rect, centered: bool) -> Result<(), String> {
    if text.is_empty() { return Ok(()); }
    let w = rect.width() as usize;
    let h = rect.height() as usize;
    let mut pixels = vec![0u8; w*h*4];
    let width: f32 = text.chars().map(|c| font.metrics(c, size).advance_width).sum();
    let mut pen = if centered { (w as f32 - width).max(0.0) / 2.0 } else { 0.0 };
    let baseline = (h as f32 * 0.5 + size * 0.35).round() as i32;
    for ch in text.chars() {
        if pen >= w as f32 { break; }
        let (m, coverage) = font.rasterize(ch, size);
        let x0 = pen.round() as i32 + m.xmin;
        let y0 = baseline - m.height as i32 - m.ymin;
        for (i, alpha) in coverage.into_iter().enumerate() {
            let x = x0 + (i % m.width) as i32;
            let y = y0 + (i / m.width) as i32;
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { continue; }
            let offset = (y as usize*w + x as usize)*4;
            pixels[offset..offset+4].copy_from_slice(&[color.r, color.g, color.b, alpha]);
        }
        pen += m.advance_width;
    }
    let creator = canvas.texture_creator();
    let mut texture = creator.create_texture_static(PixelFormatEnum::RGBA32, rect.width(), rect.height())
        .map_err(|e| e.to_string())?;
    texture.set_blend_mode(BlendMode::Blend);
    texture.update(None, &pixels, w*4).map_err(|e| e.to_string())?;
    canvas.copy(&texture, None, rect)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action { Level(i32), Display(usize), Close }

fn buttons() -> Vec<(Action, Rect, String)> {
    let mut buttons = Vec::new();
    for (i, level) in engine::LEVELS.into_iter().enumerate() {
        let rect = Rect::new(20+(i%5) as i32*78, 145+(i/5) as i32*39,
                             if level == 0 {384} else {72}, 33);
        let name = if level == 0 { "Stockfish".to_owned() } else { level.to_string() };
        buttons.push((Action::Level(level),rect,name));
    }
    for (i, name) in display::LABELS.iter().enumerate() {
        buttons.push((Action::Display(i),Rect::new(20+i as i32*130,296,124,36),name.to_string()));
    }
    buttons.push((Action::Close,Rect::new(370,12,34,30),"×".into()));
    buttons
}

pub fn run() -> Result<(), String> {
    let server = Server::http("127.0.0.1:47821").map_err(|e| e.to_string())?;
    std::thread::spawn(move || receive(server));
    std::thread::spawn(analyze);
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let window = video.window("UnThinkingChess", 424, 378).position_centered()
        .borderless().always_on_top().build().map_err(|e| e.to_string())?;
    let mut canvas = window.into_canvas().present_vsync().build().map_err(|e| e.to_string())?;
    let regular = Font::from_bytes(display::REGULAR, Default::default()).map_err(|e| e.to_string())?;
    let bold = Font::from_bytes(display::BOLD, Default::default()).map_err(|e| e.to_string())?;
    let mut events = sdl.event_pump()?;
    let controls = buttons();
    let mut note = String::new();
    let mut last = Value::Null;
    let mut hovered = None;
    let mut dirty = true;
    let mut drag = None;
    loop {
        for event in events.poll_iter() {
            let action = match event {
                Event::Quit { .. } | Event::KeyDown { keycode: Some(Keycode::Escape), .. } => return Ok(()),
                Event::Window { .. } => { dirty = true; continue; }
                Event::MouseButtonUp { .. } => { drag = None; continue; }
                Event::MouseMotion { x, y, .. } => {
                    if let Some((dx, dy)) = drag {
                        let (wx,wy) = canvas.window().position();
                        use sdl2::video::WindowPos::Positioned;
                        canvas.window_mut().set_position(Positioned(wx+x-dx),Positioned(wy+y-dy));
                    }
                    continue;
                }
                Event::MouseButtonDown { x, y, mouse_btn: sdl2::mouse::MouseButton::Left, .. } => {
                    let Some((action,_,_)) = controls.iter().find(|(_,r,_)| r.contains_point((x,y))) else {
                        if y < 50 { drag = Some((x,y)); }
                        continue;
                    };
                    *action
                }
                _ => continue,
            };
            dirty = true;
            match action {
                Action::Close => return Ok(()),
                Action::Level(value) => LEVEL.store(value, Ordering::Relaxed),
                Action::Display(target) => {
                    note.clear();
                    match display::select(target, state) {
                        Ok(Some(url)) => {
                            let copied = video.clipboard().set_clipboard_text(&url).is_ok();
                            note = if copied { format!("{url}   ·   Copied") } else { url.clone() };
                            if std::process::Command::new("xdg-open").arg(&url).spawn().is_err() {
                                note = format!("Open {url}");
                            }
                        }
                        Ok(None) => {}
                        Err(error) => note = error,
                    }
                }
            }
        }
        let cursor = events.mouse_state();
        let hover = controls.iter().find(|(_,r,_)| r.contains_point((cursor.x(),cursor.y()))).map(|b| b.0);
        let data = snapshot();
        if dirty || data != last || hover != hovered {
            hovered = hover;
            dirty = false;
            let field = |key: &str| data[key].as_str().unwrap_or("—");
            canvas.set_draw_color(INK);
            canvas.clear();
            label(&mut canvas,&bold,"UnThinkingChess",22.,PAPER,Rect::new(20,10,260,34),false)?;
            canvas.set_draw_color(Color::RGB(30,30,30));
            canvas.fill_rect(Rect::new(20,54,384,50))?;
            let status = if display::mode() == 0 && data["best_move"].is_string() {
                format!("{}    ·    {}",field("best_move"),field("eval"))
            } else { field("status").to_owned() };
            label(&mut canvas,&bold,&status,16.,PAPER,Rect::new(31,54,235,50),false)?;
            label(&mut canvas,&regular,field("engine"),15.,MUTED,Rect::new(277,54,125,50),true)?;
            label(&mut canvas,&bold,"HUMAN ELO",13.,MUTED,Rect::new(20,111,280,31),false)?;
            label(&mut canvas,&bold,"DISPLAY",13.,MUTED,Rect::new(20,262,280,31),false)?;
            for (action,rect,title) in &controls {
                let active = match *action {
                    Action::Level(value) => value == LEVEL.load(Ordering::Relaxed),
                    Action::Display(mode) => mode == display::mode(),
                    Action::Close => false,
                };
                let bg = if active { PAPER } else if hover == Some(*action) { Color::RGB(63,63,63) }
                    else { Color::RGB(35,35,35) };
                canvas.set_draw_color(bg);
                canvas.fill_rect(*rect)?;
                label(&mut canvas,&bold,title,15.,if active { INK } else { PAPER },*rect,true)?;
            }
            let hint = if note.is_empty() { "Drag title to move   ·   Esc to close" } else { &note };
            label(&mut canvas,&regular,hint,14.,MUTED,Rect::new(20,338,384,32),false)?;
            canvas.present();
            last = data;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn distinct_selectors() {
    let controls = buttons();
    assert_eq!(controls.len(), 15);
    for (i,(_,rect,_)) in controls.iter().enumerate() {
        assert!(controls[..i].iter().all(|(_,other,_)| !other.has_intersection(*rect)));
    }
}
