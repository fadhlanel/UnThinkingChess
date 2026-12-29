use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use crate::chess::{Line, Move, Position, win_from_cp};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EngineKind { Builtin, Stockfish }

pub struct EngineConfig { pub kind: EngineKind, pub stockfish_path: Option<String>, pub depth: i32, pub ms: u64 }

pub struct Engine { config: EngineConfig }

impl Engine {
    pub fn new(config: EngineConfig) -> Self { Self { config } }
    pub fn search(&self, pos: &Position, depth: i32, ms: u64) -> Vec<Line> {
        let kind = self.config.kind;
        let result = search_with_path(kind, self.config.stockfish_path.as_deref(), pos, depth.max(self.config.depth), ms.max(self.config.ms), 3);
        result.unwrap_or_else(|| crate::chess::search_multipv(pos, depth, ms, 3))
    }
}

impl EngineKind {
    pub fn parse(s: &str) -> Self { if s.eq_ignore_ascii_case("stockfish") { Self::Stockfish } else { Self::Builtin } }
    pub fn as_str(self) -> &'static str { match self { Self::Builtin => "builtin", Self::Stockfish => "stockfish" } }
}

pub fn search(kind: EngineKind, pos: &Position, depth: i32, ms: u64, multipv: usize) -> Option<Vec<Line>> {
    search_with_path(kind, None, pos, depth, ms, multipv)
}

fn search_with_path(kind: EngineKind, path: Option<&str>, pos: &Position, depth: i32, ms: u64, multipv: usize) -> Option<Vec<Line>> {
    if kind != EngineKind::Stockfish { return None; }
    let exe = path.map(Into::into).or_else(|| std::env::var_os("STOCKFISH")).unwrap_or_else(|| "stockfish".into());
    let mut child = Command::new(exe).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut input = child.stdin.take()?;
    let stdout = child.stdout.take()?;
    let mut out = BufReader::new(stdout);
    let send = |s: &str, input: &mut std::process::ChildStdin| -> bool { writeln!(input, "{s}").is_ok() && input.flush().is_ok() };
    if !send("uci", &mut input) { return None; }
    let mut line = String::new();
    loop { line.clear(); let n = out.read_line(&mut line).ok()?; if n == 0 { return None; } if line.trim() == "uciok" { break; } }
    if !send(&format!("setoption name MultiPV value {}", multipv.max(1)), &mut input) { return None; }
    if !send(&format!("position fen {}", pos.to_fen()), &mut input) { return None; }
    if !send(&format!("go depth {} movetime {}", depth.max(1), ms.max(1)), &mut input) { return None; }
    let mut found: Vec<(i32, i32, Option<i32>, Vec<Move>)> = Vec::new();
    loop {
        line.clear(); let n = out.read_line(&mut line).ok()?; if n == 0 { break; }
        let t: Vec<&str> = line.split_whitespace().collect();
        if t.first() == Some(&"info") && t.contains(&"score") && t.contains(&"pv") {
            let multi = t.iter().position(|x| *x == "multipv").and_then(|i| t.get(i+1)?.parse().ok()).unwrap_or(1);
            let si = t.iter().position(|x| *x == "score")?;
            let score_kind = *t.get(si+1)?; let raw: i32 = t.get(si+2)?.parse().ok()?;
            let (cp, mate, score) = if score_kind == "mate" { (None, Some(raw), if raw > 0 { 30000 } else { -30000 }) } else { (Some(raw), None, raw) };
            let pi = t.iter().position(|x| *x == "pv")?;
            let pv = t[pi+1..].iter().filter_map(|m| Move::from_uci(m)).collect();
            if let Some(slot) = found.iter_mut().find(|x| x.0 == multi) { *slot = (multi, score, mate, pv); } else { found.push((multi, score, mate, pv)); }
        }
        if t.first() == Some(&"bestmove") { break; }
    }
    let _ = send("quit", &mut input); let _ = child.wait();
    if found.is_empty() { return None; }
    found.sort_by_key(|x| x.0);
    Some(found.into_iter().filter_map(|(_, score, mate, pv)| { let mv = *pv.first()?; Some(Line { rank: 0, mv, cp: if mate.is_none() { Some(score) } else { None }, mate, win: mate.map(|m| if m > 0 { 100.0 } else { 0.0 }).unwrap_or_else(|| win_from_cp(score)), pv }) }).collect())
}
