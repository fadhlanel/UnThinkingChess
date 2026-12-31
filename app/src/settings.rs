// Persistent overlay settings stored in %LOCALAPPDATA%\UnChess\settings.tsv.

use std::path::PathBuf;
use crate::ui::UiState;

fn settings_path() -> Option<PathBuf> {
    let local = std::env::var("LOCALAPPDATA").ok()?;
    let dir = PathBuf::from(local).join("UnChess");
    let _ = std::fs::create_dir_all(&dir);
    Some(dir.join("settings.tsv"))
}

pub fn load(s: &mut UiState) {
    let Some(p) = settings_path() else { return; };
    let Ok(txt) = std::fs::read_to_string(p) else { return; };
    s.adaptive = false; // Preserve manual presets from earlier builds.
    for line in txt.lines() {
        let Some((k, v)) = line.split_once('\t') else { continue; };
        match k {
            "adaptive" => s.adaptive = v == "1",
            "arrow_colors" => {
                for (slot, hex) in s.arrow_colors.iter_mut().zip(v.split(',')) {
                    *slot = if hex.len() == 6 { u32::from_str_radix(hex, 16).ok() } else { None };
                }
            }
            "theme_idx" => if let Ok(n) = v.parse() { s.theme_idx = n; },
            "custom_theme" => s.custom_theme_path = v.to_string(),
            "text_pct" => if let Ok(n) = v.parse::<i32>() { s.text_pct = n.clamp(85, 125); },
            "ui_pct" => if let Ok(n) = v.parse::<i32>() { s.ui_pct = n.clamp(80, 130); },
            "tabs_only" => s.supported_tabs_only = v == "1",
            "discord_rpc" => s.discord_rpc = v == "1",
            "hide_shot" => s.hide_shot = v == "1",
            "hide_rec" => s.hide_rec = v == "1",
            "show_opp" => s.show_opp = v == "1",
            "show_arrows" => s.show_arrows = v == "1",
            "show_eval" => s.show_eval = v == "1",
            "show_pv" => s.show_pv = v == "1",
            "best_only" => s.best_only = v == "1",
            "move_class" => s.move_class = v == "1",
            "depth" => if let Ok(n) = v.parse::<i32>() { s.depth = n.clamp(5, 10); },
            "human_elo" => if let Ok(n) = v.parse::<i32>() { s.human_elo = ((n.clamp(200, 2000) + 100) / 200) * 200; },
            "engine" => s.engine_mode = if v == "stockfish" { "stockfish".into() } else { "builtin".into() },
            "stockfish_path" => s.stockfish_path = v.to_string(),
            "hotkey_ui" => if let Ok(n) = v.parse::<u8>() { s.hotkey_ui = n; },
            "hotkey_pause" => if let Ok(n) = v.parse::<u8>() { s.hotkey_pause = n; },
            "hotkey_hide" => if let Ok(n) = v.parse::<u8>() { s.hotkey_hide = n; },
            _ => {}
        }
    }
    if s.engine_mode == "stockfish" { s.human_elo = 0; s.adaptive = false; }
    s.effective_elo = s.human_elo;
}

pub fn save(s: &UiState) {
    let Some(p) = settings_path() else { return; };
    let b = |x: bool| if x { "1" } else { "0" };
    let colors = s.arrow_colors.map(|c| c.map(|v| format!("{v:06X}")).unwrap_or_default()).join(",");
    let out = format!(
        "arrow_colors\t{colors}\ntheme_idx\t{}\ncustom_theme\t{}\ntext_pct\t{}\nui_pct\t{}\ntabs_only\t{}\ndiscord_rpc\t{}\nhide_shot\t{}\nhide_rec\t{}\nshow_opp\t{}\nshow_arrows\t{}\nshow_eval\t{}\nshow_pv\t{}\nbest_only\t{}\nmove_class\t{}\ndepth\t{}\nhuman_elo\t{}\nengine\t{}\nstockfish_path\t{}\nhotkey_ui\t{}\nhotkey_pause\t{}\nhotkey_hide\t{}\n",
        s.theme_idx,
        s.custom_theme_path.replace(['\t', '\r', '\n'], ""),
        s.text_pct,
        s.ui_pct,
        b(s.supported_tabs_only),
        b(s.discord_rpc),
        b(s.hide_shot),
        b(s.hide_rec),
        b(s.show_opp),
        b(s.show_arrows),
        b(s.show_eval),
        b(s.show_pv),
        b(s.best_only),
        b(s.move_class),
        s.depth,
        s.human_elo,
        if s.engine_mode == "stockfish" { "stockfish" } else { "builtin" },
        s.stockfish_path.replace(['\t', '\r', '\n'], ""),
        s.hotkey_ui,
        s.hotkey_pause,
        s.hotkey_hide,
    );
    let _ = std::fs::write(p, format!("{out}adaptive\t{}\n", b(s.adaptive)));
}
