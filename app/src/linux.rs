use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

const HOST: &str = "127.0.0.1:47821";
const W: u32 = 460;
const H: u32 = 170;

fn get(path: &str) -> Option<String> {
    let mut stream = TcpStream::connect_timeout(&HOST.parse().ok()?, Duration::from_millis(250)).ok()?;
    stream.set_read_timeout(Some(Duration::from_millis(350))).ok()?;
    write!(stream, "GET {path} HTTP/1.1\r\nHost: {HOST}\r\nConnection: close\r\n\r\n").ok()?;
    let mut response = String::new();
    stream.read_to_string(&mut response).ok()?;
    response.split_once("\r\n\r\n").map(|(_, body)| body.to_owned())
}

fn field(body: &str, name: &str) -> String {
    let needle = format!("\"{name}\":");
    let Some(start) = body.find(&needle).map(|i| i + needle.len()) else { return "-".into() };
    let rest = body[start..].trim_start();
    if let Some(value) = rest.strip_prefix('"') {
        value.split('"').next().unwrap_or("-").to_owned()
    } else {
        rest.split([',', '}']).next().unwrap_or("-").trim().to_owned()
    }
}

fn glyph(c: char) -> [u8; 7] {
    match c.to_ascii_uppercase() {
        'A' => [0x0e,0x11,0x11,0x1f,0x11,0x11,0x11], 'B' => [0x1e,0x11,0x11,0x1e,0x11,0x11,0x1e],
        'C' => [0x0f,0x10,0x10,0x10,0x10,0x10,0x0f], 'D' => [0x1e,0x11,0x11,0x11,0x11,0x11,0x1e],
        'E' => [0x1f,0x10,0x10,0x1e,0x10,0x10,0x1f], 'G' => [0x0f,0x10,0x10,0x17,0x11,0x11,0x0f],
        'I' => [0x1f,0x04,0x04,0x04,0x04,0x04,0x1f], 'L' => [0x10,0x10,0x10,0x10,0x10,0x10,0x1f],
        'M' => [0x11,0x1b,0x15,0x15,0x11,0x11,0x11], 'N' => [0x11,0x19,0x15,0x13,0x11,0x11,0x11],
        'O' => [0x0e,0x11,0x11,0x11,0x11,0x11,0x0e], 'P' => [0x1e,0x11,0x11,0x1e,0x10,0x10,0x10],
        'R' => [0x1e,0x11,0x11,0x1e,0x14,0x12,0x11], 'S' => [0x0f,0x10,0x10,0x0e,0x01,0x01,0x1e],
        'T' => [0x1f,0x04,0x04,0x04,0x04,0x04,0x04], 'U' => [0x11,0x11,0x11,0x11,0x11,0x11,0x0e],
        'V' => [0x11,0x11,0x11,0x11,0x11,0x0a,0x04], 'Y' => [0x11,0x11,0x0a,0x04,0x04,0x04,0x04],
        '0' => [0x0e,0x11,0x13,0x15,0x19,0x11,0x0e], '1' => [0x04,0x0c,0x04,0x04,0x04,0x04,0x1f],
        '2' => [0x0e,0x11,0x01,0x02,0x04,0x08,0x1f], '3' => [0x1e,0x01,0x01,0x0e,0x01,0x01,0x1e],
        '-' => [0,0,0,0x1f,0,0,0], ':' => [0,0x04,0,0,0,0x04,0], '.' => [0,0,0,0,0,0x06,0x06],
        '/' => [0x01,0x02,0x04,0x08,0x10,0,0], ' ' => [0;7], _ => [0x1f,0x11,0x15,0x11,0x15,0x11,0x1f],
    }
}
fn text(canvas: &mut sdl2::render::Canvas<sdl2::video::Window>, value: &str, x: i32, y: i32, scale: i32, color: Color) -> Result<(), String> {
    canvas.set_draw_color(color);
    for (n, ch) in value.chars().enumerate() { for (row, bits) in glyph(ch).iter().enumerate() { for col in 0..5 { if bits & (1 << (4-col)) != 0 { canvas.fill_rect(Rect::new(x + n as i32 * 6 * scale + col * scale, y + row as i32 * scale, scale as u32, scale as u32))?; } } } }
    Ok(())
}

pub fn run() -> Result<(), String> {
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let window = video.window("UnChess | Linux overlay", W, H).position_centered().borderless().always_on_top().build().map_err(|e| e.to_string())?;
    let mut canvas = window.into_canvas().present_vsync().build().map_err(|e| e.to_string())?;
    let mut events = sdl.event_pump()?;
    let mut last = Instant::now();
    let mut status = None;
    'running: loop {
        for event in events.poll_iter() { if matches!(event, Event::Quit { .. } | Event::KeyDown { keycode: Some(Keycode::Escape), .. }) { break 'running; } }
        if last.elapsed() >= Duration::from_millis(750) { status = get("/unchess-local/status"); last = Instant::now(); }
        let (state, best, engine, eval) = match &status { Some(body) => (field(body,"status"), field(body,"best_move"), field(body,"engine"), field(body,"eval")), None => ("OFFLINE".into(), "-".into(), "-".into(), "-") };
        canvas.set_draw_color(Color::RGB(36,35,31)); canvas.clear();
        canvas.set_draw_color(Color::RGB(129,182,76)); canvas.fill_rect(Rect::new(18,18,W-36,3))?;
        text(&mut canvas, "UNCHESS LINUX", 18, 32, 3, Color::RGB(230,230,230))?;
        text(&mut canvas, &format!("STATUS: {state}"), 18, 68, 2, Color::RGB(220,220,220))?;
        text(&mut canvas, &format!("BEST: {best}  EVAL: {eval}"), 18, 91, 2, Color::RGB(129,182,76))?;
        text(&mut canvas, &format!("ENGINE: {engine}"), 18, 114, 2, Color::RGB(180,180,180))?;
        text(&mut canvas, "ESC CLOSE", 18, 145, 1, Color::RGB(140,140,140))?;
        canvas.present(); std::thread::sleep(Duration::from_millis(16));
    }
    Ok(())
}
