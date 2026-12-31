use super::draw::{Assets, Frame, BODY, PAD, WIDTH};
use super::{state, Settings, SESSION};
use crate::{display, engine, theme};
use sdl2::{event::Event, keyboard::Keycode, mouse::MouseButton, pixels::PixelFormatEnum};
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Action {
    Tab(usize),
    Close,
    Minimize,
    Pause,
    Level(i32),
    Display(usize),
    Theme(usize),
    Arrows,
    Opponent,
    Best,
    Eval,
    Pv,
    Depth,
    Fen,
    ResetStats,
    Color(usize),
    Swatch(Option<u32>),
    Reset,
    Play(display::Control),
    Adaptive,
    Classification,
}

#[derive(Clone, PartialEq)]
struct Panel {
    tab: usize,
    settings: Settings,
    paused: bool,
    mode: usize,
    selected_color: usize,
    data: Value,
    note: String,
}

const TABS: [&str; 6] = ["Home", "Review", "Analysis", "Auto-Play", "Display", "Settings"];
const ANALYSIS: usize = 2;

impl Panel {
    fn height(&self) -> i32 {
        let h = match self.tab {
            0 => 300,
            1 => 384,
            ANALYSIS => {
                let rows = self.rows().len() as i32;
                348 + if self.settings.eval { 14 } else { 0 }
                    + if rows == 0 { 52 } else { 25 + rows * self.row_height() }
            }
            3 => 386,
            4 => 300,
            _ => 358,
        };
        h + if self.note.is_empty() { 0 } else { 29 }
    }

    fn rows(&self) -> &[Value] {
        let s = self.settings;
        if self.paused || (!s.opponent && self.data["my_turn"] == false) {
            return &[];
        }
        let rows = self.data["lines"].as_array().map(Vec::as_slice).unwrap_or_default();
        &rows[..rows.len().min(if s.best_only { 1 } else { 3 })]
    }

    fn row_height(&self) -> i32 {
        if self.settings.pv {
            52
        } else {
            37
        }
    }

