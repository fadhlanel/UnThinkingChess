use crate::{chess, display, engine, theme};
use serde_json::{json, Value};
use std::io::Read;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use tiny_http::{Method, Response, Server};

mod draw;
mod panel;

#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    level: i32,
    adaptive: bool,
    classification: bool,
    depth: i32,
    theme: usize,
    arrows: bool,
    opponent: bool,
    best_only: bool,
    eval: bool,
    pv: bool,
    colors: [Option<u32>; 3],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            level: 1600,
            adaptive: true,
            classification: true,
            depth: 8,
            theme: 0,
            arrows: true,
            opponent: false,
            best_only: false,
            eval: true,
            pv: false,
            colors: [None; 3],
        }
    }
}

impl Settings {
    fn path() -> Option<PathBuf> {
        let root = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))?;
        Some(root.join("unthinkingchess/settings.json"))
    }

    fn load() -> Self {
        let mut settings: Self = Self::path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        if !engine::LEVELS.contains(&settings.level) {
            settings.level = 1600;
        }
        if settings.level == 0 {
            settings.adaptive = false;
        }
        settings.depth = settings.depth.clamp(5, 10);
        settings.theme %= theme::THEMES.len();
        settings
    }

    fn save(&self) -> std::io::Result<()> {
        if let Some(path) = Self::path() {
            std::fs::create_dir_all(path.parent().unwrap())?;
            std::fs::write(path, serde_json::to_vec(self)?)?;
        }
        Ok(())
    }

    fn palette(&self, my_turn: bool) -> [u32; 3] {
        theme::arrow_palette(self.theme, "", self.colors, my_turn)
    }
}

#[derive(Clone, PartialEq)]
struct Board {
    fen: String,
    black: bool,
    site: String,
    game_id: String,
    report: crate::review::Report,
}

#[derive(Clone, PartialEq)]
struct Search {
    board: Board,
    level: i32,
    depth: i32,
    reset: u64,
    adaptive: bool,
}

#[derive(Default)]
struct Session {
    settings: Settings,
    paused: bool,
    reset: u64,
    board: Option<(Board, Instant)>,
    players: Value,
    result: Option<(Search, Value)>,
}

static SESSION: LazyLock<Mutex<Session>> = LazyLock::new(|| Mutex::new(Session::default()));

impl Session {
    fn search(&self) -> Option<Search> {
        let (board, seen) = self.board.as_ref()?;
        if self.paused || seen.elapsed() >= Duration::from_secs(12) {
            return None;
        }
        Some(Search {
            board: board.clone(),
            level: self.settings.level,
            depth: self.settings.depth,
            reset: self.reset,
            adaptive: self.settings.adaptive,
        })
    }

    // Never attach a previous search to a new position, player or game.
    fn snapshot(&self) -> Value {
        let search = self.search();
        let mut data = match &self.result {
            Some((key, data)) if search.as_ref() == Some(key) => data.clone(),
            Some((key, data))
                if search.is_none()
                    && !self.paused
                    && key.reset == self.reset
                    && data["review"]["outcome"].is_string() =>
            {
                data.clone()
            }
            _ if self.paused => json!({"status":"Paused"}),
            _ if search.is_some() => json!({"status":"Analysing position…"}),
            _ => json!({"status":"Waiting for board"}),
        };
        data["tab_active"] = json!(search.is_some());
        if search.is_some() || data["review"]["outcome"].is_string() {
            data["players"] = self.players.clone();
        }
        if !data["fen"].is_string() {
            if let Some(job) = &search {
                data["fen"] = json!(job.board.fen);
                data["my_color"] = json!(if job.board.black { "Black" } else { "White" });
            }
        }
        let level = data["level"].as_i64().map_or(self.settings.level, |v| v as i32);
        data["engine"] =
            json!(if self.settings.adaptive { format!("Human Auto {level}") } else { engine::label(level) });
        data["autoplay"] = json!(display::autoplay());
        data["arrow_colors"] = json!(self.settings.colors);
        data
    }

