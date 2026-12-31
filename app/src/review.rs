//! One review per observed game, shared by the Windows overlay and both web servers.
use crate::chess::{self, Color, Line, Move, PieceKind, Position};
use crate::engine::Engine;
use crate::openings::{self, Category};
use serde_json::{json, Value};

#[derive(Clone, Default)]
pub struct ClassCounts {
    pub brilliant: u32,
    pub great: u32,
    pub best: u32,
    pub book: u32,
    pub good: u32,
    pub inaccuracy: u32,
    pub mistake: u32,
    pub blunder: u32,
}

fn classify_move(loss: f64, gap: f64, is_top: bool, is_sac: bool, is_mate: bool, best_win: f64, is_book: bool, is_forced: bool) -> (&'static str, &'static str, u32) {
    // Aligned to Chess.com Expected Points Loss (EPL) thresholds
    if is_forced {
        ("best", "\u{2605}", 0x81B64C)
    } else if is_book && loss <= 2.0 {
        ("book", "B", 0xA88865)
    } else if is_sac && (is_top || loss <= 0.5) && best_win < 85.0 && gap >= 10.0 {
        ("brilliant", "!!", 0x1BACA6)
    } else if is_top && ((gap >= 12.0 && best_win < 88.0) || is_mate) {
        ("great", "!", 0x5C8BB0)
    } else if is_top || loss <= 0.5 {
        ("best", "\u{2605}", 0x81B64C)
    } else if loss <= 2.0 {
        ("excellent", "\u{2713}", 0x96BC4B)
    } else if loss <= 5.0 {
        ("good", "\u{2713}", 0x96AF8B)
    } else if loss <= 10.0 {
        ("inaccuracy", "?!", 0xF7C631)
    } else if loss <= 20.0 {
        ("mistake", "?", 0xE6912C)
    } else {
        ("blunder", "??", 0xCA3431)
    }
}

fn is_any_book_move(pb: &Position, mv: Move) -> bool {
    for cat in [Category::Gambit, Category::Defense, Category::Strategy] {
        for idx in 0..20 {
            if openings::lookup(pb, cat, idx) == Some(mv) {
                return true;
            }
        }
    }
    false
}


#[derive(Clone)]
pub struct Grade {
    pub to: u8,
    pub kind: &'static str,
    pub symbol: &'static str,
    pub color: u32,
    #[cfg(windows)]
    pub at: std::time::Instant,
    id: usize,
}

#[derive(Clone, Default)]
pub struct Review {
    pub counts: ClassCounts,
    pub outcome: Option<&'static str>,
    pub badge: Option<Grade>,
    reason: &'static str,
    last: String,
    total: u32,
    loss: f64,
    opponent_total: u32,
    opponent_loss: f64,
}

fn accuracy(total: u32, loss: f64) -> i32 {
    if total == 0 { return 100; }
    let avg = loss / total as f64;
    (103.1668 * (-0.04354 * avg).exp() - 3.1669).round().clamp(0.0, 100.0) as i32
}

impl Review {
    pub fn clear_counts(&mut self) {
        self.counts = ClassCounts::default();
        self.total = 0;
        self.loss = 0.0;
        self.opponent_loss = 0.0;
        self.opponent_total = 0;
        self.badge = None;
        self.last.clear();
    }

    pub fn accuracy(&self) -> i32 {
        accuracy(self.total, self.loss)
    }

    // Weight the player's rating most. Phase in the observed accuracy gap only
    // after three rated moves on each side, capping its impact at 200 points.
    pub fn adaptive_level(&self, fallback: i32, [mine, theirs]: [Option<i32>; 2]) -> i32 {
        let base = mine.unwrap_or(fallback);
        let gap = (theirs.unwrap_or(base) - base).clamp(-600, 600);
        let samples = self.total.min(self.opponent_total).saturating_sub(2).min(8) as i32;
        let diff = self.accuracy() - accuracy(self.opponent_total, self.opponent_loss);
        let adjustment = (diff * 8).clamp(-200, 200) * samples / 8;
        ((base + gap / 4 + adjustment).clamp(200, 2000) + 25) / 50 * 50
    }

    pub fn json(&self) -> Value {
        let c = &self.counts;
        json!({
            "outcome": self.outcome, "reason": self.reason, "last": self.last,
            "badge": self.badge.as_ref().map(|g| json!({
                "id":g.id, "square":chess::sq_name(g.to), "kind":g.kind, "symbol":g.symbol, "color":g.color
            })),
            "accuracy": (self.total > 0).then(|| self.accuracy()), "total": self.total,
            "counts": {
                "brilliant": c.brilliant, "great": c.great, "best": c.best, "book": c.book,
                "good": c.good, "inaccuracy": c.inaccuracy, "mistake": c.mistake, "blunder": c.blunder
            }
        })
    }

