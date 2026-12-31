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
    opponent_best: u32,
    pub target: Option<i32>,
    delta: [Option<i32>; 2],
    pub notice: &'static str,
}

// Clock ticks alone must not trigger another engine search.
#[derive(Clone, Default, PartialEq)]
pub struct Report {
    pub play_ms: Option<u64>,
    score: String,
    reason: &'static str,
    clock_inferred: bool,
    clocks_live: bool,
    pub ratings: [Option<i32>; 2],
    delta: [Option<i32>; 2],
}

impl Report {
    pub fn read(msg: &Value) -> Self {
        Self {
            play_ms: msg["playMs"].as_u64().filter(|ms| (50..=450).contains(ms)),
            score: msg["gameResult"].as_str().unwrap_or_default().to_owned(),
            reason: match msg["gameReason"].as_str() {
                Some("timeout") => "Time expired",
                Some("abandoned") => "Game abandoned",
                Some("repetition") => "Repetition",
                Some("resignation") => "Resignation",
                Some("zero") => "Clock at zero",
                _ => "",
            },
            clock_inferred: msg["clockInferred"] == true && msg["gameReason"] == "timeout",
            clocks_live: ["you", "opponent"].iter().all(|side| msg["players"][*side]["clock"]
                .as_str().is_some_and(|s| s.bytes().any(|b| matches!(b, b'1'..=b'9')))),
            ratings: crate::engine::ratings(&msg["players"]),
            delta: ["you", "opponent"].map(|side| msg["players"][side]["delta"]
                .as_i64().filter(|v| (-1000..=1000).contains(v)).map(|v| v as i32)),
        }
    }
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
        self.opponent_best = 0;
        self.target = None;
        self.badge = None;
        self.last.clear();
    }

    pub fn accuracy(&self) -> i32 {
        accuracy(self.total, self.loss)
    }

    pub fn player_accuracy(&self) -> Option<i32> {
        (self.total > 0).then(|| self.accuracy())
    }

    pub fn opponent_accuracy(&self) -> Option<i32> {
        (self.opponent_total > 0).then(|| accuracy(self.opponent_total, self.opponent_loss))
    }

    pub fn configure_auto(&mut self, fallback: i32, ratings: Option<[Option<i32>; 2]>) -> i32 {
        self.target = None;
        let Some([mine, theirs]) = ratings else { return fallback };
        let base = mine.unwrap_or(fallback);
        let opponent = theirs.unwrap_or(base);
        let gap = opponent - base;
        // Start one step above a stronger opponent. Round the lower bound
        // up so feedback cannot pull the search below their rating.
        let mut level = if gap > 0 { opponent + gap.min(50) } else { base + gap.max(-600) / 4 };
        if self.total.min(self.opponent_total) >= 3 {
            let opp = accuracy(self.opponent_total, self.opponent_loss);
            // Aim a third of the way from the opponent's accuracy to 100.
            let bonus = ((base - 1200) / 400).clamp(-2, 2) + (gap.abs() / 150).min(2);
            let target = (opp + (100 - opp + 1) / 3 + bonus).clamp(45, 97);
            self.target = Some(target);
            level += ((target - self.accuracy()) * 10).clamp(-300, 300);
        }
        if gap > 0 {
            level = level.max((opponent + 49) / 50 * 50);
        }
        (level.clamp(200, 2000) + 25) / 50 * 50
    }

    // Invert accuracy() to budget expected points lost per move. Correct a
    // running gap gradually instead of trying to offset it in a single move.
    pub fn desired_loss(&self) -> Option<f64> {
        let target = self.target? as f64;
        let average = -((target + 3.1669) / 103.1668).ln() / 0.04354;
        let observed = self.loss / self.total as f64;
        Some((average + (average - observed) * 1.5).clamp(0., 16.))
    }

    pub fn summary(&self) -> String {
        let label = match self.outcome {
            Some("win") => "Won", Some("loss") => "Lost", Some("draw") => "Draw",
            Some("aborted") => return "Game aborted".into(),
            Some(_) => "Game over", None => return self.notice.into(),
        };
        let elo = self.delta[0].map_or(String::new(), |v| format!(" · Elo {v:+}"));
        format!("{label} · {}{elo} · {} best", self.reason, self.counts.best)
    }

    pub fn json(&self) -> Value {
        let c = &self.counts;
        json!({
            "outcome": self.outcome, "reason": self.reason, "last": self.last,
            "badge": self.badge.as_ref().map(|g| json!({
                "id":g.id, "square":chess::sq_name(g.to), "kind":g.kind, "symbol":g.symbol, "color":g.color
            })),
            "accuracy": self.player_accuracy(), "total": self.total,
            "opponent_accuracy": self.opponent_accuracy(), "opponent_total": self.opponent_total,
            "opponent_best": self.opponent_best, "target": self.target, "notice": self.notice,
            "elo_delta": {"you": self.delta[0], "opponent": self.delta[1]},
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
    history: Vec<Position>,
    repetitions: usize,
    last_score: String,
    inferred_timeout: bool,
    initial_ratings: [Option<i32>; 2],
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
    pub fn choice_seed(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut seed = std::collections::hash_map::DefaultHasher::new();
        (&self.id, self.position().hash(), self.history.len()).hash(&mut seed);
        seed.finish()
    }

    pub fn position(&self) -> &Position {
        self.history.last().expect("position after observe")
    }

    // A board heartbeat or a late site result must never count a move twice.
    pub fn observe(&mut self, pos: &Position, me: Color, id: &str, report: &Report, engine: &Engine) -> Change {
        let previous = self.history.last();
        let different = previous.is_none_or(|p| p.sq != pos.sq);
        // A restored clock, new move or official result supersedes a local flag.
        if self.inferred_timeout && !report.clock_inferred
            && (different || report.clocks_live || !report.score.is_empty()) {
            self.review.outcome = None;
            self.review.reason = "";
            self.review.delta = [None, None];
            self.last_score.clear();
            self.inferred_timeout = false;
        }
        let played_move = previous.filter(|_| different && self.review.outcome.is_none())
            .and_then(|p| p.legal_moves().into_iter().find(|&mv| p.make_move(mv).sq == pos.sq));
        // Returning both knights to their home squares is a legal repetition.
        let reset = self.id != id || self.player != Some(me) || (different && played_move.is_none()
            && pos.to_fen().starts_with("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR "));
        if reset {
            *self = Self { id: id.into(), player: Some(me), ..Self::default() };
        }
        // A legal transition establishes the next turn even when the clock
        // still highlights the previous player or disappears at game end.
        let changed = reset || different || (self.history.len() == 1 && self.position().turn != pos.turn);
        let mut played = None;
        let mut next = pos.clone();
        if different && self.review.outcome.is_none() {
            self.review.badge = None;
            if let Some(pb) = self.history.last() {
                if let Some(mv) = played_move {
                    next = pb.make_move(mv);
                    let text = chess::describe_move(pb, mv);
                    let grade = grade(engine, pb, &next, mv, &self.lines);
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
                            self.review.opponent_best += u32::from(key == "best");
                        }
                    }
                    played = Some(Played { by: pb.turn, text, grade });
                }
            }
        }
        if changed {
            if !different && !reset {
                // A delayed turn correction is not a move.
                next = self.history.pop().unwrap();
                next.turn = pos.turn;
            } else if played.is_none() {
                // A skipped position or replay seek breaks the observed sequence.
                self.history.clear();
            }
            // An en passant target distinguishes positions only for a legal capture.
            if let Some(ep) = next.ep {
                if !next.legal_moves().iter().any(|m| m.to == ep && m.from % 8 != ep % 8
                    && next.sq[m.from as usize].is_some_and(|p| p.kind == PieceKind::Pawn)) {
                    next.ep = None;
                }
            }
            self.repetitions = 1 + self.history.iter().filter(|p| **p == next).count();
            self.history.push(next);
            self.lines.clear();
        }
        self.update_result(me, report, changed);
        Change { changed, played, reset }
    }

    fn update_result(&mut self, me: Color, report: &Report, changed: bool) {
        // A draw placeholder may persist after the abort dialog closes.
        if self.review.outcome == Some("aborted") { return; }
        if report.score == "aborted" {
            self.review.outcome = Some("aborted");
            self.review.reason = "Game aborted";
            self.review.notice = "";
            self.review.delta = [None, None];
            return;
        }
        let repeated = self.repetitions >= 3;
        let automatic = self.repetitions >= 5 || (repeated && self.id.starts_with("Chess.com/"));
        let score = if report.clock_inferred && (self.review.outcome.is_some() || automatic) {
            ""
        } else {
            report.score.as_str()
        };
        let site_final = matches!(score, "1-0" | "0-1" | "1/2-1/2");
        let new_score = !score.is_empty() && score != self.last_score;
        if (changed && self.review.outcome.is_none()) || (new_score && (site_final || self.review.outcome.is_none())) {
            score.clone_into(&mut self.last_score);
            let outcome = if automatic && !site_final {
                Some(("draw", "Repetition"))
            } else {
                result(self.position(), me, score)
            };
            if let Some((outcome, reason)) = outcome {
                let keep_reason = self.review.outcome == Some("finished")
                    && matches!(self.review.reason, "Game abandoned" | "Resignation" | "Time expired")
                    && matches!(outcome, "win" | "loss");
                if !keep_reason { self.review.reason = reason; }
                self.review.outcome = Some(outcome);
                if report.clock_inferred && matches!(reason, "White won" | "Black won") {
                    self.inferred_timeout = true;
                    self.review.reason = "Time expired (clock)";
                }
            }
        }
        // A result header may arrive before its subtitle or rating changes.
        if !report.clock_inferred && matches!(self.review.reason,
            "White won" | "Black won" | "Draw reported by site" | "Result unavailable" | "Time expired") {
            if matches!(report.reason, "Game abandoned" | "Resignation" | "Time expired") {
                self.review.reason = report.reason;
            } else if self.review.outcome == Some("draw") && (repeated || report.reason == "Repetition") {
                self.review.reason = "Repetition";
            }
        }
        self.review.notice = if self.review.outcome.is_some() { "" }
            else if matches!(report.reason, "Clock at zero" | "Time expired") { "Clock at zero · awaiting result" }
            else if repeated { "Threefold repetition · draw claim available" }
            else { "" };
        for (i, rating) in report.ratings.iter().copied().enumerate() {
            if self.review.outcome.is_none() {
                self.initial_ratings[i] = self.initial_ratings[i].or(rating);
            } else {
                // A signed change from the site takes precedence. The same rating
                // after the game can also mean it has not been updated yet.
                if let Some(delta) = report.delta[i] {
                    self.review.delta[i] = Some(delta);
                    self.initial_ratings[i] = None;
                } else if let Some((start, end)) = self.initial_ratings[i].zip(rating) {
                    let difference = end - start;
                    if difference != 0 && difference.abs() <= 1000 {
                        self.review.delta[i] = Some(difference);
                    }
                }
            }
        }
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
        assert_eq!(review.configure_auto(1000,Some([None,None])),1000);
        assert_eq!(review.configure_auto(1000,Some(ratings)),1650);
        review.total = 2;
        review.opponent_total = 2;
        review.loss = 40.;
        assert_eq!(review.configure_auto(1000,Some(ratings)),1650);
        assert_eq!(review.desired_loss(), None);
        review.total = 10;
        review.opponent_total = 10;
        review.loss = 200.;
        assert!(review.configure_auto(1000,Some(ratings)) > 1650);
        assert_eq!(review.desired_loss(), Some(0.));
        review.loss = 0.;
        review.opponent_loss = 200.;
        assert_eq!(review.configure_auto(1000,Some(ratings)),1600);
        assert!(review.desired_loss().unwrap() > 8.);
        assert_eq!(review.configure_auto(1000,Some([Some(2300),None])),2000);
        review.clear_counts();
        assert_eq!(review.configure_auto(1000,Some(ratings)),1650);
        let stronger = Some([Some(1700),Some(1880)]);
        assert_eq!(review.configure_auto(1000,stronger),1950);
        review.total = 3;
        review.opponent_total = 3;
        review.opponent_loss = 45.6;
        assert_eq!(review.configure_auto(1000,stronger),1900);
        assert_eq!(review.target,Some(69));
        review.loss = 60.;
        assert_eq!(review.configure_auto(1000,stronger),2000);
        assert_eq!(review.configure_auto(1000,Some([Some(1700), Some(2160)])),2000);
    }

    #[test]
    fn calibrated_choices_track_a_50_percent_opponent_without_editing_scores() {
        let mut r = Review { total:3, opponent_total:3, opponent_loss:45.6, ..Review::default() };
        let ratings = Some([Some(1200),Some(1200)]);
        assert_eq!(r.opponent_accuracy(), Some(50));
        let mut lines = Vec::new();
        for i in 0..=23 {
            let mut l = top("e2e4");
            l.win -= i as f64;
            l.rank += i;
            lines.push(l);
        }
        for n in 0..36u64 {
            let level = r.configure_auto(1200, ratings);
            assert_eq!(r.target, Some(67));
            let mut choices = lines.clone();
            let seed = n.wrapping_mul(0x9e3779b97f4a7c15);
            let before = r.accuracy();
            crate::engine::human_order(&mut choices, level, seed, r.desired_loss());
            assert_eq!(before, r.accuracy());
            let loss = lines[0].win - choices[0].win;
            assert!(loss <= 19.);
            r.record("good", loss, "e4");
        }
        assert!((65..=70).contains(&r.accuracy()), "{}", r.accuracy());
        r.configure_auto(1200, Some([Some(1600),Some(1200)]));
        assert!(r.target.unwrap() > 67);
        r.configure_auto(1200, Some([Some(1200),Some(1600)]));
        assert!((68..=70).contains(&r.target.unwrap()));
        assert_eq!(r.configure_auto(800,None),800);
        assert_eq!(r.target,None);
    }

    #[test]
    fn repeated_positions_count_once_and_do_not_restart_the_game() {
        let e = engine();
        for (site, cycles) in [("Chess.com/1",2),("Lichess/1",4)] {
            let mut g = Game::default();
            let mut p = Position::from_fen(START).unwrap();
            let me = Color::White;
            let report = Report::default();
            g.observe(&p,me,site,&report,&e);
            for n in 1..=cycles {
                for uci in ["g1f3","g8f6","f3g1","f6g8"] {
                    let line = top(uci);
                    p = p.make_move(line.mv);
                    g.lines = vec![line];
                    assert!(!g.observe(&p,me,site,&report,&e).reset);
                    assert!(!g.observe(&p,me,site,&report,&e).changed);
                }
                assert_eq!(g.repetitions,n+1);
                assert_eq!(g.review.total as usize,2*n);
                if n < cycles { assert_eq!(g.review.outcome,None); }
                if n == 2 && cycles == 4 { assert!(g.review.notice.contains("claim")); }
            }
            assert_eq!(g.review.outcome,Some("draw"));
            assert_eq!(g.review.reason,"Repetition");
            assert!(g.observe(&p,me,"new",&report,&e).reset);
            assert_eq!(g.repetitions,1);
        }
    }

    #[test]
    fn returning_a_rook_does_not_restore_castling_or_count_as_a_repeat() {
        let mut g = Game::default();
        let e = engine();
        let mut p = Position::from_fen("4k1n1/8/8/8/8/8/8/4K2R w K - 0 1").unwrap();
        g.observe(&p,Color::White,"a",&Report::default(),&e);
        for uci in ["h1h2","g8f6","h2h1","f6g8"] {
            p = p.make_move(top(uci).mv);
            let inferred = Position::from_fen(&p.to_fen()).unwrap();
            g.observe(&inferred,Color::White,"a",&Report::default(),&e);
        }
        assert_eq!(g.position().castling,0);
        assert_eq!(g.repetitions,1);
    }

    #[test]
    fn timeout_from_clock_can_be_corrected_by_the_site() {
        let mut g = Game::default();
        let e = engine();
        let p = Position::from_fen("2R5/3P2k1/5p2/5p2/8/2K2P2/8/3r4 w - - 0 1").unwrap();
        let mut msg = json!({"gameReason":"timeout","gameResult":"0-1","clockInferred":true,
            "players":{"you":{"clock":"0:00"},"opponent":{"clock":"0:10.0"}}});
        let flag = Report::read(&msg);
        g.observe(&p,Color::White,"a",&flag,&e);
        assert_eq!(g.review.outcome,Some("loss"));
        assert!(g.inferred_timeout);
        let live = Report::read(&json!({"players":{"you":{"clock":"0:01"},"opponent":{"clock":"0:10.0"}}}));
        g.observe(&p,Color::White,"a",&live,&e);
        assert_eq!(g.review.outcome,None);
        g.observe(&p,Color::White,"a",&flag,&e);
        msg["clockInferred"] = json!(false);
        g.observe(&p,Color::White,"a",&Report::read(&msg),&e);
        assert_eq!(g.review.outcome,Some("loss"));
        assert_eq!(g.review.reason,"Time expired");
        assert!(!g.inferred_timeout);
        g.observe(&p,Color::White,"a",&live,&e);
        assert_eq!(g.review.outcome,Some("loss"));
        g.observe(&p,Color::Black,"b",&flag,&e);
        assert_eq!(g.review.outcome,Some("win"));
        msg["gameResult"] = json!("1/2-1/2");
        g.observe(&p,Color::Black,"b",&Report::read(&msg),&e);
        g.observe(&p,Color::Black,"b",&flag,&e);
        assert_eq!(g.review.outcome,Some("draw"));
    }

    #[test]
    fn abandonment_preserves_the_score_and_both_signed_changes() {
        let mut g = Game::default();
        let e = engine();
        let p = Position::from_fen(START).unwrap();
        let mut msg = json!({"gameReason":"abandoned","gameResult":"finished"});
        g.observe(&p,Color::Black,"a",&Report::read(&msg),&e);
        assert_eq!(g.review.reason,"Game abandoned");
        assert_eq!(g.review.outcome,Some("finished"));
        msg = json!({"gameResult":"0-1","players":{
            "you":{"rating":1700,"delta":12},"opponent":{"rating":1678,"delta":-8}}});
        g.observe(&p,Color::Black,"a",&Report::read(&msg),&e);
        g.observe(&p,Color::Black,"a",&Report::default(),&e);
        assert_eq!(g.review.outcome,Some("win"));
        assert_eq!(g.review.reason,"Game abandoned");
        assert_eq!(g.review.json()["elo_delta"],json!({"you":12,"opponent":-8}));
        assert!(g.review.summary().contains("Elo +12"));
        msg["gameReason"] = json!("resignation");
        g.observe(&p,Color::White,"b",&Report::read(&msg),&e);
        assert_eq!(g.review.outcome,Some("loss"));
        assert_eq!(g.review.reason,"Resignation");
        msg["gameResult"] = json!("1/2-1/2");
        let draw = Report::read(&msg);
        g.observe(&p,Color::Black,"c",&draw,&e);
        assert_eq!(g.review.outcome,Some("draw"));
        g.observe(&p,Color::Black,"c",&Report::read(&json!({"gameResult":"aborted"})),&e);
        g.observe(&p,Color::Black,"c",&draw,&e);
        assert_eq!(g.review.outcome,Some("aborted"));
        assert_eq!(g.review.delta,[None,None]);
        g.observe(&p,Color::Black,"d",&Report::default(),&e);
        assert_eq!(g.review.outcome,None);
    }

    #[test]
    fn clock_and_late_rating_changes_are_scoped_to_the_game() {
        let e = engine();
        let mut g = Game::default();
        let p = Position::from_fen(START).unwrap();
        let me = Color::Black;
        let mut msg = json!({"players":{"you":{"rating":1200},"opponent":{"rating":1300}},
            "gameReason":"zero"});
        g.observe(&p,me,"a",&Report::read(&msg),&e);
        assert_eq!(g.review.outcome,None);
        assert!(g.review.notice.contains("awaiting"));
        msg["gameResult"] = json!("0-1");
        g.observe(&p,me,"a",&Report::read(&msg),&e);
        assert_eq!(g.review.outcome,Some("win"));
        assert_eq!(g.review.delta,[None,None]);
        msg["gameReason"] = json!("timeout");
        msg["players"]["you"]["rating"] = json!(1210);
        msg["players"]["opponent"]["delta"] = json!(-9);
        g.observe(&p,me,"a",&Report::read(&msg),&e);
        assert_eq!(g.review.delta,[Some(10),Some(-9)]);
        assert_eq!(g.review.reason,"Time expired");
        g.observe(&p,me,"a",&Report::default(),&e);
        assert!(g.review.summary().contains("Elo +10"));
        g.observe(&p,me,"b",&Report::default(),&e);
        assert_eq!(g.review.delta,[None,None]);
        msg["gameResult"] = json!("1/2-1/2");
        g.observe(&p,me,"b",&Report::read(&msg),&e);
        assert_eq!(g.review.outcome,Some("draw"));
        assert_eq!(g.review.reason,"Time expired");
    }

    #[test]
    fn auto_play_keeps_three_distinct_legal_candidates_in_display_order() {
        let pos = Position::from_fen(START).unwrap();
        let lines = ["e2e5", "d2d4", "d2d4", "e2e4", "g1f3", "c2c4"].map(top);
        assert_eq!(crate::engine::play_choices(&pos, &lines), ["d2d4", "e2e4", "g1f3"]);
        let black = pos.make_move(lines[1].mv);
        assert!(crate::engine::play_choices(&black, &lines).is_empty());
        assert_eq!(Report::read(&json!({"playMs":60})).play_ms,Some(60));
        assert_eq!(Report::read(&json!({"playMs":0})).play_ms,None);
    }

    #[test]
    fn human_candidates_keep_decisive_moves_and_the_original_review_order() {
        let original = vec![top("e2e4"),top("d2d4")];
        let mut displayed = original.clone();
        crate::engine::human_order(&mut displayed,800,0,None);
        assert_eq!(displayed[0].mv.uci(),"d2d4");
        assert_eq!(original[0].mv.uci(),"e2e4");
        displayed[1].win = 20.;
        crate::engine::human_order(&mut displayed,200,0,None);
        assert_eq!(displayed[0].mv.uci(),"d2d4");
        displayed[0].mate = Some(2);
        displayed[1].win = 50.;
        crate::engine::human_order(&mut displayed,200,0,None);
        assert_eq!(displayed[0].mate,Some(2));
        crate::engine::human_order(&mut displayed,200,u64::MAX,Some(16.));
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
        game.observe(&start, Color::White, "a", &Report::default(), &e);
        game.lines = vec![sacrifice, top("d1c2")];
        game.observe(&after, Color::White, "a", &Report::default(), &e);
        let badge = game.review.json()["badge"].clone();
        assert_eq!(badge["kind"], "brilliant");
        assert_eq!(badge["square"], "d7");
        assert_eq!(badge["symbol"], "!!");
        game.observe(&after, Color::White, "a", &Report::default(), &e);
        assert_eq!(game.review.json()["badge"],badge);
        game.observe(&after, Color::White, "b", &Report::default(), &e);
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
        game.observe(&start, me, "1", &Report::default(), &e);
        assert_eq!(game.review.json()["accuracy"], Value::Null);
        game.lines = vec![top("e2e4")];
        game.observe(&a, me, "1", &Report::default(), &e);
        game.observe(&a, me, "1", &Report::default(), &e);
        game.lines = vec![top("e7e5")];
        game.observe(&b, me, "1", &Report::default(), &e);
        assert_eq!(game.review.json()["badge"]["square"],"e5");
        game.observe(&b, me, "1", &Report::read(&json!({"gameResult":"0-1"})), &e);
        game.observe(&b, me, "1", &Report::default(), &e);
        assert_eq!(game.review.outcome, Some("loss"));
        assert_eq!(game.review.total, 1);
        assert_eq!(game.review.accuracy(), 100);
        assert_eq!(game.review.json()["opponent_accuracy"],100);
        assert_eq!(game.review.json()["counts"].as_object().unwrap().values()
            .map(|v| v.as_u64().unwrap()).sum::<u64>(), 1);
        assert!(game.observe(&start, me, "1", &Report::default(), &e).reset);
        assert_eq!(game.review.total, 0);
        assert_eq!(game.review.outcome, None);
        game.observe(&a, me, "1", &Report::read(&json!({"gameResult":"1-0"})), &e);
        assert!(game.observe(&a, me, "2", &Report::default(), &e).reset);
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
        game.observe(&before, me, "1", &Report::default(), &e);
        game.observe(&pushed, me, "1", &Report::default(), &e);
        game.lines = vec![top("e5d6")];
        game.observe(&captured, me, "1", &Report::default(), &e);
        assert_eq!(game.review.total, 1);
    }

    #[test]
    fn mating_move_is_included_in_the_final_review() {
        let mut game = Game::default();
        let e = engine();
        let pos = Position::from_fen("7k/5Q2/6K1/8/8/8/8/8 w - - 0 1").unwrap();
        let mv = top("f7g7");
        game.observe(&pos, Color::White, "board", &Report::default(), &e);
        let after = pos.make_move(mv.mv);
        game.lines = vec![mv];
        game.observe(&after, Color::White, "board", &Report::default(), &e);
        assert_eq!(game.review.total, 1);
        assert_eq!(game.review.outcome, Some("win"));
    }
}