    fn sync(&mut self, msg: &Value, mode: usize) -> Value {
        match msg["kind"].as_str() {
            Some("tab_hidden" | "dom_diag") => { self.board = None; display::reader(msg, false); }
            Some("dom_sync") => {
                self.board =
                    msg["fen"].as_str().filter(|fen| !fen.is_empty() && msg["coachBlocked"] != true).map(|fen| {
                        (
                            Board {
                                fen: fen.to_owned(),
                                black: msg["myColor"] == "b",
                                site: msg["site"].as_str().unwrap_or_default().to_owned(),
                                game_id: msg["gameId"].as_str().unwrap_or_default().to_owned(),
                                report: crate::review::Report::read(msg),
                            },
                            Instant::now(),
                        )
                    });
                self.players = if self.board.is_some() { display::players(msg) } else { Value::Null };
                let data = self.snapshot();
                let mut arrows = Vec::new();
                let my_turn = data["my_turn"] == true;
                if mode == 0
                    && self.settings.arrows
                    && data["tab_active"] == true
                    && (my_turn || self.settings.opponent)
                    && data["review"]["outcome"].is_null()
                {
                    let colors = self.settings.palette(my_turn);
                    let limit = if self.settings.best_only { 1 } else { 3 };
                    if let Some(rows) = data["lines"].as_array() {
                        for (row, color) in rows.iter().zip(colors).take(limit) {
                            arrows.push(json!({"uci":row["mv"], "color":color}));
                        }
                    }
                }
                let badge = if mode == 0 && data["tab_active"] == true && self.settings.classification {
                    &data["review"]["badge"]
                } else {
                    &Value::Null
                };
                let play = if self.paused { json!("paused") }
                    else if data["review"]["outcome"].is_string() { json!("ended") }
                    else if my_turn { data["play"].clone() } else { Value::Null };
                let control = display::reader(msg, !self.paused && play != "ended");
                return json!({"overlay": arrows, "badge":badge, "play":play, "control":control});
            }
            _ => {}
        }
        json!({})
    }
}

fn state() -> String {
    SESSION.lock().unwrap().snapshot().to_string()
}

fn receive(server: Server) {
    for mut req in server.incoming_requests() {
        let body = match (req.method().clone(), req.url().to_owned().as_str()) {
            (Method::Post, "/unchess-local/dom") => {
                let msg: Value = serde_json::from_reader(req.as_reader().take(65536)).unwrap_or_default();
                SESSION.lock().unwrap().sync(&msg, display::mode()).to_string()
            }
            (Method::Get, "/unchess-local/status") => state(),
            (Method::Get, "/unchess-local/theme") => {
                theme::to_json(&theme::get(SESSION.lock().unwrap().settings.theme), 100, 100, "")
            }
            (Method::Get, "/unchess-local/mods") => r#"{"mods":[]}"#.into(),
            _ => {
                let _ = req.respond(Response::empty(404));
                continue;
            }
        };
        let _ = req.respond(
            Response::from_string(body)
                .with_header(tiny_http::Header::from_bytes("Content-Type", "application/json").unwrap()),
        );
    }
}

