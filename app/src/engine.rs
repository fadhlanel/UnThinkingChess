use std::io::{BufRead, BufReader, Write};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::process::{ChildStdin, ChildStdout, Command, Stdio};
use crate::chess::{win_from_cp, Line, Move, Position};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EngineKind { Builtin, Stockfish }

pub struct EngineConfig { pub kind: EngineKind, pub stockfish_path: Option<String> }

pub struct Engine { config: EngineConfig }

impl Engine {
    pub fn new(config: EngineConfig) -> Self { Self { config } }
    pub fn search(&self, pos: &Position, depth: i32, ms: u64) -> Vec<Line> {
        let result = search_with_path(self.config.kind, self.config.stockfish_path.as_deref(), pos, depth, ms, 3);
        match self.config.kind {
            EngineKind::Builtin => crate::chess::search_multipv(pos, depth, ms, 3),
            EngineKind::Stockfish => result.unwrap_or_default(),
        }
    }
}

impl EngineKind {
    pub fn parse(s: &str) -> Self { if s.eq_ignore_ascii_case("stockfish") { Self::Stockfish } else { Self::Builtin } }
}

fn send_cmd(s: &str, input: &mut ChildStdin) -> bool {
    writeln!(input, "{s}").is_ok() && input.flush().is_ok()
}

fn read_stockfish_lines(input: &mut ChildStdin, out: &mut BufReader<ChildStdout>, pos: &Position, depth: i32, ms: u64, multipv: usize) -> Option<Vec<Line>> {
    if !send_cmd("uci", input) { return None; }
    let mut line = String::new();
    loop {
        line.clear();
        let n = out.read_line(&mut line).ok()?;
        if n == 0 { return None; }
        if line.trim() == "uciok" { break; }
    }
    if !send_cmd(&format!("setoption name MultiPV value {}", multipv.max(1)), input) { return None; }
    if !send_cmd(&format!("position fen {}", pos.to_fen()), input) { return None; }
    if !send_cmd(&format!("go depth {} movetime {}", depth.max(1), ms.max(1)), input) { return None; }
    let mut found: Vec<(i32, i32, Option<i32>, Vec<Move>)> = Vec::new();
    loop {
        line.clear();
        let n = out.read_line(&mut line).ok()?;
        if n == 0 { break; }
        let t: Vec<&str> = line.split_whitespace().collect();
        if t.first() == Some(&"info") && t.contains(&"score") && t.contains(&"pv") {
            let multi = t.iter().position(|x| *x == "multipv").and_then(|i| t.get(i + 1)?.parse().ok()).unwrap_or(1);
            let is_bound = t.contains(&"lowerbound") || t.contains(&"upperbound");
            if is_bound && found.iter().any(|x| x.0 == multi) { continue; }
            let Some(si) = t.iter().position(|x| *x == "score") else { continue; };
            let Some(&score_kind) = t.get(si + 1) else { continue; };
            let Some(raw) = t.get(si + 2).and_then(|s| s.parse::<i32>().ok()) else { continue; };
            let (mate, score) = match score_kind {
                "mate" => (Some(raw), if raw > 0 { 30_000 } else { -30_000 }),
                "cp" => (None, raw),
                _ => continue,
            };
            let Some(pi) = t.iter().position(|x| *x == "pv") else { continue; };
            let pv: Vec<Move> = t[pi + 1..].iter().filter_map(|m| Move::from_uci(m)).collect();
            if pv.is_empty() { continue; }
            if let Some(slot) = found.iter_mut().find(|x| x.0 == multi) {
                *slot = (multi, score, mate, pv);
            } else {
                found.push((multi, score, mate, pv));
            }
        }
        if t.first() == Some(&"bestmove") { break; }
    }
    if found.is_empty() { return None; }
    found.sort_by_key(|x| x.0);
    let lines: Vec<Line> = found
        .into_iter()
        .filter_map(|(_, score, mate, pv)| {
            let mv = *pv.first()?;
            Some(Line {
                rank: 0,
                mv,
                cp: if mate.is_none() { Some(score) } else { None },
                mate,
                win: mate.map(|m| if m > 0 { 100.0 } else { 0.0 }).unwrap_or_else(|| win_from_cp(score)),
                pv,
            })
        })
        .enumerate()
        .map(|(i, mut l)| { l.rank = (i + 1) as i32; l })
        .collect();
    if lines.is_empty() { None } else { Some(lines) }
}

fn search_with_path(kind: EngineKind, path: Option<&str>, pos: &Position, depth: i32, ms: u64, multipv: usize) -> Option<Vec<Line>> {
    if kind != EngineKind::Stockfish { return None; }
    let exe = path.map(std::ffi::OsString::from).or_else(|| std::env::var_os("STOCKFISH")).unwrap_or_else(|| "stockfish".into());
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let result = match (child.stdin.take(), child.stdout.take()) {
        (Some(mut input), Some(stdout)) => {
            let mut out = BufReader::new(stdout);
            let res = read_stockfish_lines(&mut input, &mut out, pos, depth, ms, multipv);
            let _ = send_cmd("quit", &mut input);
            drop(input);
            res
        }
        _ => None,
    };
    if result.is_none() {
        let _ = child.kill();
    }
    let _ = child.wait();
    result
}

// Zero selects the external UCI engine.
pub fn next_level(level: i32) -> i32 {
    if level >= 2000 { 0 } else { (level / 200 + 1) * 200 }
}

pub fn limits(level: i32, depth: i32) -> (i32, u64) {
    match level {
        0 => (depth, 450),
        _ => ((level / 200 + 1).min(depth), 60 + level as u64 / 5),
    }
}

#[test]
fn level_cycle() {
    let mut level = 0;
    for expected in (200..=2000).step_by(200) {
        level = next_level(level);
        assert_eq!(level, expected);
    }
    assert_eq!(next_level(level), 0);
}

pub fn label(level: i32) -> String {
    if level == 0 { "Stockfish".into() } else { format!("Human {level}") }
}