    fn record(&mut self, key: &str, loss: f64, mv: &str) {
        let counts = &mut self.counts;
        let counter = match key {
            "brilliant" => &mut counts.brilliant,
            "great" => &mut counts.great,
            "best" => &mut counts.best,
            "book" => &mut counts.book,
            "excellent" | "good" => &mut counts.good,
            "inaccuracy" => &mut counts.inaccuracy,
            "mistake" => &mut counts.mistake,
            _ => &mut counts.blunder,
        };
        *counter += 1;
        self.total += 1;
        self.loss += loss;
        self.last = format!("{mv} · {key}");
    }
}

#[derive(Default)]
pub struct Game {
    id: String,
    player: Option<Color>,
    position: Option<Position>,
    pub lines: Vec<Line>,
    pub review: Review,
}

pub struct Played {
    pub by: Color,
    pub text: String,
    pub grade: Option<(&'static str, &'static str, u32, f64)>,
}

pub struct Change {
    pub reset: bool,
    pub changed: bool,
    pub played: Option<Played>,
}

fn result(pos: &Position, me: Color, reported: &str) -> Option<(&'static str, &'static str)> {
    let winner = |color| if color == me { "win" } else { "loss" };
    let pieces = || pos.sq.iter().flatten();
    for color in [Color::White, Color::Black] {
        if !pieces().any(|p| p.kind == PieceKind::King && p.color == color) { return None; }
    }
    if pos.legal_moves().is_empty() {
        return Some(if pos.in_check(pos.turn) {
            (winner(pos.turn.flip()), "Checkmate")
        } else {
            ("draw", "Stalemate")
        });
    }
    let mut others = pieces().filter(|p| p.kind != PieceKind::King);
    if matches!(others.next().map(|p| p.kind), None | Some(PieceKind::Bishop | PieceKind::Knight))
        && others.next().is_none()
    {
        return Some(("draw", "Insufficient material"));
    }
    match reported {
        "1-0" => Some((winner(Color::White), "White won")),
        "0-1" => Some((winner(Color::Black), "Black won")),
        "1/2-1/2" => Some(("draw", "Draw reported by site")),
        "aborted" => Some(("aborted", "Game aborted")),
        "finished" => Some(("finished", "Result unavailable")),
        _ => None,
    }
}

fn grade(engine: &Engine, pb: &Position, pos: &Position, mv: Move, lines: &[Line])
    -> Option<(&'static str, &'static str, u32, f64)>
{
    let best = lines.first()?;
    let gap = lines.get(1).map_or(0.0, |s| (best.win - s.win).max(0.0));
    let played = lines.iter().find(|l| l.mv == mv);
    let is_top = played.is_some_and(|p| p.rank == 1);
    let after = if let Some(p) = played {
        p.win
    } else if pos.legal_moves().is_empty() {
        if pos.in_check(pos.turn) { 100.0 } else { 50.0 }
    } else {
        100.0 - engine.search(pos, 7, 450).first()?.win
    };
    let loss = (best.win - after).max(0.0);
    let val = |k: PieceKind| match k {
        PieceKind::Pawn => 1, PieceKind::Knight | PieceKind::Bishop => 3,
        PieceKind::Rook => 5, PieceKind::Queen => 9, PieceKind::King => 0,
    };
    let mv_v = pb.sq[mv.from as usize].map(|p| val(p.kind)).unwrap_or(0);
    let cp_v = pb.sq[mv.to as usize].map(|p| val(p.kind)).unwrap_or(0);
    let is_sac = pos.is_attacked(mv.to, pos.turn) && mv_v >= 3 && mv_v > cp_v;
    let is_book = is_any_book_move(pb, mv);
    let is_forced = pb.legal_moves().len() == 1;
    let (key, sym, col) = classify_move(loss, gap, is_top, is_sac, best.mate.is_some(), best.win, is_book, is_forced);
    Some((key, sym, col, loss))
}