fn analyze() {
    let mut previous = None;
    let mut game = crate::review::Game::default();
    let mut reset = 0;
    loop {
        std::thread::sleep(Duration::from_millis(80));
        let next = SESSION.lock().unwrap().search();
        if next == previous {
            continue;
        }
        previous = next.clone();
        let Some(search) = next else {
            continue;
        };
        if search.reset != reset {
            game.review.clear_counts();
            reset = search.reset;
        }
        let board = &search.board;
        let Some(pos) = chess::Position::from_fen(&board.fen) else {
            continue;
        };
        let level = search.level;
        let me = if board.black { chess::Color::Black } else { chess::Color::White };
        let kind = if level == 0 { engine::EngineKind::Stockfish } else { engine::EngineKind::Builtin };
        let mut engine = engine::Engine::new(engine::EngineConfig { kind, stockfish_path: None });
        engine.time_cap = board.report.play_ms;
        game.observe(&pos, me, &format!("{}/{}", board.site, board.game_id), &board.report, &engine);
        let pos = game.position().clone();
        let level = game.review.configure_auto(level, search.adaptive.then_some(board.report.ratings));
        let desired = if pos.turn == me { game.review.desired_loss() } else { None };
        let (depth, ms) = engine::limits(level, search.depth);
        let finished = game.review.outcome.is_some();
        let lines = if finished { Vec::new() } else { engine.candidates(&pos, depth, ms, desired.is_some()) };
        let mut candidates = lines.clone();
        if search.adaptive && pos.turn == me {
            engine::human_order(&mut candidates, level, game.choice_seed(), desired);
            candidates.truncate(3);
        }
        let rows: Vec<_> = candidates
            .iter()
            .map(|l| {
                json!({
                    "mv": l.mv.uci(), "label": chess::describe_move(&pos, l.mv),
                    "eval": chess::format_eval(l.cp, l.mate), "win": l.win.round() as i32,
                    "pv": l.pv.iter().skip(1).take(3).map(|m| m.uci()).collect::<Vec<_>>().join(" ")
                })
            })
            .collect();
        let summary = game.review.summary();
        let status = if !summary.is_empty() {
            summary.as_str()
        } else if !rows.is_empty() {
            "Live"
        } else if level == 0 {
            "Stockfish unavailable"
        } else {
            "No legal moves"
        };
        let win = lines.first().map_or(50.0, |l| l.win);
        let mut data = json!({
            "review":game.review.json(), "level":level, "status":status, "fen":pos.to_fen(),
            "site":board.site, "my_turn":pos.turn == me, "my_color":if board.black { "Black" } else { "White" },
            "eval_pct":if pos.turn == chess::Color::White { win } else { 100.0-win },
            "best_move":rows.first().map(|r| &r["mv"]), "eval":rows.first().map(|r| &r["eval"]),
            "lines":rows
        });
        if board.report.play_ms.is_some() && pos.turn == me && !finished {
            data["play"] = json!(engine::play_choices(&pos, &candidates));
        }
        SESSION.lock().unwrap().result = Some((search, data));
        // The extra review pass must not delay the live arrows.
        game.lines = if engine.time_cap.is_none() && desired.is_none() && !lines.is_empty() && depth < 7 {
            engine.search(&pos, 7, 450)
        } else { lines };
    }
}