    fn draw<'a>(&self, assets: &'a Assets, hover: Option<Action>) -> Frame<'a> {
        let t = theme::get(self.settings.theme);
        let mut f = Frame::new(assets, t, self.height(), hover);
        f.fill([0, 0, WIDTH, 94], 0, t.head);
        f.fill([0, 0, WIDTH, 3], 0, if self.paused { t.track } else { t.accent });
        f.fill([0, 45, WIDTH, 1], 0, t.border);
        f.fill([0, 93, WIDTH, 1], 0, t.border);
        f.logo();
        f.text([43, 2, 112, 42], "UnThinkingChess", 12., true, t.text_w, 0);
        let turn = if self.paused {
            "Paused"
        } else if self.data["review"]["outcome"].is_string() {
            "Game over"
        } else if self.data["my_turn"] == true {
            "Your turn"
        } else if self.data["my_turn"] == false {
            "Opp turn"
        } else {
            "Idle"
        };
        f.button(Action::Pause, [156, 12, 71, 23], turn, !self.paused);
        if let Some(eval) = self.data["eval"].as_str() {
            f.text([228, 2, 51, 42], eval, 12., true, t.text_p, 1);
        }
        for (a, x) in [(Action::Minimize, 292), (Action::Close, 320)] {
            let rect = [x - 12, 11, 25, 25];
            f.hits.push((a, rect));
            if hover == Some(a) {
                f.fill(rect, 5, t.btn_hov);
            }
            if a == Action::Minimize {
                f.icon(x, 24, &[(-5, 0), (5, 0)], t.text_s, false);
            } else {
                f.icon(x, 24, &[(-4, -4), (4, 4)], t.text_s, false);
                f.icon(x, 24, &[(-4, 4), (4, -4)], t.text_s, false);
            }
        }
        for (i, label) in TABS.iter().enumerate() {
            let x = i as i32 * WIDTH / TABS.len() as i32;
            let w = (i as i32 + 1) * WIDTH / TABS.len() as i32 - x;
            let cx = x + w / 2;
            let active = self.tab == i;
            let a = Action::Tab(i);
            f.hits.push((a, [x, 46, w, 47]));
            if active || hover == Some(a) {
                f.fill([x + 2, 50, w - 4, 39], 6, if active { t.on_bg } else { t.btn });
            }
            if active {
                f.fill([x + 10, 91, w - 20, 3], 1, t.accent);
            }
            let c = if active { t.accent_hi } else { t.text_m };
            match i {
                0 => f.icon(cx, 62, &[(-7, 0), (0, -7), (7, 0), (5, 0), (5, 6), (-5, 6), (-5, 0), (-7, 0)], c, false),
                1 => {
                    f.fill([cx - 4, 54, 8, 8], 4, c);
                    f.fill([cx - 3, 61, 6, 6], 1, c);
                    f.fill([cx - 5, 61, 10, 2], 1, c);
                    f.fill([cx - 6, 66, 12, 3], 1, c);
                }
                2 => f.icon(cx, 62, &[(2, -8), (-6, 1), (0, 1), (-2, 8), (6, -2), (0, -2)], c, true),
                3 => {
                    f.icon(cx, 62, &[(-5, -7), (7, 0), (-5, 7), (-5, -7)], c, false);
                    if display::autoplay().enabled { f.fill([cx + 10, 54, 5, 5], 2, t.accent_hi); }
                }
                4 => {
                    f.card([cx - 8, 55, 16, 11], t.head, c);
                    f.fill([cx - 1, 66, 2, 2], 0, c);
                    f.fill([cx - 5, 68, 10, 1], 0, c);
                }
                _ => {
                    f.fill([cx - 6, 56, 12, 12], 6, c);
                    f.fill([cx - 3, 59, 6, 6], 3, t.head);
                    for (dx, dy) in [(0, 7), (0, -7), (6, 4), (-6, 4), (6, -4), (-6, -4)] {
                        f.fill([cx + dx - 1, 61 + dy, 3, 3], 1, c);
                    }
                }
            }
            f.text([x, 70, w, 17], label, 10., true, c, 1);
        }
        match self.tab {
            0 => self.home(&mut f),
            1 => self.review(&mut f),
            ANALYSIS => self.analysis(&mut f),
            3 => self.autoplay(&mut f),
            4 => self.display(&mut f),
            _ => self.settings(&mut f),
        }
        if !self.note.is_empty() {
            f.text([PAD, self.height() - 32, BODY, 24], &self.note, 11.5, false, t.text_s, 1);
        }
        f
    }

    fn home(&self, f: &mut Frame) {
        let t = f.th;
        let hero = [PAD, 107, BODY, 38];
        f.hits.push((Action::Pause, hero));
        let color = if self.paused {
            t.btn
        } else if f.hover == Some(Action::Pause) {
            t.accent_hi
        } else {
            t.accent
        };
        f.fill([PAD, 110, BODY, 38], 7, if self.paused { t.track } else { t.accent_sh });
        f.fill(hero, 7, color);
        f.text(
            hero,
            if self.paused { "Paused  ·  Click to enable" } else { "Active  ·  Click to pause" },
            14.,
            true,
            if self.paused { t.text_p } else { t.bg },
            1,
        );
        f.card([PAD, 161, BODY, 126], t.card, t.border);
        for (i, (name, value)) in [
            ("Site", self.data["site"].as_str().unwrap_or("Idle")),
            ("Engine", self.data["engine"].as_str().unwrap_or("—")),
            ("Display", display::LABELS[self.mode]),
            ("Version", concat!("v", env!("CARGO_PKG_VERSION"), "  ·  Linux")),
        ]
        .iter()
        .enumerate()
        {
            let y = 162 + i as i32 * 31;
            if i > 0 {
                f.fill([24, y, BODY - 24, 1], 0, t.div);
            }
            f.text([24, y, 100, 31], name, 12., false, t.text_m, 0);
            f.text([132, y, WIDTH - 156, 31], value, 12., true, t.text_p, 2);
        }
    }

    fn review(&self, f: &mut Frame) {
        let t = f.th;
        let review = &self.data["review"];
        let accuracy = review["accuracy"].as_i64();
        let score = accuracy.map_or("—".into(), |n| format!("{n}%"));
        let mut label = review["opponent_accuracy"].as_i64()
            .map_or("Move accuracy".into(), |n| format!("Opponent {n}%"));
        if let Some(target) = review["target"].as_i64().filter(|_| review["outcome"].is_null()) {
            label.push_str(&format!(" · Target {target}%"));
        }
        f.text([PAD, 104, 220, 24], &label, 13., true, t.text_p, 0);
        f.text([WIDTH - 102, 104, 90, 24], &score, 14., true, t.accent_hi, 2);
        f.fill([PAD, 134, BODY, 6], 3, t.track);
        f.fill([PAD, 134, (BODY * accuracy.unwrap_or_default() as i32) / 100, 6], 3, t.accent);
        for (i, name) in
            ["Brilliant", "Great", "Best", "Book", "Good", "Inaccuracy", "Mistake", "Blunder"].iter().enumerate()
        {
            let x = PAD + i as i32 % 4 * 82;
            let y = 153 + i as i32 / 4 * 56;
            let count = review["counts"][name.to_lowercase()].as_u64().unwrap_or(0);
            f.card([x, y, 76, 50], t.card, t.border);
            f.text([x, y + 3, 76, 24], &count.to_string(), 16., true, t.text_p, 1);
            f.text([x, y + 25, 76, 20], name, 11., false, t.text_s, 1);
        }
        let last = review["last"].as_str().filter(|s| !s.is_empty()).unwrap_or("No rated moves yet");
        let detail = if review["outcome"].is_string() {
            self.data["status"].as_str().unwrap_or(last)
        } else { review["notice"].as_str().filter(|s| !s.is_empty()).unwrap_or(last) };
        f.text([PAD, 266, BODY, 22], detail, 12., false, t.text_s, 1);
        f.button(Action::ResetStats, [PAD, 299, BODY, 32], "Reset Stats", false);
        f.toggle(Action::Classification, [PAD, 340, BODY, 31], "Move badges", self.settings.classification);
    }

    fn analysis(&self, f: &mut Frame) {
        let t = f.th;
        let s = self.settings;
        for (i, (a, name, on)) in [
            (Action::Opponent, "Opp Arrows", s.opponent),
            (Action::Arrows, "Arrows", s.arrows),
            (Action::Best, "Best only", s.best_only),
            (Action::Pv, "Show PV", s.pv),
        ]
        .into_iter()
        .enumerate()
        {
            f.toggle(a, [PAD + i as i32 % 2 * 164, 104 + i as i32 / 2 * 35, 158, 29], name, on);
        }
        let mut y = 178;
        if s.eval {
            let pct = self.data["eval_pct"].as_f64().unwrap_or(50.).clamp(4., 96.);
            f.fill([PAD, y, BODY, 6], 3, 0x363636);
            f.fill([PAD, y, (BODY as f64 * pct / 100.) as i32, 6], 3, 0xF6F6F6);
            f.fill([WIDTH / 2, y - 1, 1, 8], 0, 0x888888);
            y += 14;
        }
        let rows = self.rows();
        if rows.is_empty() {
            let status = self.data["status"].as_str().unwrap_or("Waiting for board");
            let status = if status == "Live" { "Waiting for your turn" } else { status };
            f.text([PAD, y, BODY, 44], status, 13., false, t.text_s, 1);
            y += 52;
        } else {
            let label = if self.data["my_turn"] != true { "OPPONENT MOVES" }
                else if s.adaptive { "SUGGESTIONS" } else { "BEST MOVES" };
            f.text([PAD, y, 220, 20], label, 10.5, true, t.text_m, 0);
            f.text([WIDTH - 78, y, 66, 20], "WIN %", 10.5, true, t.text_m, 2);
            y += 25;
            for (i, r) in rows.iter().enumerate() {
                let best = i == 0;
                let color = if best { t.accent } else { t.btn_hov };
                let win = r["win"].as_i64().unwrap_or(50).clamp(0, 100) as i32;
                f.card(
                    [PAD, y, BODY, self.row_height() - 4],
                    if best { t.on_bg } else { t.card },
                    if best { t.accent } else { t.border },
                );
                f.fill([19, y + 7, 18, 18], 4, color);
                f.text([19, y + 7, 18, 18], &(i + 1).to_string(), 11., true, if best { t.bg } else { t.text_p }, 1);
                f.text([46, y + 1, 145, 24], r["label"].as_str().unwrap_or(""), 14., true, t.text_p, 0);
                f.text([196, y + 1, 70, 24], r["eval"].as_str().unwrap_or(""), 12., true, t.text_s, 2);
                f.text([270, y + 1, 54, 24], &format!("{win}%"), 12., true, t.text_p, 2);
                f.fill([46, y + 25, 278, 3], 1, t.track);
                f.fill([46, y + 25, 278 * win / 100, 3], 1, if best { t.accent } else { t.text_m });
                if s.pv {
                    f.text([46, y + 29, 268, 17], r["pv"].as_str().unwrap_or(""), 11., false, t.text_s, 0);
                }
                y += self.row_height();
            }
        }
        f.fill([0, y + 3, WIDTH, 1], 0, t.div);
        f.button(Action::Eval, [PAD, y + 13, 104, 26], "Eval", s.eval);
        f.button(Action::Depth, [121, y + 13, 104, 26], &format!("Depth {}", s.depth), false);
        f.button(Action::Fen, [230, y + 13, 104, 26], "Copy FEN", false);
        f.text([PAD, y + 43, 140, 25], "Human ELO", 12., true, t.text_s, 0);
        let auto = if s.adaptive {
            format!("Auto · {}", self.data["level"].as_i64().unwrap_or(s.level as i64))
        } else {
            "Auto".to_owned()
        };
        f.toggle(Action::Adaptive, [190, y + 43, 144, 23], &auto, s.adaptive);
        for (i, level) in engine::LEVELS.into_iter().enumerate() {
            let rect = [PAD + i as i32 % 5 * 65, y + 70 + i as i32 / 5 * 30, if level == 0 { BODY } else { 61 }, 26];
            let name = if level == 0 { "Stockfish".into() } else { level.to_string() };
            f.hits.push((Action::Level(level), rect));
            let active = !s.adaptive && level == s.level;
            let hover = f.hover == Some(Action::Level(level));
            f.fill(
                rect,
                5,
                if active {
                    t.accent
                } else if hover {
                    t.btn_hov
                } else {
                    t.btn
                },
            );
            f.text(rect, &name, 12., true, if active { t.bg } else { t.text_p }, 1);
        }
    }

    fn autoplay(&self, f: &mut Frame) {
        let t = f.th;
        let ap = display::autoplay();
        for (i, (action, label, on)) in ap.buttons().into_iter().enumerate() {
            let rect = if i == 0 {
                [PAD, 105, BODY, 32]
            } else {
                let n = i as i32 - 1;
                [PAD + n % 3 * 109, 168 + n / 3 * 63, 104, 29]
            };
            f.button(Action::Play(action), rect, label, on);
        }
        for (label, y) in [("Candidate move", 141), ("Timing", 204), ("Base delay", 268)] {
            f.text([PAD, y, BODY, 24], label, 12., true, t.text_s, 0);
        }
        if ap.mode == display::Timing::HumanLike {
            f.button(Action::Play(display::Control::AutoDelay(!ap.auto_delay)), [PAD + 109, 265, 104, 26],
                if ap.auto_delay { "Auto   ON" } else { "Auto   OFF" }, ap.auto_delay);
        }
        f.text([PAD, 268, BODY, 24], &format!("{:.1} s", ap.base_delay() as f32 / 10.), 13., true, t.text_p, 2);
        if ap.automatic() {
            f.text([PAD, 293, BODY, 26], &ap.time_label(), 12., true, t.accent_hi, 0);
        } else {
            let x = 28 + (ap.delay as i32 - 1) * 10;
            f.fill([28, 304, 290, 4], 2, t.border);
            f.fill([28, 304, x - 28, 4], 2, t.accent);
            f.fill([x - 6, 300, 12, 12], 6, t.accent_hi);
            for n in 1..=30 {
                f.hits.push((Action::Play(display::Control::Delay(n)), [23 + (n as i32 - 1) * 10, 293, 10, 26]));
            }
        }
        f.text([PAD, 324, BODY, 24], ap.hint(), 12., false, t.text_s, 0);
        let status = if !ap.available { "Open a game and resume analysis" }
            else if ap.enabled { "Running · Press Esc on the board to stop" } else { "Ready" };
        f.text([PAD, 350, BODY, 22], status, 11.5, true, t.text_m, 0);
    }

    fn display(&self, f: &mut Frame) {
        let t = f.th;
        for (i, detail) in [
            "Draw arrows on the browser board",
            "Open the board on this computer",
            "Share the board on your local network",
        ]
        .iter()
        .enumerate()
        {
            let y = 106 + i as i32 * 63;
            let a = Action::Display(i);
            let rect = [PAD, y, BODY, 55];
            let active = i == self.mode;
            f.hits.push((a, rect));
            let bg = if active {
                t.on_bg
            } else if f.hover == Some(a) {
                t.btn_hov
            } else {
                t.card
            };
            f.card(rect, bg, if active { t.accent } else { t.border });
            f.text(
                [24, y + 5, 250, 22],
                display::LABELS[i],
                14.,
                true,
                if active { t.accent_hi } else { t.text_p },
                0,
            );
            f.text([24, y + 26, 288, 20], detail, 12., false, t.text_s, 0);
            f.fill([305, y + 20, 14, 14], 7, if active { t.accent } else { t.track });
            f.fill([308, y + 23, 8, 8], 4, if active { t.bg } else { bg });
        }
    }

    fn settings(&self, f: &mut Frame) {
        let t = f.th;
        f.text([PAD, 102, BODY, 22], "Themes", 12., true, t.text_s, 0);
        for (i, name) in ["Mono", "Lichess", "Duolingo", "Solar Dk", "Solar Lt", "Catpuc."].iter().enumerate() {
            let rect = [PAD + i as i32 % 3 * 109, 130 + i as i32 / 3 * 35, 104, 29];
            f.button(Action::Theme(i), rect, name, self.settings.theme == i);
            f.fill([rect[0] + 7, rect[1] + 10, 9, 9], 4, theme::get(i).accent);
        }
        f.text([PAD, 204, 120, 30], "Arrow colors", 12., true, t.text_s, 0);
        for (i, color) in self.settings.palette(true).into_iter().enumerate() {
            let x = 148 + i as i32 * 63;
            let rect = [x, 204, 59, 30];
            f.button(Action::Color(i), rect, "", i == self.selected_color);
            f.fill([x + 9, 211, 16, 16], 4, t.text_m);
            f.fill([x + 10, 212, 14, 14], 3, color);
            f.text([x + 26, 204, 28, 30], &(i + 1).to_string(), 12., true, t.text_p, 1);
        }
        for (i, c) in [0xFFFFFF, 0x242424, 0xABABAB, 0xF15D62, 0xFFAC35, 0x81B64C, 0x00CD9C, 0x3692E7, 0xBD8AFF]
            .into_iter()
            .enumerate()
        {
            let a = Action::Swatch(Some(c));
            let rect = [PAD + i as i32 * 36, 244, 33, 28];
            f.hits.push((a, rect));
            let selected = self.settings.colors[self.selected_color] == Some(c);
            f.card(rect, c, if selected || f.hover == Some(a) { t.accent_hi } else { t.border });
        }
        f.button(Action::Swatch(None), [PAD, 281, BODY, 28], "Use theme color", false);
        f.button(Action::Reset, [PAD, 318, BODY, 28], "Reset Settings", false);
    }
}