impl Game {
    // A board heartbeat or a late site result must never count a move twice.
    pub fn observe(&mut self, pos: &Position, me: Color, id: &str, reported: &str, engine: &Engine) -> Change {
        let different = self.position.as_ref().is_none_or(|p| p.sq != pos.sq);
        let starting_board = different &&
            pos.to_fen().starts_with("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR ");
        let reset = self.id != id || self.player != Some(me) || starting_board;
        if reset {
            *self = Self { id: id.into(), player: Some(me), ..Self::default() };
        }
        let changed = reset || different || self.position.as_ref().is_some_and(|p| p.turn != pos.turn);
        let mut played = None;
        let mut next = pos.clone();
        if different && self.review.outcome.is_none() {
            self.review.badge = None;
            if let Some(pb) = &self.position {
                if let Some(mv) = pb.legal_moves().into_iter().find(|&mv| pb.make_move(mv).sq == pos.sq) {
                    // The browser only supplies placement and turn. Keep the en passant
                    // square for a following capture when we observed the double push.
                    next.ep = pb.make_move(mv).ep;
                    let text = chess::describe_move(pb, mv);
                    let grade = grade(engine, pb, pos, mv, &self.lines);
                    if let Some((key, symbol, color, loss)) = grade {
                        use std::sync::atomic::{AtomicUsize, Ordering};
                        static NEXT: AtomicUsize = AtomicUsize::new(1);
                        self.review.badge = Some(Grade {
                            to: mv.to, kind: key, symbol, color,
                            #[cfg(windows)]
                            at: std::time::Instant::now(),
                            id: NEXT.fetch_add(1, Ordering::Relaxed),
                        });
                        if pb.turn == me {
                            self.review.record(key, loss, &text);
                        } else {
                            self.review.opponent_total += 1;
                            self.review.opponent_loss += loss;
                        }
                    }
                    played = Some(Played { by: pb.turn, text, grade });
                }
            }
        }
        if (changed || !reported.is_empty()) && matches!(self.review.outcome, None | Some("finished")) {
            if let Some((outcome, reason)) = result(&next, me, reported) {
                self.review.outcome = Some(outcome);
                self.review.reason = reason;
            }
        }
        if changed {
            self.position = Some(next);
            self.lines.clear();
        }
        Change { changed, played, reset }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{EngineConfig, EngineKind};
    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w - - 0 1";

    fn engine() -> Engine {
        Engine::new(EngineConfig { kind: EngineKind::Builtin, stockfish_path: None })
    }

    fn top(uci: &str) -> Line {
        Line { mv: Move::from_uci(uci).unwrap(), rank: 1, cp: Some(0), mate: None, win: 50., pv: vec![] }
    }

    #[test]
    fn adaptive_strength_uses_both_ratings_and_observed_accuracy() {
        let mut review = Review::default();
        let ratings = [Some(1200), Some(1600)];
        assert_eq!(review.adaptive_level(1000,[None,None]),1000);
        assert_eq!(review.adaptive_level(1000,ratings),1300);
        review.total = 2;
        review.opponent_total = 2;
        review.loss = 40.;
        assert_eq!(review.adaptive_level(1000,ratings),1300);
        review.total = 10;
        review.opponent_total = 10;
        review.loss = 200.;
        assert_eq!(review.adaptive_level(1000,ratings),1100);
        review.loss = 0.;
        review.opponent_loss = 200.;
        assert_eq!(review.adaptive_level(1000,ratings),1500);
        assert_eq!(review.adaptive_level(1000,[Some(2300),None]),2000);
        review.clear_counts();
        assert_eq!(review.adaptive_level(1000,ratings),1300);
    }

    #[test]
    fn human_candidates_keep_decisive_moves_and_the_original_review_order() {
        let original = vec![top("e2e4"),top("d2d4")];
        let mut displayed = original.clone();
        crate::engine::human_order(&mut displayed,800,0);
        assert_eq!(displayed[0].mv.uci(),"d2d4");
        assert_eq!(original[0].mv.uci(),"e2e4");
        displayed[1].win = 20.;
        crate::engine::human_order(&mut displayed,200,0);
        assert_eq!(displayed[0].mv.uci(),"d2d4");
        displayed[0].mate = Some(2);
        displayed[1].win = 50.;
        crate::engine::human_order(&mut displayed,200,0);
        assert_eq!(displayed[0].mate,Some(2));
    }

    #[test]
    fn brilliant_badge_identifies_the_destination_once_per_move() {
        let mut game = Game::default();
        let e = engine();
        let start = Position::from_fen("4k3/3p4/8/8/8/8/8/3QK3 w - - 0 1").unwrap();
        let mut sacrifice = top("d1d7");
        sacrifice.win = 78.;
        let after = start.make_move(sacrifice.mv);
        game.observe(&start, Color::White, "a", "", &e);
        game.lines = vec![sacrifice, top("d1c2")];
        game.observe(&after, Color::White, "a", "", &e);
        let badge = game.review.json()["badge"].clone();
        assert_eq!(badge["kind"], "brilliant");
        assert_eq!(badge["square"], "d7");
        assert_eq!(badge["symbol"], "!!");
        game.observe(&after, Color::White, "a", "", &e);
        assert_eq!(game.review.json()["badge"],badge);
        game.observe(&after, Color::White, "b", "", &e);
        assert!(game.review.badge.is_none());
    }

    #[test]
    fn outcomes_are_relative_to_the_player() {
        let mate = Position::from_fen("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1").unwrap();
        assert_eq!(result(&mate, Color::White, ""), Some(("win", "Checkmate")));
        assert_eq!(result(&mate, Color::Black, ""), Some(("loss", "Checkmate")));
        let stale = Position::from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").unwrap();
        assert_eq!(result(&stale, Color::Black, ""), Some(("draw", "Stalemate")));
        let kings = Position::from_fen("7k/8/6K1/8/8/8/8/8 w - - 0 1").unwrap();
        assert_eq!(result(&kings, Color::White, ""), Some(("draw", "Insufficient material")));
        let live = Position::from_fen(START).unwrap();
        assert_eq!(result(&live, Color::White, ""), None);
        assert_eq!(result(&live, Color::Black, "0-1").unwrap().0, "win");
        assert_eq!(result(&live, Color::Black, "1-0").unwrap().0, "loss");
        assert_eq!(result(&live, Color::White, "1/2-1/2").unwrap().0, "draw");
    }

    #[test]
    fn only_player_moves_count_and_a_late_result_survives_polling() {
        let mut game = Game::default();
        let e = engine();
        let start = Position::from_fen(START).unwrap();
        let a = start.make_move(top("e2e4").mv);
        let b = a.make_move(top("e7e5").mv);
        let me = Color::White;
        game.observe(&start, me, "1", "", &e);
        assert_eq!(game.review.json()["accuracy"], Value::Null);
        game.lines = vec![top("e2e4")];
        game.observe(&a, me, "1", "", &e);
        game.observe(&a, me, "1", "", &e);
        game.lines = vec![top("e7e5")];
        game.observe(&b, me, "1", "", &e);
        assert_eq!(game.review.json()["badge"]["square"],"e5");
        game.observe(&b, me, "1", "0-1", &e);
        game.observe(&b, me, "1", "", &e);
        assert_eq!(game.review.outcome, Some("loss"));
        assert_eq!(game.review.total, 1);
        assert_eq!(game.review.accuracy(), 100);
        assert_eq!(game.review.json()["counts"].as_object().unwrap().values()
            .map(|v| v.as_u64().unwrap()).sum::<u64>(), 1);
        assert!(game.observe(&start, me, "1", "", &e).reset);
        assert_eq!(game.review.total, 0);
        assert_eq!(game.review.outcome, None);
        game.observe(&a, me, "1", "1-0", &e);
        assert!(game.observe(&a, me, "2", "", &e).reset);
        assert_eq!(game.review.outcome, None);
    }

    #[test]
    fn en_passant_counts_even_if_the_browser_omits_the_target() {
        let mut game = Game::default();
        let e = engine();
        let me = Color::White;
        let before = Position::from_fen("7k/3p4/8/4P3/8/8/8/K7 b - - 0 1").unwrap();
        let pushed = Position::from_fen("7k/8/8/3pP3/8/8/8/K7 w - - 0 1").unwrap();
        let captured = Position::from_fen("7k/8/3P4/8/8/8/8/K7 b - - 0 1").unwrap();
        game.observe(&before, me, "1", "", &e);
        game.observe(&pushed, me, "1", "", &e);
        game.lines = vec![top("e5d6")];
        game.observe(&captured, me, "1", "", &e);
        assert_eq!(game.review.total, 1);
    }

    #[test]
    fn mating_move_is_included_in_the_final_review() {
        let mut game = Game::default();
        let e = engine();
        let pos = Position::from_fen("7k/5Q2/6K1/8/8/8/8/8 w - - 0 1").unwrap();
        let mv = top("f7g7");
        game.observe(&pos, Color::White, "board", "", &e);
        let after = pos.make_move(mv.mv);
        game.lines = vec![mv];
        game.observe(&after, Color::White, "board", "", &e);
        assert_eq!(game.review.total, 1);
        assert_eq!(game.review.outcome, Some("win"));
    }
}