pub fn run() -> Result<(), String> {
    SESSION.lock().unwrap().settings = Settings::load();
    let server = Server::http("127.0.0.1:47821").map_err(|e| e.to_string())?;
    std::thread::spawn(move || receive(server));
    std::thread::spawn(analyze);
    panel::run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> (Session, Value) {
        let mut session = Session::default();
        let msg = json!({"kind":"dom_sync", "fen":"8/8/8/8/8/8/4P3/4K2k w - - 0 1",
            "gameId":"one", "myColor":"w", "site":"Lichess"});
        assert_eq!(session.sync(&msg, 0)["overlay"], json!([]));
        session.result = Some((
            session.search().unwrap(),
            json!({
                "my_turn":true, "lines":[{"mv":"e2e4"},{"mv":"e2e3"},{"mv":"e1d1"}]
            }),
        ));
        (session, msg)
    }

    #[test]
    fn auto_play_requires_the_same_active_search() {
        let (mut session, mut msg) = game();
        msg["playMs"] = json!(60);
        assert!(session.sync(&msg, 0)["play"].is_null());
        let moves = json!(["e2e4", "e2e3", "e1d1"]);
        session.result = Some((session.search().unwrap(), json!({"my_turn":true, "play":moves})));
        session.settings.best_only = true;
        for mode in 0..=2 {
            assert_eq!(session.sync(&msg, mode)["play"], moves);
        }
        session.paused = true;
        assert_eq!(session.sync(&msg, 0)["play"], "paused");
        session.paused = false;
        msg["gameId"] = json!("different");
        assert!(session.sync(&msg, 0)["play"].is_null());
    }

    #[test]
    fn only_matching_live_positions_get_arrows() {
        let (mut session, msg) = game();
        assert_eq!(session.sync(&msg, 0)["overlay"].as_array().unwrap().len(), 3);
        for (key, val) in [
            ("gameId", "two"),
            ("myColor", "b"),
            ("site", "Chess.com"),
            ("fen", "8/8/8/8/4P3/8/8/4K2k b - - 0 1"),
            ("gameResult", "1-0"),
        ] {
            let mut changed = msg.clone();
            changed[key] = json!(val);
            assert_eq!(session.sync(&changed, 0)["overlay"], json!([]));
        }
        session.sync(&msg, 0);
        session.board.as_mut().unwrap().1 -= Duration::from_secs(13);
        assert_eq!(session.snapshot()["tab_active"], false);
        for kind in ["tab_hidden", "dom_diag"] {
            session.sync(&msg, 0);
            session.sync(&json!({"kind":kind}), 0);
            assert!(session.search().is_none());
        }
        let mut blocked = msg.clone();
        blocked["coachBlocked"] = json!(true);
        assert_eq!(session.sync(&blocked, 0)["overlay"], json!([]));
        assert!(session.search().is_none());
    }

    #[test]
    fn clock_ticks_do_not_repeat_search_and_badges_only_reach_overlay() {
        let (mut session, mut msg) = game();
        let badge = json!({"square":"e4", "kind":"brilliant", "symbol":"!!", "color":0x1BACA6, "id":3});
        session.result.as_mut().unwrap().1["review"] = json!({"badge":badge});
        for clock in ["5:00", "4:59"] {
            msg["players"] = json!({"you":{"name":"棋手","clock":clock}});
            assert_eq!(session.sync(&msg, 0)["badge"], badge);
            assert_eq!(session.snapshot()["players"]["you"]["clock"], clock);
        }
        assert_eq!(session.snapshot()["players"]["you"]["name"], "棋手");
        for mode in [1, 2] {
            assert!(session.sync(&msg, mode)["badge"].is_null());
            assert_eq!(session.snapshot()["review"]["badge"], badge);
        }
        session.settings.classification = false;
        assert!(session.sync(&msg, 0)["badge"].is_null());
    }

    #[test]
    fn arrows_follow_turn_mode_settings_and_outcome() {
        let (mut session, msg) = game();
        for mode in [1, 2] {
            assert_eq!(session.sync(&msg, mode)["overlay"], json!([]));
            assert!(session.snapshot()["lines"].is_array());
        }
        session.settings.best_only = true;
        session.settings.colors[0] = Some(0x12ABCD);
        let best = json!([{"uci":"e2e4","color":0x12ABCD}]);
        assert_eq!(session.sync(&msg, 0)["overlay"], best);
        session.paused = true;
        assert_eq!(session.sync(&msg, 0)["overlay"], json!([]));
        session.paused = false;
        session.settings.arrows = false;
        assert_eq!(session.sync(&msg, 0)["overlay"], json!([]));
        session.settings.arrows = true;
        session.result.as_mut().unwrap().1["my_turn"] = json!(false);
        assert_eq!(session.sync(&msg, 0)["overlay"], json!([]));
        session.settings.opponent = true;
        assert_eq!(session.sync(&msg, 0)["overlay"], best);
        session.result.as_mut().unwrap().1["review"] = json!({"outcome":"draw"});
        assert_eq!(session.sync(&msg, 0)["overlay"], json!([]));
    }
}