impl Panel {
    fn apply(&mut self, action: Action, video: &sdl2::VideoSubsystem) {
        let old = self.settings;
        let s = &mut self.settings;
        self.note.clear();
        match action {
            Action::Tab(tab) => self.tab = tab,
            Action::Play(action) => {
                display::control(action);
            }
            Action::Pause => self.paused = !self.paused,
            Action::Arrows => s.arrows = !s.arrows,
            Action::Opponent => s.opponent = !s.opponent,
            Action::Best => s.best_only = !s.best_only,
            Action::Eval => s.eval = !s.eval,
            Action::Pv => s.pv = !s.pv,
            Action::Depth => s.depth = if s.depth == 10 { 5 } else { s.depth + 1 },
            Action::Level(level) => {
                s.level = level;
                s.adaptive = false;
            }
            Action::Classification => s.classification = !s.classification,
            Action::Adaptive => {
                s.adaptive = !s.adaptive;
                if s.level == 0 {
                    s.level = 1600;
                }
            }
            Action::Theme(idx) => s.theme = idx,
            Action::Color(idx) => self.selected_color = idx,
            Action::Swatch(color) => s.colors[self.selected_color] = color,
            Action::Reset => *s = Settings::default(),
            Action::ResetStats => SESSION.lock().unwrap().reset += 1,
            Action::Fen => {
                self.note = match self.data["fen"].as_str() {
                    Some(fen) if video.clipboard().set_clipboard_text(fen).is_ok() => "FEN copied",
                    Some(_) => "Clipboard unavailable",
                    None => "Waiting for board",
                }
                .into();
            }
            Action::Display(mode) => {
                match display::select(mode, state) {
                    Ok(Some(url)) => {
                        let copied = video.clipboard().set_clipboard_text(&url).is_ok();
                        self.note = if copied { format!("{url}  ·  Copied") } else { url.clone() };
                        if std::process::Command::new("xdg-open").arg(&url).spawn().is_err() {
                            self.note = format!("Open {url}");
                        }
                    }
                    Ok(None) => {}
                    Err(error) => self.note = error,
                }
                self.mode = display::mode();
            }
            Action::Minimize | Action::Close => unreachable!(),
        }
        if old != *s && s.save().is_err() {
            self.note = "Could not save settings".into();
        }
        let mut session = SESSION.lock().unwrap();
        session.settings = *s;
        session.paused = self.paused;
    }
}

pub(super) fn run() -> Result<(), String> {
    let mut panel = Panel {
        tab: ANALYSIS,
        settings: SESSION.lock().unwrap().settings,
        paused: false,
        mode: display::mode(),
        selected_color: 0,
        data: Value::Null,
        note: String::new(),
    };
    let assets = Assets::load()?;
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let window = video
        .window("UnThinkingChess", WIDTH as u32, panel.height() as u32)
        .position_centered()
        .borderless()
        .always_on_top()
        .build()
        .map_err(|e| e.to_string())?;
    let mut canvas = window.into_canvas().build().map_err(|e| e.to_string())?;
    let creator = canvas.texture_creator();
    let mut events = sdl.event_pump()?;
    let mut frame = panel.draw(&assets, None);
    let mut dirty = true;
    let mut drag = None;
    let mut cursor = None;
    loop {
        for event in events.poll_iter() {
            let action = match event {
                Event::Quit { .. } | Event::KeyDown { keycode: Some(Keycode::Escape), .. } => return Ok(()),
                Event::KeyDown { keycode: Some(Keycode::F9), repeat: false, .. } => Action::Pause,
                Event::Window { win_event, .. } => {
                    if win_event == sdl2::event::WindowEvent::Leave {
                        cursor = None;
                    }
                    dirty = true;
                    continue;
                }
                Event::MouseButtonUp { .. } => {
                    drag = None;
                    continue;
                }
                Event::MouseMotion { x, y, mousestate, .. } => {
                    if drag.is_none() && mousestate.left() {
                        if let Some(Action::Play(action @ display::Control::Delay(_))) = frame.hit(x,y) {
                            display::control(action);
                        }
                    }
                    cursor = Some((x, y));
                    if let Some((dx, dy)) = drag {
                        use sdl2::video::WindowPos::Positioned;
                        let (wx, wy) = canvas.window().position();
                        canvas.window_mut().set_position(Positioned(wx + x - dx), Positioned(wy + y - dy));
                    }
                    continue;
                }
                Event::MouseButtonDown { x, y, mouse_btn: MouseButton::Left, .. } => {
                    let Some(action) = frame.hit(x, y) else {
                        if y < 46 {
                            drag = Some((x, y));
                        }
                        continue;
                    };
                    action
                }
                _ => continue,
            };
            dirty = true;
            match action {
                Action::Close => return Ok(()),
                Action::Minimize => canvas.window_mut().minimize(),
                _ => panel.apply(action, &video),
            }
        }
        let data = SESSION.lock().unwrap().snapshot();
        let hover = cursor.and_then(|(x, y)| frame.hit(x, y));
        if dirty || data != panel.data || hover != frame.hover {
            panel.data = data;
            frame = panel.draw(&assets, hover);
            let (w, h) = (frame.image.width(), frame.image.height());
            if canvas.window().size() != (w, h) {
                canvas.window_mut().set_size(w, h).map_err(|e| e.to_string())?;
            }
            let mut texture =
                creator.create_texture_static(PixelFormatEnum::RGBA32, w, h).map_err(|e| e.to_string())?;
            texture.update(None, frame.image.data(), w as usize * 4).map_err(|e| e.to_string())?;
            canvas.copy(&texture, None, None)?;
            canvas.present();
            dirty = false;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn controls_fit_every_tab_and_do_not_overlap() {
        let assets = Assets::load().unwrap();
        let mut panel = Panel {
            tab: 0,
            settings: Settings::default(),
            paused: false,
            mode: 0,
            selected_color: 0,
            data: json!({"status":"Waiting for board"}),
            note: String::new(),
        };
        for live in [false, true] {
            if live {
                panel.data = json!({"my_turn":true, "eval":"+0.62", "eval_pct":68.0, "status":"Live",
                    "site":"Lichess", "engine":"Human 1600", "lines":[
                    {"label":"Ng1→f3","eval":"+0.62","win":68,"pv":"b8c6 f1b5 a7a6"},
                    {"label":"e2→e4","eval":"+0.37","win":57,"pv":"e7e5 g1f3 b8c6"},
                    {"label":"d2→d4","eval":"+0.26","win":53,"pv":"g8f6 c2c4 e7e6"}]});
                panel.settings.pv = true;
            }
            for tab in 0..TABS.len() {
                panel.tab = tab;
                let frame = panel.draw(&assets, None);
                for (i, (action, [x, y, w, h])) in frame.hits.iter().enumerate() {
                    assert!(*x >= 0 && *y >= 0 && x + w <= WIDTH && y + h <= panel.height(), "{action:?}");
                    assert_eq!(frame.hit(x + w / 2, y + h / 2), Some(*action));
                    for (other, [l, t, a, b]) in &frame.hits[..i] {
                        assert!(x + w <= *l || l + a <= *x || y + h <= *t || t + b <= *y, "{action:?} and {other:?}");
                    }
                }
            }
        }
    }
}
