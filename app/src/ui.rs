use std::ffi::c_void;
use std::ptr::null_mut;

use crate::mods::{ModFilter, ModItem};
use crate::openings::{self, Category};
use crate::updater::CURRENT_VERSION;
use crate::win::*;

pub const PANEL_W: f32 = 316.0;
pub const HEAD_H: f32 = 44.0;
pub const TABS_H: f32 = 38.0;
pub const CTRL_H: f32 = 64.0;
pub const FAB_SZ: f32 = 42.0;

// 100% solid opaque default palette constants (zero transparency, zero cyan)
const C_CARD: u32 = 0xFF191919;
const C_BORDER: u32 = 0xFF383838;
const C_DIV: u32 = 0xFF292929;
const C_BTN: u32 = 0xFF242424;
const C_BTN_HOV: u32 = 0xFF363636;
const C_TRACK: u32 = 0xFF424242;

const C_ACCENT: u32 = 0xFFECECEC;
const C_ACCENT_HI: u32 = 0xFFFFFFFF;
const C_SLATE: u32 = 0xFF989795;
const C_RED: u32 = 0xFFBDBDBD;
const C_ORANGE: u32 = 0xFFDADADA;
const C_BLUE: u32 = 0xFFCBCBCB;
const C_YELLOW: u32 = 0xFFD3D3D3;
const C_BOOK: u32 = 0xFFAFAFAF;
const C_TEAL: u32 = 0xFFFFFFFF; // Brilliant move badge only

const C_TEXT_W: u32 = 0xFFFFFFFF;
const C_TEXT_P: u32 = 0xFFF6F6F6;
const C_TEXT_S: u32 = 0xFFDADADA;
const C_TEXT_M: u32 = 0xFFAAAAAA;

const C_ON_G_BG: u32 = 0xFF313131;
const C_ON_G_BD: u32 = 0xFFECECEC;
const C_ON_O_BG: u32 = 0xFF252525;
const C_ON_O_BD: u32 = 0xFFDADADA;
const C_ON_R_BG: u32 = 0xFF2C2C2C;
const C_ON_R_BD: u32 = 0xFFBDBDBD;

#[derive(Clone, Default)]
pub struct Arrow {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub width: f64,
    pub opacity: f64,
}

#[derive(Clone, Default)]
pub struct Row {
    pub rank: i32,
    pub uci: String,
    pub mv: String,
    pub eval: String,
    pub pct: String,
    pub pv: String,
    pub best: bool,
}

#[derive(Clone, Default)]
pub struct Badge {
    pub active: bool,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub color: u32,
    pub symbol: String,
}

#[derive(Clone)]
pub struct UiState {
    pub visible: bool,
    pub fab_visible: bool,
    pub enabled: bool,
    pub show_opp: bool,
    pub show_arrows: bool,
    pub hide_shot: bool,
    pub hide_rec: bool,
    pub move_class: bool,
    pub best_only: bool,
    pub show_pv: bool,
    pub show_eval: bool,
    pub depth: i32,
    pub human_elo: i32,
    pub adaptive: bool,
    pub effective_elo: i32,
    pub players: serde_json::Value,
    pub engine_mode: String,
    pub stockfish_path: String,
    pub hotkey_ui: u8,
    pub hotkey_pause: u8,
    pub hotkey_hide: u8,
    pub bind_pending: usize,
    pub book_cat: Category,
    pub book_idx: usize,
    pub picker_open: bool,
    pub active_tab: u8, // 0=Home, 1=Chess, 2=Cheats, 3=Auto-Play, 4=Mods, 5=Settings
    pub mod_filter: ModFilter,
    pub mod_cfg_idx: Option<usize>, // Some(idx) opens Minecraft Mod Menu-style config screen
    pub mods: Vec<ModItem>,
    pub theme_idx: usize,
    pub arrow_colors: [Option<u32>; 3],
    pub custom_theme_path: String,
    pub text_pct: i32,
    pub ui_pct: i32,
    pub supported_tabs_only: bool,
    pub my_turn: bool,
    pub review: crate::review::Review,
    pub eval_white_pct: f64,
    pub panel_x: f64,
    pub panel_y: f64,
    pub fab_x: f64,
    pub fab_y: f64,
    pub site: String,
    pub my_color: String,
    pub phase: String,
    pub material: String,
    pub fen: String,
    pub head_eval: String,
    pub subtitle: String,
    pub status: String,
    pub note: String,
    pub opp_notify: String,
    pub update_status: String,
    pub update: crate::updater::UpdateState,
    pub update_channel: crate::updater::UpdateChannel,
    pub discord_rpc: bool,
    pub rows: Vec<Row>,
    pub arrows: Vec<Arrow>,
    pub badge: Badge,
    pub rev: u64,
}

impl UiState {
    pub fn arrow_palette(&self, my_turn: bool) -> [u32; 3] {
        crate::theme::arrow_palette(self.theme_idx, &self.custom_theme_path, self.arrow_colors, my_turn)
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            visible: true,
            fab_visible: true,
            enabled: true,
            show_opp: false,
            show_arrows: true,
            hide_shot: true,
            hide_rec: true,
            move_class: true,
            best_only: false,
            show_pv: false, // PV disabled by default
            show_eval: true,
            depth: 7,
            human_elo: 1600,
            adaptive: true,
            effective_elo: 1600,
            players: serde_json::Value::Null,
            engine_mode: "builtin".into(),
            stockfish_path: String::new(),
            hotkey_ui: 0x77,
            hotkey_pause: 0x78,
            hotkey_hide: 0x79,
            bind_pending: usize::MAX,
            book_cat: Category::Auto,
            book_idx: 0,
            picker_open: false,
            active_tab: 2,
            mod_filter: ModFilter::All,
            mod_cfg_idx: None,
            mods: crate::mods::default_mods(),
            theme_idx: 0,
            arrow_colors: [None; 3],
            custom_theme_path: String::new(),
            text_pct: 100,
            ui_pct: 100,
            supported_tabs_only: true,
            my_turn: true,
            review: crate::review::Review::default(),
            eval_white_pct: 50.0,
            panel_x: 80.0,
            panel_y: 80.0,
            fab_x: 20.0,
            fab_y: 120.0,
            site: String::new(),
            my_color: "White".into(),
            phase: "Opening".into(),
            material: "Even".into(),
            fen: String::new(),
            head_eval: String::new(),
            subtitle: "BEST MOVES".into(),
            status: "Waiting for supported board\u{2026}".into(),
            note: String::new(),
            opp_notify: String::new(),
            update_status: format!("v{CURRENT_VERSION} \u{00B7} releases"),
            update: crate::updater::UpdateState::Idle,
            update_channel: crate::updater::UpdateChannel::Releases,
            discord_rpc: true,
            rows: Vec::new(),
            arrows: Vec::new(),
            badge: Badge::default(),
            rev: 1,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    None,
    Kill,
    Close,
    Tab(u8),
    HeroToggle,
    DiscordRpcToggle,
    CheckUpdate,
    UpdateChannelToggle,
    Website,
    MoveClassToggle,
    ResetStats,
    OppToggle,
    ArrowsToggle,
    HideShot,
    HideRec,
    Play(crate::display::Control),
    BestOnly,
    Pv,
    EvalBar,
    Depth,
    Level(i32),
    Adaptive,
    PickerBtn,
    CopyFen,
    PkAuto,
    PkGambit,
    PkDefense,
    PkStrategy,
    PkItem(usize),
    ModFilterAll,
    ModFilterChess,
    ModFilterLichess,
    ModFilterDuolingo,
    ModAdd,
    ModToggle(usize),
    ModConfig(usize),
    ModDelete(usize),
    // Mod Config screen controls
    CfgBack,
    CfgPrimary,
    CfgSliderMinus,
    CfgSliderPlus,
    CfgBool1,
    CfgBool2,
    CfgReset,
    CfgDone,
    // Settings tab controls
    SetTheme(usize),
    SetThemeCustom,
    SetTextMinus,
    SetTextPlus,
    SetUiMinus,
    SetUiPlus,
    SetTabsOnly,
    SetHotkeyUi,
    SetHotkeyPause,
    SetHotkeyHide,
    SetDisplay(usize),
    SetStockfishPath,
    SetArrowColor(usize),
    ResetArrowColors,
    SetReset,
}

pub struct HitBoxes {
    pub kill: RectF,
    pub close: RectF,
    pub tabs: [RectF; 6],
    pub hero: RectF,
    pub discord_rpc: RectF,
    pub check_update: RectF,
    pub update_channel: RectF,
    pub website: RectF,
    pub move_class: RectF,
    pub reset_stats: RectF,
    pub opp: RectF,
    pub arrows: RectF,
    pub shot: RectF,
    pub rec: RectF,
    pub best: RectF,
    pub pv: RectF,
    pub eval: RectF,
    pub depth: RectF,
    pub fen: RectF,
    pub levels: [RectF; 11],
    pub play: [RectF; 9],
    pub adaptive: RectF,
    pub picker: RectF,
    pub pk_auto: RectF,
    pub pk_gambit: RectF,
    pub pk_defense: RectF,
    pub pk_strategy: RectF,
    pub pk_items: [RectF; 20],
    pub mod_filters: [RectF; 4],
    pub mod_add: RectF,
    pub mod_rows: Vec<(usize, RectF, RectF, RectF)>,
    pub cfg_back: RectF,
    pub cfg_primary: RectF,
    pub cfg_minus: RectF,
    pub cfg_plus: RectF,
    pub cfg_b1: RectF,
    pub cfg_b2: RectF,
    pub cfg_reset: RectF,
    pub cfg_done: RectF,
    pub set_themes: [RectF; 6],
    pub set_custom: RectF,
    pub set_text_m: RectF,
    pub set_text_p: RectF,
    pub set_ui_m: RectF,
    pub set_ui_p: RectF,
    pub set_tabs_only: RectF,
    pub set_hotkey_ui: RectF,
    pub set_hotkey_pause: RectF,
    pub set_hotkey_hide: RectF,
    pub set_display: [RectF; 3],
    pub set_sf_path: RectF,
    pub arrow_colors: [RectF; 3],
    pub reset_colors: RectF,
    pub set_reset: RectF,
}

pub fn filtered_mod_indices(s: &UiState) -> Vec<usize> {
    s.mods
        .iter()
        .enumerate()
        .filter(|(_, m)| s.mod_filter.matches(&m.sites))
        .map(|(i, _)| i)
        .collect()
}

pub fn panel_height_css(s: &UiState) -> f32 {
    let mut h = HEAD_H + TABS_H;
    if s.active_tab == 0 {
        return h + 228.0;
    }
    if s.active_tab == 1 {
        return h + 198.0;
    }
    if s.active_tab == 3 { return h + 272.; }
    if s.active_tab == 4 {
        if s.mod_cfg_idx.is_some() {
            return h + 240.0;
        }
        let count = filtered_mod_indices(s).len().min(6);
        let body_h = if count == 0 { 44.0 } else { count as f32 * 48.0 };
        return h + 38.0 + body_h + 46.0;
    }
    if s.active_tab == 5 {
        return h + 460.0;
    }
    if s.picker_open {
        return h + 32.0 + 26.0 + 10.0 * 23.0 + 14.0;
    }
    h += CTRL_H + 10.0;
    if !s.opp_notify.is_empty() && s.enabled { h += 28.0; }
    if !s.enabled || s.rows.is_empty() {
        h += 42.0;
    } else {
        h += 22.0;
        for r in &s.rows {
            h += if s.show_pv && !r.pv.is_empty() { 46.0 } else { 32.0 };
        }
        h += 10.0;
    }
    h += 161.0;
    if !s.note.is_empty() { h += 22.0; }
    h
}

pub fn compute_hits(s: &UiState, fw: f32, sc: f32, fh: f32) -> HitBoxes {
    let head_h = HEAD_H * sc;
    let tabs_h = TABS_H * sc;
    let pad = 11.0 * sc;
    let ibtn = 24.0 * sc;
    let close = RectF { x: fw - ibtn - 7.0 * sc, y: (head_h - ibtn) / 2.0, width: ibtn, height: ibtn };
    let kill = RectF { x: close.x - ibtn - 3.0 * sc, y: (head_h - ibtn) / 2.0, width: ibtn, height: ibtn };
    let tw = fw / 6.0;
    let tabs = std::array::from_fn(|i| RectF { x: tw * i as f32, y: head_h, width: tw, height: tabs_h });
    let body_top = head_h + tabs_h;
    let hero = RectF { x: pad, y: body_top + 12.0 * sc, width: fw - pad * 2.0, height: 38.0 * sc };
    let discord_rpc = RectF { x: pad, y: body_top + 118.0 * sc, width: fw - pad * 2.0, height: 28.0 * sc };
    let ch_sz = 30.0 * sc;
    let check_update = RectF { x: pad, y: body_top + 154.0 * sc, width: fw - pad * 2.0 - ch_sz * 2.0 - 10.0 * sc, height: ch_sz };
    let update_channel = RectF { x: check_update.x + check_update.width + 5.0 * sc, y: body_top + 154.0 * sc, width: ch_sz, height: ch_sz };
    let website = RectF { x: update_channel.x + ch_sz + 5.0 * sc, y: body_top + 154.0 * sc, width: ch_sz, height: ch_sz };

    let move_class = RectF { x: pad, y: body_top + 12.0 * sc, width: fw - pad * 2.0, height: 30.0 * sc };
    let reset_stats = RectF { x: pad, y: body_top + 158.0 * sc, width: fw - pad * 2.0, height: 28.0 * sc };

    let gap_x = 6.0 * sc;
    let btn_w = (fw - pad * 2.0 - gap_x) / 2.0;
    let btn_h = 25.0 * sc;
    let top_y = body_top + 7.0 * sc;
    let bot_y = top_y + btn_h + 6.0 * sc;

    let foot_h = (if !s.note.is_empty() { 181.0 } else { 159.0 }) * sc;
    let foot_y = fh - foot_h;
    let pill_y = foot_y + 8.0 * sc;
    let pill_h = 22.0 * sc;
    let p_gap = 4.0 * sc;
    let pw = (fw - pad * 2.0 - p_gap * 4.0) / 5.0;
    let pill_y2 = pill_y + pill_h + 5.0 * sc;
    let level_w = (fw - 2.0 * pad - 4.0 * p_gap) / 5.0;
    let levels = std::array::from_fn(|i| RectF {
        x: pad + (i % 5) as f32 * (level_w + p_gap),
        y: pill_y2 + (25.0 + (i / 5) as f32 * 29.0) * sc,
        width: if i == 10 { fw - 2.0 * pad } else { level_w },
        height: 25.0 * sc,
    });

    let cw = (fw - pad * 2.0 - 8.0 * sc) / 3.0;
    let pk_gambit = RectF { x: pad, y: body_top + 6.0 * sc, width: cw, height: 22.0 * sc };
    let pk_defense = RectF { x: pad + cw + 4.0 * sc, y: body_top + 6.0 * sc, width: cw, height: 22.0 * sc };
    let pk_strategy = RectF { x: pad + (cw + 4.0 * sc) * 2.0, y: body_top + 6.0 * sc, width: cw, height: 22.0 * sc };
    let pk_auto = RectF { x: pad, y: body_top + 32.0 * sc, width: fw - pad * 2.0, height: 21.0 * sc };
    let mut pk_items = [RectF { x: 0.0, y: 0.0, width: 0.0, height: 0.0 }; 20];
    let iw = (fw - pad * 2.0 - 5.0 * sc) / 2.0;
    for i in 0..20 {
        let col = (i % 2) as f32;
        let row = (i / 2) as f32;
        pk_items[i] = RectF { x: pad + col * (iw + 5.0 * sc), y: body_top + 58.0 * sc + row * 23.0 * sc, width: iw, height: 20.0 * sc };
    }

    let fw_m = (fw - pad * 2.0 - 3.0 * 4.0 * sc) / 4.0;
    let mod_filters = [
        RectF { x: pad, y: body_top + 7.0 * sc, width: fw_m, height: 21.0 * sc },
        RectF { x: pad + (fw_m + 4.0 * sc), y: body_top + 7.0 * sc, width: fw_m, height: 21.0 * sc },
        RectF { x: pad + (fw_m + 4.0 * sc) * 2.0, y: body_top + 7.0 * sc, width: fw_m, height: 21.0 * sc },
        RectF { x: pad + (fw_m + 4.0 * sc) * 3.0, y: body_top + 7.0 * sc, width: fw_m, height: 21.0 * sc },
    ];
    let mut mod_rows = Vec::new();
    let mut my = body_top + 34.0 * sc;
    for idx in filtered_mod_indices(s).into_iter().take(6) {
        let del_r = RectF { x: fw - pad - 24.0 * sc, y: my + 10.0 * sc, width: 20.0 * sc, height: 20.0 * sc };
        let cfg_r = RectF { x: del_r.x - 23.0 * sc, y: my + 10.0 * sc, width: 20.0 * sc, height: 20.0 * sc };
        let tog_r = RectF { x: cfg_r.x - 34.0 * sc, y: my + 11.0 * sc, width: 30.0 * sc, height: 18.0 * sc };
        mod_rows.push((idx, tog_r, cfg_r, del_r));
        my += 48.0 * sc;
    }
    let add_sz = 28.0 * sc;
    let mod_add = RectF { x: (fw - add_sz) / 2.0, y: fh - add_sz - 10.0 * sc, width: add_sz, height: add_sz };

    // Mod Config screen (Mod Menu / Cloth Config style)
    let cfg_back = RectF { x: pad, y: body_top + 8.0 * sc, width: 26.0 * sc, height: 22.0 * sc };
    let cfg_primary = RectF { x: fw - pad - 96.0 * sc, y: body_top + 44.0 * sc, width: 88.0 * sc, height: 22.0 * sc };
    let cfg_plus = RectF { x: fw - pad - 28.0 * sc, y: body_top + 82.0 * sc, width: 20.0 * sc, height: 20.0 * sc };
    let cfg_minus = RectF { x: fw - pad - 110.0 * sc, y: body_top + 82.0 * sc, width: 20.0 * sc, height: 20.0 * sc };
    let cfg_b1 = RectF { x: fw - pad - 42.0 * sc, y: body_top + 122.0 * sc, width: 34.0 * sc, height: 18.0 * sc };
    let cfg_b2 = RectF { x: fw - pad - 42.0 * sc, y: body_top + 158.0 * sc, width: 34.0 * sc, height: 18.0 * sc };
    let cfw = (fw - pad * 2.0 - 6.0 * sc) / 2.0;
    let cfg_reset = RectF { x: pad, y: fh - 34.0 * sc, width: cfw, height: 25.0 * sc };
    let cfg_done = RectF { x: pad + cfw + 6.0 * sc, y: fh - 34.0 * sc, width: cfw, height: 25.0 * sc };

    let set_custom = RectF { x: fw - pad - 24.0 * sc, y: body_top + 7.0 * sc, width: 22.0 * sc, height: 20.0 * sc };
    let mut set_themes = [RectF { x: 0.0, y: 0.0, width: 0.0, height: 0.0 }; 6];
    let sw_gap = 4.0 * sc;
    let sw_w = (fw - pad * 2.0 - sw_gap * 2.0) / 3.0;
    for i in 0..6 {
        let col = (i % 3) as f32;
        let row = (i / 3) as f32;
        set_themes[i] = RectF {
            x: pad + col * (sw_w + sw_gap),
            y: body_top + 31.0 * sc + row * 26.0 * sc,
            width: sw_w,
            height: 22.0 * sc,
        };
    }
    let set_text_p = RectF { x: fw - pad - 28.0 * sc, y: body_top + 96.0 * sc, width: 20.0 * sc, height: 20.0 * sc };
    let set_text_m = RectF { x: set_text_p.x - 62.0 * sc, y: body_top + 96.0 * sc, width: 20.0 * sc, height: 20.0 * sc };
    let set_ui_p = RectF { x: fw - pad - 28.0 * sc, y: body_top + 132.0 * sc, width: 20.0 * sc, height: 20.0 * sc };
    let set_ui_m = RectF { x: set_ui_p.x - 62.0 * sc, y: body_top + 132.0 * sc, width: 20.0 * sc, height: 20.0 * sc };
    let set_tabs_only = RectF { x: fw - pad - 42.0 * sc, y: body_top + 170.0 * sc, width: 34.0 * sc, height: 18.0 * sc };
    let set_hotkey_ui = RectF { x: fw - pad - 80.0 * sc, y: body_top + 204.0 * sc, width: 72.0 * sc, height: 20.0 * sc };
    let set_hotkey_pause = RectF { x: fw - pad - 80.0 * sc, y: body_top + 240.0 * sc, width: 72.0 * sc, height: 20.0 * sc };
    let set_hotkey_hide = RectF { x: fw - pad - 80.0 * sc, y: body_top + 276.0 * sc, width: 72.0 * sc, height: 20.0 * sc };
    let display_w = (fw - 2.0 * pad - 65.0 * sc) / 3.0;
    let set_display = std::array::from_fn(|i| RectF {
        x: pad + 57.0 * sc + i as f32 * (display_w + p_gap),
        y: body_top + 308.0 * sc, width: display_w, height: 28.0 * sc,
    });
    let set_sf_path = RectF { x: fw - pad - 72.0 * sc, y: body_top + 348.0 * sc, width: 64.0 * sc, height: 20.0 * sc };
    let arrow_colors = std::array::from_fn(|i| RectF {
        x: fw - pad - (173.0 - 39.0 * i as f32) * sc, y: body_top + 388.0 * sc,
        width: 34.0 * sc, height: 25.0 * sc,
    });
    let reset_colors = RectF { x: fw - pad - 56.0 * sc, y: body_top + 388.0 * sc, width: 49.0 * sc, height: 25.0 * sc };
    let set_reset = RectF { x: pad, y: fh - 34.0 * sc, width: fw - pad * 2.0, height: 24.0 * sc };

    HitBoxes {
        kill, close, tabs, hero, discord_rpc, check_update, update_channel, website, move_class, reset_stats,
        opp: RectF { x: pad, y: top_y, width: btn_w, height: btn_h },
        arrows: RectF { x: pad + btn_w + gap_x, y: top_y, width: btn_w, height: btn_h },
        shot: RectF { x: pad, y: bot_y, width: btn_w, height: btn_h },
        rec: RectF { x: pad + btn_w + gap_x, y: bot_y, width: btn_w, height: btn_h },
        best: RectF { x: pad, y: pill_y, width: pw * 1.15, height: pill_h },
        pv: RectF { x: pad + pw * 1.15 + p_gap, y: pill_y, width: pw * 0.75, height: pill_h },
        eval: RectF { x: pad + pw * 1.90 + p_gap * 2.0, y: pill_y, width: pw * 1.05, height: pill_h },
        depth: RectF { x: pad + pw * 2.95 + p_gap * 3.0, y: pill_y, width: pw * 1.05, height: pill_h },
        fen: RectF { x: pad + pw * 4.00 + p_gap * 4.0, y: pill_y, width: pw, height: pill_h },
        levels,
        play: [(0.,12.,294.), (0.,73.,94.), (100.,73.,94.), (200.,73.,94.),
               (0.,133.,94.), (100.,133.,94.), (200.,133.,94.), (100.,166.,94.), (6.,196.,282.)]
            .map(|(x,y,w)| RectF { x:pad+x*sc, y:body_top+y*sc, width:w*sc, height:28.*sc }),
        adaptive: RectF { x: pad, y: pill_y2, width: 108.0 * sc, height: 20.0 * sc },
        picker: RectF { x: fw - pad - 179.0 * sc, y: pill_y2, width: 179.0 * sc, height: 20.0 * sc },
        pk_auto, pk_gambit, pk_defense, pk_strategy, pk_items,
        mod_filters, mod_add, mod_rows,
        cfg_back, cfg_primary, cfg_minus, cfg_plus, cfg_b1, cfg_b2, cfg_reset, cfg_done,
        set_themes, set_custom, set_text_m, set_text_p, set_ui_m, set_ui_p, set_tabs_only, set_hotkey_ui, set_hotkey_pause, set_hotkey_hide, set_display, set_sf_path, arrow_colors, reset_colors, set_reset,
    }
}

pub fn in_rect(r: &RectF, x: f32, y: f32) -> bool {
    x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height
}

pub fn hotkey_label(code: u8) -> String {
    match code {
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0x24 => "Home".into(),
        0x23 => "End".into(),
        0x21 => "PgUp".into(),
        0x22 => "PgDn".into(),
        0x70..=0x87 => format!("F{}", code - 0x6F),
        0x30..=0x39 => format!("{}", code - 0x30),
        0x41..=0x5A => format!("{}", code as char),
        c => format!("0x{:02X}", c),
    }
}

pub struct Surface {
    pub dib: HBITMAP,
    pub dc: HDC,
    pub w: i32,
    pub h: i32,
}

impl Surface {
    pub fn new() -> Self { Self { dib: null_mut(), dc: null_mut(), w: 0, h: 0 } }
    pub fn ensure(&mut self, screen: HDC, w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 { return false; }
        if !self.dib.is_null() && self.w == w && self.h == h { return true; }
        self.release();
        unsafe {
            let bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB,
                    biSizeImage: 0, biXPelsPerMeter: 0, biYPelsPerMeter: 0, biClrUsed: 0, biClrImportant: 0,
                },
                bmiColors: [0],
            };
            let mut bits: *mut c_void = null_mut();
            let dib = CreateDIBSection(screen, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if dib.is_null() || bits.is_null() { return false; }
            let dc = CreateCompatibleDC(screen);
            if dc.is_null() { DeleteObject(dib); return false; }
            SelectObject(dc, dib);
            self.dib = dib;
            self.dc = dc;
            self.w = w;
            self.h = h;
            true
        }
    }
    pub fn release(&mut self) {
        unsafe {
            if !self.dib.is_null() { DeleteObject(self.dib); }
            if !self.dc.is_null() { DeleteDC(self.dc); }
        }
        self.dib = null_mut();
        self.dc = null_mut();
        self.w = 0;
        self.h = 0;
    }
}

struct Gp(*mut c_void);
impl Drop for Gp {
    fn drop(&mut self) { unsafe { GdipDeleteGraphics(self.0); } }
}

unsafe fn mk_gp(surf: &Surface) -> Option<Gp> {
    let mut g = null_mut();
    if GdipCreateFromHDC(surf.dc, &mut g) != 0 || g.is_null() { return None; }
    GdipSetSmoothingMode(g, 4);
    GdipSetTextRenderingHint(g, 5);
    Some(Gp(g))
}

unsafe fn round_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut c_void {
    let mut path = null_mut();
    GdipCreatePath(0, &mut path);
    let r = r.min(w / 2.0).min(h / 2.0).max(0.5);
    let d = r * 2.0;
    GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
    GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
    GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
    GdipClosePathFigure(path);
    path
}

unsafe fn fill_rr(g: *mut c_void, col: u32, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let mut br = null_mut();
    GdipCreateSolidFill(col, &mut br);
    let p = round_path(x, y, w, h, r);
    GdipFillPath(g, br, p);
    GdipDeletePath(p);
    GdipDeleteBrush(br);
}

unsafe fn stroke_rr(g: *mut c_void, col: u32, lw: f32, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let mut pen = null_mut();
    GdipCreatePen1(col, lw, 2, &mut pen);
    let p = round_path(x, y, w, h, r);
    GdipDrawPath(g, pen, p);
    GdipDeletePath(p);
    GdipDeletePen(pen);
}

unsafe fn line(g: *mut c_void, col: u32, lw: f32, x1: f32, y1: f32, x2: f32, y2: f32) {
    let mut pen = null_mut();
    GdipCreatePen1(col, lw, 2, &mut pen);
    GdipDrawLine(g, pen, x1, y1, x2, y2);
    GdipDeletePen(pen);
}

unsafe fn fill_circle(g: *mut c_void, col: u32, x: f32, y: f32, w: f32, h: f32) {
    let mut br = null_mut();
    GdipCreateSolidFill(col, &mut br);
    GdipFillEllipse(g, br, x, y, w, h);
    GdipDeleteBrush(br);
}

thread_local! {
    static FONTS: std::cell::Cell<*mut c_void> = const { std::cell::Cell::new(null_mut()) };
}

pub unsafe fn release_fonts() {
    let mut collection = FONTS.with(|f| f.replace(null_mut()));
    if !collection.is_null() { GdipDeletePrivateFontCollection(&mut collection); }
}

unsafe fn open_ui_font_family() -> *mut c_void {
    let mut collection = FONTS.with(|f| f.get());
    if collection.is_null() && GdipNewPrivateFontCollection(&mut collection) == 0 {
        for data in [crate::display::REGULAR, crate::display::BOLD] {
            GdipPrivateAddMemoryFont(collection, data.as_ptr().cast(), data.len() as i32);
        }
        FONTS.with(|f| f.set(collection));
    }
    let mut family = null_mut();
    if !collection.is_null() && GdipCreateFontFamilyFromName(wide("Space Grotesk").as_ptr(), collection, &mut family) == 0 && !family.is_null() {
        return family;
    }
    for name in ["Segoe UI Variable Text", "Segoe UI Variable Display", "Inter", "Segoe UI"] {
        let wn = wide(name);
        let mut fam = null_mut();
        if GdipCreateFontFamilyFromName(wn.as_ptr(), null_mut(), &mut fam) == 0 && !fam.is_null() {
            return fam;
        }
    }
    null_mut()
}

unsafe fn text(g: *mut c_void, s: &str, size: f32, bold: bool, col: u32, x: f32, y: f32, w: f32, h: f32, align: i32) {
    if s.is_empty() || w <= 1.0 || h <= 1.0 { return; }
    let mut fam = null_mut();
    if s.contains(['▾', '✓', '★']) {
        GdipCreateFontFamilyFromName(wide("Segoe UI Symbol").as_ptr(), null_mut(), &mut fam);
    }
    let symbol = !fam.is_null();
    if !symbol { fam = open_ui_font_family(); }
    if fam.is_null() { return; }
    let mut font = null_mut();
    GdipCreateFont(fam, size.max(7.5), if bold && !symbol { 1 } else { 0 }, 2, &mut font);
    let mut fmt = null_mut();
    GdipCreateStringFormat(0, 0, &mut fmt);
    GdipSetStringFormatAlign(fmt, align);
    GdipSetStringFormatLineAlign(fmt, 1);
    GdipSetStringFormatFlags(fmt, 0x1000);
    let mut br = null_mut();
    GdipCreateSolidFill(col, &mut br);
    let ws = wide(s);
    let rf = RectF { x, y, width: w, height: h };
    GdipDrawString(g, ws.as_ptr(), (ws.len() - 1) as i32, font, &rf, fmt, br);
    GdipDeleteBrush(br);
    GdipDeleteStringFormat(fmt);
    GdipDeleteFont(font);
    GdipDeleteFontFamily(fam);
}

/* ---------- Custom Vector Logo & Clean Icons ---------- */

const LOGO_PNG: &[u8] = include_bytes!("../../assets/unthinkingchess.png");

struct LogoImg(*mut c_void);
impl Drop for LogoImg {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { GdipDisposeImage(self.0); }
        }
    }
}

thread_local! {
    static LOGO_IMG: std::cell::RefCell<Option<LogoImg>> = const { std::cell::RefCell::new(None) };
}

pub fn release_logo() {
    LOGO_IMG.with(|cell| {
        *cell.borrow_mut() = None;
    });
}

unsafe fn load_logo_image() -> LogoImg {
    let h = GlobalAlloc(0x0002, LOGO_PNG.len());
    if h.is_null() { return LogoImg(null_mut()); }
    let ptr = GlobalLock(h) as *mut u8;
    if ptr.is_null() { return LogoImg(null_mut()); }
    std::ptr::copy_nonoverlapping(LOGO_PNG.as_ptr(), ptr, LOGO_PNG.len());
    GlobalUnlock(h);
    let mut stm: *mut c_void = null_mut();
    if CreateStreamOnHGlobal(h, 1, &mut stm) != 0 || stm.is_null() {
        return LogoImg(null_mut());
    }
    let mut img: *mut c_void = null_mut();
    let st = GdipLoadImageFromStream(stm, &mut img);
    let vtbl = *(stm as *const *const *const c_void);
    let release: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*vtbl.add(2));
    release(stm);
    if st == 0 && !img.is_null() { LogoImg(img) } else { LogoImg(null_mut()) }
}

unsafe fn draw_unchess_logo(g: *mut c_void, x: f32, y: f32, sz: f32, _active: bool) {
    let drawn = LOGO_IMG.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(load_logo_image());
        }
        let img = slot.as_ref().map(|l| l.0).unwrap_or(null_mut());
        if img.is_null() {
            return false;
        }
        GdipSetInterpolationMode(g, 7);
        GdipDrawImageRect(g, img, x, y, sz, sz) == 0
    });
    if drawn { return; }
    // Fallback if image stream failed to load
    fill_rr(g, 0xFF191919, x, y, sz, sz, sz * 0.20);
    stroke_rr(g, 0xFFDDDDDD, (sz * 0.06).max(1.0), x + 0.5, y + 0.5, sz - 1.0, sz - 1.0, sz * 0.20);
}

unsafe fn draw_icon_channel(g: *mut c_void, cx: f32, cy: f32, r: f32, col: u32, lw: f32, nightly: bool) {
    let mut pen = null_mut();
    GdipCreatePen1(col, lw, 2, &mut pen);
    GdipSetPenStartCap(pen, 2);
    GdipSetPenEndCap(pen, 2);
    if nightly {
        // Git-branch style icon for nightly channel
        GdipDrawLine(g, pen, cx - r * 0.5, cy - r * 0.75, cx - r * 0.5, cy + r * 0.75);
        GdipDrawLine(g, pen, cx - r * 0.5, cy + r * 0.2, cx + r * 0.45, cy - r * 0.35);
        fill_circle(g, col, cx - r * 0.78, cy - r * 0.95, r * 0.56, r * 0.56);
        fill_circle(g, col, cx - r * 0.78, cy + r * 0.40, r * 0.56, r * 0.56);
        fill_circle(g, col, cx + r * 0.20, cy - r * 0.65, r * 0.56, r * 0.56);
    } else {
        // Tag / release badge icon for stable releases channel
        let mut p = null_mut();
        GdipCreatePath(0, &mut p);
        GdipStartPathFigure(p);
        GdipAddPathLine(p, cx - r * 0.75, cy - r * 0.15, cx - r * 0.10, cy - r * 0.80);
        GdipAddPathLine(p, cx - r * 0.10, cy - r * 0.80, cx + r * 0.75, cy - r * 0.80);
        GdipAddPathLine(p, cx + r * 0.75, cy - r * 0.80, cx + r * 0.75, cy + r * 0.05);
        GdipAddPathLine(p, cx + r * 0.75, cy + r * 0.05, cx + r * 0.10, cy + r * 0.75);
        GdipAddPathLine(p, cx + r * 0.10, cy + r * 0.75, cx - r * 0.75, cy - r * 0.15);
        GdipClosePathFigure(p);
        GdipDrawPath(g, pen, p);
        GdipDeletePath(p);
        fill_circle(g, col, cx + r * 0.22, cy - r * 0.50, r * 0.34, r * 0.34);
    }
    GdipDeletePen(pen);
}

unsafe fn draw_icon_globe(g: *mut c_void, cx: f32, cy: f32, r: f32, col: u32, lw: f32) {
    let mut pen = null_mut();
    GdipCreatePen1(col, lw, 2, &mut pen);
    GdipDrawEllipse(g, pen, cx - r, cy - r, r * 2.0, r * 2.0);
    GdipDrawEllipse(g, pen, cx - r * 0.45, cy - r, r * 0.9, r * 2.0);
    GdipDrawLine(g, pen, cx - r, cy, cx + r, cy);
    GdipDeletePen(pen);
}

unsafe fn draw_icon_power(g: *mut c_void, cx: f32, cy: f32, r: f32, col: u32, lw: f32) {
    let mut pen = null_mut();
    GdipCreatePen1(col, lw, 2, &mut pen);
    GdipSetPenStartCap(pen, 2);
    GdipSetPenEndCap(pen, 2);
    let mut path = null_mut();
    GdipCreatePath(0, &mut path);
    GdipAddPathArc(path, cx - r, cy - r, r * 2.0, r * 2.0, -52.0, 284.0);
    GdipDrawPath(g, pen, path);
    GdipDeletePath(path);
    GdipDrawLine(g, pen, cx, cy - r - 1.5, cx, cy - 0.5);
    GdipDeletePen(pen);
}

unsafe fn draw_icon_close(g: *mut c_void, cx: f32, cy: f32, r: f32, col: u32, lw: f32) {
    let mut pen = null_mut();
    GdipCreatePen1(col, lw, 2, &mut pen);
    GdipSetPenStartCap(pen, 2);
    GdipSetPenEndCap(pen, 2);
    GdipDrawLine(g, pen, cx - r, cy - r, cx + r, cy + r);
    GdipDrawLine(g, pen, cx + r, cy - r, cx - r, cy + r);
    GdipDeletePen(pen);
}

unsafe fn draw_icon_back(g: *mut c_void, cx: f32, cy: f32, r: f32, col: u32, lw: f32) {
    let mut pen = null_mut();
    GdipCreatePen1(col, lw, 2, &mut pen);
    GdipSetPenStartCap(pen, 2);
    GdipSetPenEndCap(pen, 2);
    GdipDrawLine(g, pen, cx + r * 0.7, cy, cx - r * 0.7, cy);
    GdipDrawLine(g, pen, cx - r * 0.1, cy - r * 0.65, cx - r * 0.75, cy);
    GdipDrawLine(g, pen, cx - r * 0.75, cy, cx - r * 0.1, cy + r * 0.65);
    GdipDeletePen(pen);
}

unsafe fn draw_icon_home(g: *mut c_void, cx: f32, cy: f32, r: f32, col: u32, lw: f32) {
    let mut pen = null_mut();
    GdipCreatePen1(col, lw, 2, &mut pen);
    GdipSetPenLineJoin(pen, 2);
    let mut p = null_mut();
    GdipCreatePath(0, &mut p);
    GdipAddPathLine(p, cx - r, cy + 0.5, cx, cy - r);
    GdipAddPathLine(p, cx, cy - r, cx + r, cy + 0.5);
    GdipDrawPath(g, pen, p);
    GdipDeletePath(p);
    let mut p2 = null_mut();
    GdipCreatePath(0, &mut p2);
    GdipAddPathLine(p2, cx - r * 0.68, cy - 0.5, cx - r * 0.68, cy + r * 0.9);
    GdipAddPathLine(p2, cx - r * 0.68, cy + r * 0.9, cx + r * 0.68, cy + r * 0.9);
    GdipAddPathLine(p2, cx + r * 0.68, cy + r * 0.9, cx + r * 0.68, cy - 0.5);
    GdipDrawPath(g, pen, p2);
    GdipDeletePath(p2);
    GdipDeletePen(pen);
}

unsafe fn draw_icon_chess(g: *mut c_void, cx: f32, cy: f32, r: f32, col: u32) {
    fill_circle(g, col, cx - r * 0.45, cy - r * 0.95, r * 0.9, r * 0.85);
    fill_rr(g, col, cx - r * 0.58, cy - r * 0.12, r * 1.16, r * 0.28, r * 0.12);
    fill_rr(g, col, cx - r * 0.72, cy + r * 0.55, r * 1.44, r * 0.35, r * 0.12);
    fill_rr(g, col, cx - r * 0.42, cy + r * 0.1, r * 0.84, r * 0.55, r * 0.1);
}

unsafe fn draw_icon_bolt(g: *mut c_void, cx: f32, cy: f32, r: f32, col: u32) {
    let mut p = null_mut();
    GdipCreatePath(0, &mut p);
    GdipStartPathFigure(p);
    GdipAddPathLine(p, cx + r * 0.15, cy - r, cx - r * 0.65, cy + r * 0.1);
    GdipAddPathLine(p, cx - r * 0.65, cy + r * 0.1, cx + r * 0.02, cy + r * 0.1);
    GdipAddPathLine(p, cx + r * 0.02, cy + r * 0.1, cx - r * 0.18, cy + r);
    GdipAddPathLine(p, cx - r * 0.18, cy + r, cx + r * 0.68, cy - r * 0.12);
    GdipAddPathLine(p, cx + r * 0.68, cy - r * 0.12, cx + r * 0.0, cy - r * 0.12);
    GdipClosePathFigure(p);
    let mut br = null_mut();
    GdipCreateSolidFill(col, &mut br);
    GdipFillPath(g, br, p);
    GdipDeleteBrush(br);
    GdipDeletePath(p);
}

unsafe fn draw_icon_mods(g: *mut c_void, cx: f32, cy: f32, r: f32, col: u32, lw: f32) {
    let mut pen = null_mut();
    GdipCreatePen1(col, lw, 2, &mut pen);
    GdipDrawLine(g, pen, cx - r, cy - r * 0.5, cx + r, cy - r * 0.5);
    GdipDrawLine(g, pen, cx - r, cy + r * 0.5, cx + r, cy + r * 0.5);
    GdipDeletePen(pen);
    fill_circle(g, col, cx - r * 0.45, cy - r * 0.85, r * 0.7, r * 0.7);
    fill_circle(g, col, cx + r * 0.05, cy + r * 0.15, r * 0.7, r * 0.7);
}

unsafe fn draw_icon_gear(g: *mut c_void, cx: f32, cy: f32, r: f32, col: u32, lw: f32) {
    let mut pen = null_mut();
    GdipCreatePen1(col, lw, 2, &mut pen);
    GdipDrawEllipse(g, pen, cx - r * 0.55, cy - r * 0.55, r * 1.1, r * 1.1);
    for k in 0..6 {
        let a = (k as f32) * std::f32::consts::PI / 3.0;
        GdipDrawLine(g, pen, cx + a.cos() * r * 0.58, cy + a.sin() * r * 0.58, cx + a.cos() * r, cy + a.sin() * r);
    }
    GdipDeletePen(pen);
}

unsafe fn draw_icon_plus(g: *mut c_void, cx: f32, cy: f32, r: f32, col: u32, lw: f32) {
    let mut pen = null_mut();
    GdipCreatePen1(col, lw, 2, &mut pen);
    GdipSetPenStartCap(pen, 2);
    GdipSetPenEndCap(pen, 2);
    GdipDrawLine(g, pen, cx - r, cy, cx + r, cy);
    GdipDrawLine(g, pen, cx, cy - r, cx, cy + r);
    GdipDeletePen(pen);
}

unsafe fn draw_icon_trash(g: *mut c_void, cx: f32, cy: f32, r: f32, col: u32, lw: f32) {
    let mut pen = null_mut();
    GdipCreatePen1(col, lw, 2, &mut pen);
    GdipDrawLine(g, pen, cx - r * 0.85, cy - r * 0.5, cx + r * 0.85, cy - r * 0.5);
    GdipDrawLine(g, pen, cx - r * 0.35, cy - r * 0.8, cx + r * 0.35, cy - r * 0.8);
    let mut p = null_mut();
    GdipCreatePath(0, &mut p);
    GdipAddPathLine(p, cx - r * 0.65, cy - r * 0.45, cx - r * 0.5, cy + r * 0.85);
    GdipAddPathLine(p, cx - r * 0.5, cy + r * 0.85, cx + r * 0.5, cy + r * 0.85);
    GdipAddPathLine(p, cx + r * 0.5, cy + r * 0.85, cx + r * 0.65, cy - r * 0.45);
    GdipDrawPath(g, pen, p);
    GdipDeletePath(p);
    GdipDeletePen(pen);
}

/* ---------- Layered Window Present & Renderers ---------- */

pub unsafe fn present(hwnd: HWND, dc: HDC, screen: HDC, w: i32, h: i32) {
    let sz = SIZE { cx: w, cy: h };
    let src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA };
    UpdateLayeredWindow(hwnd, screen, null_mut(), &sz, dc, &src, 0, &blend, ULW_ALPHA);
}

unsafe fn draw_arrow(g: *mut c_void, a: &Arrow, color: u32, sc: f64, vx: i32, vy: i32) {
    let x1 = (a.x1 * sc) as f32 - vx as f32;
    let y1 = (a.y1 * sc) as f32 - vy as f32;
    let x2 = (a.x2 * sc) as f32 - vx as f32;
    let y2 = (a.y2 * sc) as f32 - vy as f32;
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 2.0 { return; }
    let w = (a.width * sc).max(2.5) as f32;
    let alpha = ((a.opacity.clamp(0.0, 1.0) * 255.0).round() as u32) << 24;
    let argb = alpha | (color & 0x00FFFFFF);
    let ang = dy.atan2(dx);
    let head_l = (w * 2.4).max(10.0 * sc as f32);
    let head_w = (w * 1.15).max(6.0 * sc as f32);
    let sx2 = x2 - ang.cos() * head_l * 0.65;
    let sy2 = y2 - ang.sin() * head_l * 0.65;

    let mut pen = null_mut();
    GdipCreatePen1(argb, w, 2, &mut pen);
    GdipSetPenStartCap(pen, 2);
    GdipSetPenEndCap(pen, 0);
    GdipSetPenLineJoin(pen, 2);
    GdipDrawLine(g, pen, x1, y1, sx2, sy2);
    GdipDeletePen(pen);

    let bx1 = x2 - ang.cos() * head_l - ang.sin() * head_w;
    let by1 = y2 - ang.sin() * head_l + ang.cos() * head_w;
    let bx2 = x2 - ang.cos() * head_l + ang.sin() * head_w;
    let by2 = y2 - ang.sin() * head_l - ang.cos() * head_w;
    let mut path = null_mut();
    GdipCreatePath(0, &mut path);
    GdipStartPathFigure(path);
    GdipAddPathLine(path, x2, y2, bx1, by1);
    GdipAddPathLine(path, bx1, by1, bx2, by2);
    GdipClosePathFigure(path);
    let mut br = null_mut();
    GdipCreateSolidFill(argb, &mut br);
    GdipFillPath(g, br, path);
    GdipDeleteBrush(br);
    GdipDeletePath(path);
}

unsafe fn brilliant_burst(g: *mut c_void, x: f32, y: f32, radius: f32, t: f32) {
    let fade = (1.0 - t).powi(2);
    let tint = |rgb: u32| rgb | (((255.0 * fade) as u32) << 24);
    let reach = radius * (1.0 + 3.8 * (1.0 - (1.0 - t).powi(3)));
    let mut pen = null_mut();
    GdipCreatePen1(tint(0x43F6DA), radius * 0.18, 2, &mut pen);
    GdipDrawEllipse(g, pen, x-reach, y-reach, 2.0*reach, 2.0*reach);
    GdipDeletePen(pen);
    for i in 0..12 {
        let angle = i as f32 * std::f32::consts::TAU / 12.0 + t * 0.45;
        let distance = reach * if i % 2 == 0 { 1.15 } else { 0.8 };
        let dx = x + angle.cos() * distance;
        let dy = y + angle.sin() * distance + t*t*radius;
        let r = radius * (0.15 + 0.38 * (t * std::f32::consts::PI).sin());
        let col = tint(if i % 2 == 0 { 0x59FFE5 } else { 0xFFFFFF });
        line(g, col, r * 0.38, dx-r, dy, dx+r, dy);
        line(g, col, r * 0.38, dx, dy-r, dx, dy+r);
    }
}

unsafe fn draw_badge(g: *mut c_void, b: &Badge, sc: f64, vx: i32, vy: i32, effect: Option<f32>) {
    if !b.active { return; }
    let cx = (b.x * sc) as f32 - vx as f32;
    let cy = (b.y * sc) as f32 - vy as f32;
    let mut r = (b.radius * sc).max(9.5) as f32;
    if let Some(t) = effect.filter(|t| *t < 1.0) {
        brilliant_burst(g, cx, cy, r, t);
        r *= 1.0 + 0.45 * ((t * 3.0).min(1.0) * std::f32::consts::PI).sin();
    }
    let rgb = b.color & 0x00FFFFFF;
    // Darker 3D bottom bevel matching Chess.com brand move-classification icons
    let dr = (((rgb >> 16) & 0xFF) as f32 * 0.72) as u32;
    let dg = (((rgb >> 8) & 0xFF) as f32 * 0.72) as u32;
    let db = ((rgb & 0xFF) as f32 * 0.72) as u32;
    let bevel = 0xFF000000 | (dr << 16) | (dg << 8) | db;
    let top = 0xFF000000 | rgb;
    let bevel_off = (r * 0.14).max(1.5);
    fill_circle(g, bevel, cx - r, cy - r + bevel_off, r * 2.0, r * 2.0);
    fill_circle(g, top, cx - r, cy - r, r * 2.0, r * 2.0);
    let mut pen = null_mut();
    GdipCreatePen1(0x33FFFFFF, (1.0 * sc as f32).max(0.8), 2, &mut pen);
    GdipDrawEllipse(g, pen, cx - r + 0.5, cy - r + 0.5, r * 2.0 - 1.0, r * 2.0 - 1.0);
    GdipDeletePen(pen);
    let fsz = if b.symbol.len() > 1 { r * 0.90 } else { r * 1.15 };
    // Subtle symbol shadow + crisp white symbol
    text(g, &b.symbol, fsz, true, bevel, cx - r, cy - r + (r * 0.08).max(0.9), r * 2.0, r * 2.0, 1);
    text(g, &b.symbol, fsz, true, 0xFFFFFFFF, cx - r, cy - r, r * 2.0, r * 2.0, 1);
}

pub unsafe fn render_arrows(surf: &mut Surface, hwnd: HWND, s: &UiState, d_scale: f64, show_ok: bool) {
    let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
    let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
    let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
    let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
    let has = show_ok && ((s.enabled && !s.arrows.is_empty()) || s.badge.active);
    if !has || vw <= 0 || vh <= 0 {
        ShowWindow(hwnd, SW_HIDE);
        return;
    }
    let mut cur = RECT::default();
    GetWindowRect(hwnd, &mut cur);
    if cur.left != vx || cur.top != vy || (cur.right - cur.left) != vw || (cur.bottom - cur.top) != vh {
        SetWindowPos(hwnd, HWND_TOPMOST, vx, vy, vw, vh, SWP_NOACTIVATE);
    }
    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    let scr = GetDC(null_mut());
    if surf.ensure(scr, vw, vh) {
        if let Some(gp) = mk_gp(surf) {
            GdipGraphicsClear(gp.0, 0x00000000);
            if s.enabled {
                let colors = s.arrow_palette(s.my_turn);
                for (a, color) in s.arrows.iter().zip(colors).rev() {
                    draw_arrow(gp.0, a, color, d_scale, vx, vy);
                }
            }
            if s.badge.active {
                let effect = s.review.badge.as_ref().filter(|g| g.kind == "brilliant")
                    .map(|g| g.at.elapsed().as_secs_f32() / 1.4);
                draw_badge(gp.0, &s.badge, d_scale, vx, vy, effect);
            }
        }
        present(hwnd, surf.dc, scr, vw, vh);
    }
    ReleaseDC(null_mut(), scr);
}

pub unsafe fn render_panel(
    surf: &mut Surface, hwnd: HWND, s: &UiState, d_scale: f64, hover: Hit,
    show_ok: bool, moved: bool,
) {
    let ui_scale = d_scale * (s.ui_pct.clamp(80, 130) as f64 / 100.0);
    let tx_scale = s.text_pct.clamp(85, 125) as f32 / 100.0;
    let th_base = crate::theme::get(s.theme_idx);
    let th = if !s.custom_theme_path.is_empty() {
        crate::theme::load_custom_overrides(&s.custom_theme_path, th_base)
    } else {
        th_base
    };
    let ink = if th.name == "Mono" { 0xFF101010 } else { C_TEXT_W };
    let pw = (PANEL_W as f64 * ui_scale).round() as i32;
    let ph = (panel_height_css(s) as f64 * ui_scale).round() as i32;
    let d_scale = ui_scale;
    if !show_ok || !s.visible || pw <= 0 || ph <= 0 {
        ShowWindow(hwnd, SW_HIDE);
        return;
    }
    let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
    let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
    let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
    let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
    if !moved {
        let px = ((s.panel_x * d_scale).round() as i32).clamp(vx, (vx + vw - pw).max(vx));
        let py = ((s.panel_y * d_scale).round() as i32).clamp(vy, (vy + vh - ph).max(vy));
        SetWindowPos(hwnd, HWND_TOPMOST, px, py, pw, ph, SWP_NOACTIVATE);
    } else {
        let mut cur = RECT::default();
        GetWindowRect(hwnd, &mut cur);
        let cx = cur.left.clamp(vx, (vx + vw - pw).max(vx));
        let cy = cur.top.clamp(vy, (vy + vh - ph).max(vy));
        if (cur.right - cur.left) != pw || (cur.bottom - cur.top) != ph || cx != cur.left || cy != cur.top {
            SetWindowPos(hwnd, HWND_TOPMOST, cx, cy, pw, ph, SWP_NOACTIVATE);
        }
    }
    ShowWindow(hwnd, SW_SHOWNOACTIVATE);

    let scr = GetDC(null_mut());
    if surf.ensure(scr, pw, ph) {
        if let Some(gp) = mk_gp(surf) {
            let g = gp.0;
            GdipGraphicsClear(g, 0x00000000);
            let sc = d_scale as f32;
            let fw = pw as f32;
            let fh = ph as f32;
            let rad = 9.0 * sc;
            let head_h = HEAD_H * sc;
            let tabs_h = TABS_H * sc;
            let ctrl_h = CTRL_H * sc;
            let pad = 11.0 * sc;

            // 100% solid opaque themed panel base
            fill_rr(g, th.bg, 0.5, 0.5, fw - 1.0, fh - 1.0, rad);
            GdipSetClipRect(g, 0.0, 0.0, fw, head_h + tabs_h, 0);
            fill_rr(g, th.head, 0.5, 0.5, fw - 1.0, head_h + tabs_h + rad, rad);
            GdipResetClip(g);
            GdipSetClipRect(g, 0.0, 0.0, fw, 2.5 * sc, 0);
            fill_rr(g, if s.enabled { th.accent } else { C_SLATE }, 0.5, 0.5, fw - 1.0, 10.0 * sc, rad);
            GdipResetClip(g);
            line(g, th.border, 1.0, 0.0, head_h, fw, head_h);
            line(g, th.border, 1.0, 0.0, head_h + tabs_h, fw, head_h + tabs_h);
            stroke_rr(g, th.border, 1.0, 0.5, 0.5, fw - 1.0, fh - 1.0, rad);

            // Header logo + title + turn badge + eval + Kill & Close icons
            draw_unchess_logo(g, pad, (head_h - 24.0 * sc) / 2.0, 24.0 * sc, s.enabled);
            text(g, "UnThinkingChess", 10.0 * sc * tx_scale, true, th.text_w, pad + 28.0 * sc, 0.0, 98.0 * sc, head_h, 0);

            let b = compute_hits(s, fw, sc, fh);
            let turn_lbl = if !s.enabled { "Paused" } else if s.review.outcome.is_some() { "Game over" }
                else if s.my_turn { "Your turn" } else { "Opp turn" };
            let turn_col = if !s.enabled { th.text_m } else if s.my_turn { th.accent_hi } else { C_ORANGE };
            let turn_bg = if !s.enabled { th.card } else if s.my_turn { th.on_bg } else { C_ON_O_BG };
            let eval_slot = if s.enabled && !s.head_eval.is_empty() { 50.0 * sc } else { 0.0 };
            let tp_w = 60.0 * sc;
            let tp_x = b.kill.x - eval_slot - tp_w - 6.0 * sc;
            fill_rr(g, turn_bg, tp_x, (head_h - 20.0 * sc) / 2.0, tp_w, 20.0 * sc, 5.0 * sc);
            stroke_rr(g, if !s.enabled { th.border } else { turn_col }, 0.85, tp_x, (head_h - 20.0 * sc) / 2.0, tp_w, 20.0 * sc, 5.0 * sc);
            text(g, turn_lbl, 9.2 * sc * tx_scale, true, turn_col, tp_x, (head_h - 20.0 * sc) / 2.0, tp_w, 20.0 * sc, 1);

            if s.enabled && !s.head_eval.is_empty() {
                let ec = if s.head_eval.starts_with('+') || s.head_eval.starts_with('M') { th.accent_hi }
                    else if s.head_eval.starts_with('-') { C_RED } else { th.text_s };
                let ex = b.kill.x - 49.0 * sc;
                fill_rr(g, th.card, ex, (head_h - 20.0 * sc) / 2.0, 45.0 * sc, 20.0 * sc, 5.0 * sc);
                stroke_rr(g, th.border, 0.85, ex, (head_h - 20.0 * sc) / 2.0, 45.0 * sc, 20.0 * sc, 5.0 * sc);
                text(g, &s.head_eval, 9.8 * sc, true, ec, ex, (head_h - 20.0 * sc) / 2.0, 45.0 * sc, 20.0 * sc, 1);
            }
            if hover == Hit::Kill { fill_rr(g, C_ON_R_BG, b.kill.x, b.kill.y, b.kill.width, b.kill.height, 5.0 * sc); }
            draw_icon_power(g, b.kill.x + b.kill.width / 2.0, b.kill.y + b.kill.height / 2.0, 5.2 * sc, if hover == Hit::Kill { C_RED } else { th.text_m }, 1.6 * sc);
            if hover == Hit::Close { fill_rr(g, th.btn_hov, b.close.x, b.close.y, b.close.width, b.close.height, 5.0 * sc); }
            draw_icon_close(g, b.close.x + b.close.width / 2.0, b.close.y + b.close.height / 2.0, 4.4 * sc, if hover == Hit::Close { th.text_w } else { th.text_m }, 1.6 * sc);

            for (i, rc) in b.tabs.iter().enumerate() {
                let h = Hit::Tab(i as u8);
                let active = s.active_tab == i as u8;
                if active {
                    fill_rr(g, th.on_bg, rc.x + 8.0 * sc, rc.y + 5.0 * sc, rc.width - 16.0 * sc, rc.height - 10.0 * sc, 6.0 * sc);
                } else if hover == h {
                    fill_rr(g, th.btn, rc.x + 8.0 * sc, rc.y + 5.0 * sc, rc.width - 16.0 * sc, rc.height - 10.0 * sc, 6.0 * sc);
                }
                let col = if active { th.accent_hi } else if hover == h { th.text_p } else { th.text_m };
                let icx = rc.x + rc.width / 2.0;
                let icy = rc.y + rc.height / 2.0;
                match i {
                    0 => draw_icon_home(g, icx, icy, 6.4 * sc, col, 1.55 * sc),
                    1 => draw_icon_chess(g, icx, icy, 6.6 * sc, col),
                    2 => draw_icon_bolt(g, icx, icy, 6.6 * sc, col),
                    3 => {
                        let x = icx - 5.*sc;
                        let r = 7.*sc;
                        line(g, col, 1.7*sc, x, icy-r, x, icy+r);
                        line(g, col, 1.7*sc, x, icy-r, icx+r, icy);
                        line(g, col, 1.7*sc, x, icy+r, icx+r, icy);
                        if crate::display::autoplay().enabled {
                            fill_circle(g, th.accent_hi, icx+10.*sc, icy-9.*sc, 5.*sc, 5.*sc);
                        }
                    }
                    4 => draw_icon_mods(g, icx, icy, 6.4 * sc, col, 1.55 * sc),
                    _ => draw_icon_gear(g, icx, icy, 6.4 * sc, col, 1.5 * sc),
                }
                if active {
                    fill_rr(g, th.accent, rc.x + 14.0 * sc, rc.y + rc.height - 3.0 * sc, rc.width - 28.0 * sc, 2.5 * sc, 1.2 * sc);
                }
            }

            let body_top = head_h + tabs_h;
            if s.active_tab == 0 {
                // Tactile Chess.com 3D primary toggle button
                let lip = 3.0 * sc;
                let bg = if s.enabled { if hover == Hit::HeroToggle { th.accent_hi } else { th.accent } } else if hover == Hit::HeroToggle { th.btn_hov } else { th.btn };
                let sh = if s.enabled { th.accent_sh } else { th.div };
                fill_rr(g, sh, b.hero.x, b.hero.y + lip, b.hero.width, b.hero.height - lip, 7.0 * sc);
                fill_rr(g, bg, b.hero.x, b.hero.y, b.hero.width, b.hero.height - lip, 7.0 * sc);
                text(g, if s.enabled { "Active  \u{2014}  Click to Pause" } else { "Paused  \u{2014}  Click to Enable" }, 11.4 * sc * tx_scale, true, if s.enabled { ink } else { th.text_p }, b.hero.x, b.hero.y, b.hero.width, b.hero.height - lip, 1);

                let cy = b.hero.y + b.hero.height + 9.0 * sc;
                fill_rr(g, th.card, pad, cy, fw - pad * 2.0, 56.0 * sc, 7.0 * sc);
                stroke_rr(g, th.border, 1.0, pad, cy, fw - pad * 2.0, 56.0 * sc, 7.0 * sc);
                let site_lbl = if s.site.is_empty() { "Idle" } else { s.site.as_str() };
                for (ri, k, v, vc) in [
                    (0, "Site", site_lbl, th.text_p),
                    (1, "Version", &format!("v{CURRENT_VERSION} ({})", s.update_channel.label()), th.text_s),
                    (2, "Stealth", if s.hide_shot || s.hide_rec { "Capture-Hidden" } else { "Visible" }, if s.hide_shot || s.hide_rec { th.accent_hi } else { C_ORANGE }),
                ] {
                    let ry = cy + 3.0 * sc + ri as f32 * 17.0 * sc;
                    if ri > 0 { line(g, th.div, 1.0, pad + 8.0 * sc, ry, fw - pad - 8.0 * sc, ry); }
                    text(g, k, 9.6 * sc * tx_scale, false, th.text_m, pad + 10.0 * sc, ry, 80.0 * sc, 17.0 * sc, 0);
                    text(g, v, 9.6 * sc * tx_scale, true, vc, pad + 90.0 * sc, ry, fw - pad * 2.0 - 100.0 * sc, 17.0 * sc, 2);
                }

                // Discord RPC toggle row
                fill_rr(g, if s.discord_rpc { th.on_bg } else if hover == Hit::DiscordRpcToggle { th.btn_hov } else { th.card }, b.discord_rpc.x, b.discord_rpc.y, b.discord_rpc.width, b.discord_rpc.height, 6.0 * sc);
                stroke_rr(g, if s.discord_rpc { th.accent } else { th.border }, 1.0, b.discord_rpc.x, b.discord_rpc.y, b.discord_rpc.width, b.discord_rpc.height, 6.0 * sc);
                text(g, "Discord RPC", 10.0 * sc * tx_scale, true, if s.discord_rpc { th.accent_hi } else { th.text_s }, b.discord_rpc.x + 10.0 * sc, b.discord_rpc.y, 160.0 * sc, b.discord_rpc.height, 0);
                let dr_sw_w = 32.0 * sc;
                let dr_sw_h = 16.0 * sc;
                let dr_sw_x = b.discord_rpc.x + b.discord_rpc.width - dr_sw_w - 8.0 * sc;
                let dr_sw_y = b.discord_rpc.y + (b.discord_rpc.height - dr_sw_h) / 2.0;
                fill_rr(g, if s.discord_rpc { th.accent } else { th.track }, dr_sw_x, dr_sw_y, dr_sw_w, dr_sw_h, 8.0 * sc);
                let dr_kx = if s.discord_rpc { dr_sw_x + dr_sw_w - 14.0 * sc } else { dr_sw_x + 2.0 * sc };
                fill_circle(g, if s.discord_rpc { ink } else { C_TEXT_W }, dr_kx, dr_sw_y + 2.0 * sc, 12.0 * sc, 12.0 * sc);

                let highlight = !matches!(s.update, crate::updater::UpdateState::Idle);
                fill_rr(g, if highlight { th.on_bg } else if hover == Hit::CheckUpdate { th.btn_hov } else { th.btn }, b.check_update.x, b.check_update.y, b.check_update.width, b.check_update.height, 6.0 * sc);
                stroke_rr(g, if highlight { th.accent } else { th.border }, 1.0, b.check_update.x, b.check_update.y, b.check_update.width, b.check_update.height, 6.0 * sc);
                text(g, s.update.label(), 10.2 * sc * tx_scale, true, if highlight { th.accent_hi } else { th.text_p }, b.check_update.x, b.check_update.y, b.check_update.width, b.check_update.height, 1);

                let is_nightly = s.update_channel == crate::updater::UpdateChannel::Nightly;
                fill_rr(g, if hover == Hit::UpdateChannelToggle { th.btn_hov } else if !is_nightly { th.on_bg } else { th.btn }, b.update_channel.x, b.update_channel.y, b.update_channel.width, b.update_channel.height, 6.0 * sc);
                stroke_rr(g, if !is_nightly { th.accent } else { th.border }, 1.0, b.update_channel.x, b.update_channel.y, b.update_channel.width, b.update_channel.height, 6.0 * sc);
                draw_icon_channel(g, b.update_channel.x + b.update_channel.width / 2.0, b.update_channel.y + b.update_channel.height / 2.0, 6.2 * sc, if !is_nightly { th.accent_hi } else { th.text_s }, 1.4 * sc, is_nightly);

                fill_rr(g, if hover == Hit::Website { th.on_bg } else { th.btn }, b.website.x, b.website.y, b.website.width, b.website.height, 6.0 * sc);
                stroke_rr(g, if hover == Hit::Website { th.accent } else { th.border }, 1.0, b.website.x, b.website.y, b.website.width, b.website.height, 6.0 * sc);
                draw_icon_globe(g, b.website.x + b.website.width / 2.0, b.website.y + b.website.height / 2.0, 6.2 * sc, if hover == Hit::Website { th.accent_hi } else { th.text_s }, 1.35 * sc);

                text(g, &s.update_status, 9.0 * sc * tx_scale, false, th.text_m, pad, b.check_update.y + b.check_update.height + 5.0 * sc, fw - pad * 2.0, 15.0 * sc, 1);

                line(g, th.div, 1.0, pad, fh - 26.0 * sc, fw - pad, fh - 26.0 * sc);
                text(g, "Fork of 7r1ft \u{00B7} fadhlanel", 9.6 * sc * tx_scale, true, th.accent_hi, pad, fh - 23.0 * sc, fw - pad * 2.0, 18.0 * sc, 1);
            } else if s.active_tab == 1 {
                let bg = if s.move_class { th.on_bg } else if hover == Hit::MoveClassToggle { th.btn_hov } else { th.card };
                let bd = if s.move_class { th.accent } else { th.border };
                fill_rr(g, bg, b.move_class.x, b.move_class.y, b.move_class.width, b.move_class.height, 6.0 * sc);
                stroke_rr(g, bd, 1.0, b.move_class.x, b.move_class.y, b.move_class.width, b.move_class.height, 6.0 * sc);
                text(g, "Move Classification", 10.4 * sc * tx_scale, true, if s.move_class { th.accent_hi } else { th.text_s }, b.move_class.x + 10.0 * sc, b.move_class.y, 170.0 * sc, b.move_class.height, 0);
                let mc_sw_w = 32.0 * sc;
                let mc_sw_h = 16.0 * sc;
                let mc_sw_x = b.move_class.x + b.move_class.width - mc_sw_w - 8.0 * sc;
                let mc_sw_y = b.move_class.y + (b.move_class.height - mc_sw_h) / 2.0;
                fill_rr(g, if s.move_class { th.accent } else { th.track }, mc_sw_x, mc_sw_y, mc_sw_w, mc_sw_h, 8.0 * sc);
                let mc_kx = if s.move_class { mc_sw_x + mc_sw_w - 14.0 * sc } else { mc_sw_x + 2.0 * sc };
                fill_circle(g, if s.move_class { ink } else { C_TEXT_W }, mc_kx, mc_sw_y + 2.0 * sc, 12.0 * sc, 12.0 * sc);

                let sy = b.move_class.y + b.move_class.height + 9.0 * sc;
                let info = if s.review.outcome.is_some() {
                    s.review.summary()
                } else if let Some(opp) = s.review.opponent_accuracy() {
                    let target = s.review.target.map_or(String::new(), |n| format!(" · Target {n}%"));
                    format!("Opponent {opp}%{target}")
                } else { format!("{} · {} · {}", s.my_color, s.phase, s.material) };
                let accuracy = s.review.player_accuracy();
                let score = accuracy.map_or("–".into(), |n| format!("You {n}%"));
                text(g, &info, 9.4 * sc * tx_scale, false, th.text_s, pad, sy, fw - pad * 2.0 - 64.0 * sc, 16.0 * sc, 0);
                text(g, &score, 10.4 * sc * tx_scale, true, th.accent_hi, fw - pad - 64.0 * sc, sy, 64.0 * sc, 16.0 * sc, 2);

                let ab_y = sy + 20.0 * sc;
                fill_rr(g, th.track, pad, ab_y, fw - pad * 2.0, 6.0 * sc, 3.0 * sc);
                fill_rr(g, th.accent, pad, ab_y, (fw - pad * 2.0) * (accuracy.unwrap_or_default() as f32 / 100.0), 6.0 * sc, 3.0 * sc);

                // Clean 2x4 grid of move classification badges (no cramped 1x8)
                let chip_y = ab_y + 12.0 * sc;
                let items = [
                    ("!!", "Brilliant", s.review.counts.brilliant, C_TEAL),
                    ("!", "Great", s.review.counts.great, C_BLUE),
                    ("\u{2605}", "Best", s.review.counts.best, C_ACCENT),
                    ("B", "Book", s.review.counts.book, C_BOOK),
                    ("\u{2713}", "Good", s.review.counts.good, 0xFFD1D1D1),
                    ("?!", "Inacc.", s.review.counts.inaccuracy, C_YELLOW),
                    ("?", "Mistake", s.review.counts.mistake, C_ORANGE),
                    ("??", "Blunder", s.review.counts.blunder, C_RED),
                ];
                let gap = 5.0 * sc;
                let cw = (fw - pad * 2.0 - gap * 3.0) / 4.0;
                let ch = 34.0 * sc;
                for (i, (sym, lbl, cnt, col)) in items.iter().enumerate() {
                    let col_i = (i % 4) as f32;
                    let row_i = (i / 4) as f32;
                    let cx = pad + col_i * (cw + gap);
                    let cy = chip_y + row_i * (ch + gap);
                    fill_rr(g, th.card, cx, cy, cw, ch, 6.0 * sc);
                    stroke_rr(g, th.border, 0.9, cx, cy, cw, ch, 6.0 * sc);
                    text(g, sym, 10.5 * sc, true, *col, cx + 6.0 * sc, cy + 2.0 * sc, 20.0 * sc, 16.0 * sc, 0);
                    text(g, &cnt.to_string(), 10.5 * sc, true, th.text_w, cx + cw - 24.0 * sc, cy + 2.0 * sc, 18.0 * sc, 16.0 * sc, 2);
                    text(g, lbl, 8.2 * sc, false, th.text_m, cx + 6.0 * sc, cy + 17.0 * sc, cw - 12.0 * sc, 14.0 * sc, 0);
                }

                fill_rr(g, if hover == Hit::ResetStats { th.btn_hov } else { th.btn }, b.reset_stats.x, b.reset_stats.y, b.reset_stats.width, b.reset_stats.height, 6.0 * sc);
                stroke_rr(g, th.border, 1.0, b.reset_stats.x, b.reset_stats.y, b.reset_stats.width, b.reset_stats.height, 6.0 * sc);
                text(g, "Reset Stats", 10.2 * sc * tx_scale, true, th.text_p, b.reset_stats.x, b.reset_stats.y, b.reset_stats.width, b.reset_stats.height, 1);
            } else if s.active_tab == 3 {
                let ap = crate::display::autoplay();
                for (rc, (action, label, on)) in b.play.iter().zip(ap.buttons()) {
                    let bg = if on { th.on_bg } else if hover == Hit::Play(action) { th.btn_hov } else { th.btn };
                    fill_rr(g, bg, rc.x, rc.y, rc.width, rc.height, 5.*sc);
                    stroke_rr(g, if on { th.accent } else { th.border }, 1., rc.x, rc.y, rc.width, rc.height, 5.*sc);
                    text(g, label, 11.*sc, true, if on { th.accent_hi } else { th.text_p }, rc.x, rc.y, rc.width, rc.height, 1);
                }
                let width = fw - 2.*pad;
                for (label,y) in [("Candidate move",49.),("Timing",109.),("Base delay",173.)] {
                    text(g,label,10.*sc,true,th.text_s,pad,body_top+y*sc,width,21.*sc,0);
                }
                if ap.mode == crate::display::Timing::HumanLike {
                    let rc = b.play[7];
                    let action = Hit::Play(crate::display::Control::AutoDelay(!ap.auto_delay));
                    let bg = if ap.auto_delay { th.on_bg } else if hover == action { th.btn_hov } else { th.btn };
                    fill_rr(g, bg, rc.x, rc.y, rc.width, rc.height, 5.*sc);
                    text(g, if ap.auto_delay { "Auto   ON" } else { "Auto   OFF" }, 11.*sc, true,
                        if ap.auto_delay { th.accent_hi } else { th.text_p }, rc.x, rc.y, rc.width, rc.height, 1);
                }
                text(g,&format!("{:.1} s",ap.base_delay() as f32/10.),11.*sc,true,th.text_p,pad,body_top+173.*sc,width,21.*sc,2);
                let track = b.play[8];
                if ap.automatic() {
                    text(g,&ap.time_label(),11.*sc,true,th.accent_hi,pad,track.y,width,track.height,0);
                } else {
                    let mid = track.y + track.height/2.;
                    let knob = track.x + track.width * (ap.delay as f32 - 1.) / 29.;
                    line(g, th.border, 4.*sc, track.x, mid, track.x+track.width, mid);
                    line(g, th.accent, 4.*sc, track.x, mid, knob, mid);
                    fill_circle(g, th.accent_hi, knob-6.*sc, mid-6.*sc, 12.*sc, 12.*sc);
                }
                text(g,ap.hint(),10.*sc,false,th.text_s,pad,body_top+225.*sc,width,18.*sc,0);
                let status = if !ap.available { "Open a game and resume analysis" }
                    else if ap.enabled { "Running · Press Esc on the board to stop" } else { "Ready" };
                text(g,status,10.*sc,true,th.text_m,pad,body_top+244.*sc,width,18.*sc,0);
            } else if s.active_tab == 4 {
                if let Some(cfg_idx) = s.mod_cfg_idx {
                    if let Some(m) = s.mods.get(cfg_idx) {
                        // Minecraft Mod Menu-style Config Screen
                        fill_rr(g, if hover == Hit::CfgBack { C_BTN_HOV } else { C_BTN }, b.cfg_back.x, b.cfg_back.y, b.cfg_back.width, b.cfg_back.height, 4.0 * sc);
                        draw_icon_back(g, b.cfg_back.x + b.cfg_back.width / 2.0, b.cfg_back.y + b.cfg_back.height / 2.0, 5.5 * sc, C_TEXT_P, 1.5 * sc);
                        text(g, &format!("{} Config", m.name), 11.2 * sc, true, C_TEXT_W, b.cfg_back.x + 32.0 * sc, b.cfg_back.y, fw - pad * 2.0 - 32.0 * sc, b.cfg_back.height, 0);
                        line(g, C_DIV, 1.0, pad, body_top + 35.0 * sc, fw - pad, body_top + 35.0 * sc);

                        // Row 1: Theme / File / Preset
                        fill_rr(g, C_CARD, pad, body_top + 40.0 * sc, fw - pad * 2.0, 30.0 * sc, 5.0 * sc);
                        text(g, &m.cfg_label, 9.8 * sc, false, C_TEXT_S, pad + 9.0 * sc, body_top + 40.0 * sc, 110.0 * sc, 30.0 * sc, 0);
                        fill_rr(g, if hover == Hit::CfgPrimary { C_BTN_HOV } else { C_BTN }, b.cfg_primary.x, b.cfg_primary.y, b.cfg_primary.width, b.cfg_primary.height, 4.0 * sc);
                        stroke_rr(g, C_BORDER, 1.0, b.cfg_primary.x, b.cfg_primary.y, b.cfg_primary.width, b.cfg_primary.height, 4.0 * sc);
                        let p_lbl = if m.cfg_kind == "riv" || m.cfg_kind == "file" { "Browse\u{2026}" } else { &m.cfg_value };
                        text(g, p_lbl, 9.2 * sc, true, C_ACCENT_HI, b.cfg_primary.x, b.cfg_primary.y, b.cfg_primary.width, b.cfg_primary.height, 1);

                        // Row 2: Numeric Slider (- [bar] +)
                        fill_rr(g, C_CARD, pad, body_top + 76.0 * sc, fw - pad * 2.0, 32.0 * sc, 5.0 * sc);
                        text(g, &format!("{}: {}", m.slider_label, m.slider_val), 9.6 * sc, false, C_TEXT_S, pad + 9.0 * sc, body_top + 76.0 * sc, 150.0 * sc, 32.0 * sc, 0);
                        fill_rr(g, if hover == Hit::CfgSliderMinus { C_BTN_HOV } else { C_BTN }, b.cfg_minus.x, b.cfg_minus.y, b.cfg_minus.width, b.cfg_minus.height, 4.0 * sc);
                        text(g, "\u{2212}", 11.0 * sc, true, C_TEXT_P, b.cfg_minus.x, b.cfg_minus.y, b.cfg_minus.width, b.cfg_minus.height, 1);
                        let bar_x = b.cfg_minus.x + b.cfg_minus.width + 5.0 * sc;
                        let bar_w = (b.cfg_plus.x - 5.0 * sc) - bar_x;
                        let frac = ((m.slider_val - m.slider_min) as f32 / (m.slider_max - m.slider_min).max(1) as f32).clamp(0.0, 1.0);
                        fill_rr(g, C_TRACK, bar_x, body_top + 90.0 * sc, bar_w, 4.0 * sc, 2.0 * sc);
                        fill_rr(g, C_ACCENT, bar_x, body_top + 90.0 * sc, bar_w * frac, 4.0 * sc, 2.0 * sc);
                        fill_rr(g, if hover == Hit::CfgSliderPlus { C_BTN_HOV } else { C_BTN }, b.cfg_plus.x, b.cfg_plus.y, b.cfg_plus.width, b.cfg_plus.height, 4.0 * sc);
                        text(g, "+", 11.0 * sc, true, C_TEXT_P, b.cfg_plus.x, b.cfg_plus.y, b.cfg_plus.width, b.cfg_plus.height, 1);

                        // Row 3 & 4: Boolean switches
                        for (ry, lbl, val, rc) in [
                            (body_top + 114.0 * sc, &m.bool1_label, m.bool1, b.cfg_b1),
                            (body_top + 150.0 * sc, &m.bool2_label, m.bool2, b.cfg_b2),
                        ] {
                            fill_rr(g, C_CARD, pad, ry, fw - pad * 2.0, 32.0 * sc, 5.0 * sc);
                            text(g, lbl, 9.8 * sc, false, C_TEXT_S, pad + 9.0 * sc, ry, 180.0 * sc, 32.0 * sc, 0);
                            fill_rr(g, if val { C_ACCENT } else { C_TRACK }, rc.x, rc.y, rc.width, rc.height, 9.0 * sc);
                            let kx = if val { rc.x + rc.width - 15.0 * sc } else { rc.x + 3.0 * sc };
                            fill_circle(g, if val { 0xFF101010 } else { C_TEXT_W }, kx, rc.y + 3.0 * sc, 12.0 * sc, 12.0 * sc);
                        }

                        // Footer: Reset & Done
                        fill_rr(g, if hover == Hit::CfgReset { C_BTN_HOV } else { C_BTN }, b.cfg_reset.x, b.cfg_reset.y, b.cfg_reset.width, b.cfg_reset.height, 5.0 * sc);
                        stroke_rr(g, C_BORDER, 1.0, b.cfg_reset.x, b.cfg_reset.y, b.cfg_reset.width, b.cfg_reset.height, 5.0 * sc);
                        text(g, "Reset Defaults", 9.8 * sc, true, C_TEXT_S, b.cfg_reset.x, b.cfg_reset.y, b.cfg_reset.width, b.cfg_reset.height, 1);

                        fill_rr(g, if hover == Hit::CfgDone { C_ACCENT_HI } else { C_ACCENT }, b.cfg_done.x, b.cfg_done.y, b.cfg_done.width, b.cfg_done.height, 5.0 * sc);
                        text(g, "Save & Done", 9.8 * sc, true, 0xFF101010, b.cfg_done.x, b.cfg_done.y, b.cfg_done.width, b.cfg_done.height, 1);
                    }
                } else {
                    let fdefs = [
                        (ModFilter::All, Hit::ModFilterAll),
                        (ModFilter::Chess, Hit::ModFilterChess),
                        (ModFilter::Lichess, Hit::ModFilterLichess),
                        (ModFilter::Duolingo, Hit::ModFilterDuolingo),
                    ];
                    for (i, (fl, h)) in fdefs.iter().enumerate() {
                        let rc = b.mod_filters[i];
                        let on = s.mod_filter == *fl;
                        fill_rr(g, if on { C_ON_G_BG } else if hover == *h { C_BTN_HOV } else { C_BTN }, rc.x, rc.y, rc.width, rc.height, 4.0 * sc);
                        stroke_rr(g, if on { C_ON_G_BD } else { C_BORDER }, 1.0, rc.x, rc.y, rc.width, rc.height, 4.0 * sc);
                        text(g, fl.label(), 9.2 * sc, true, if on { C_ACCENT_HI } else { C_TEXT_S }, rc.x, rc.y, rc.width, rc.height, 1);
                    }
                    if b.mod_rows.is_empty() {
                        text(g, "No JS mods added yet", 9.6 * sc, false, C_TEXT_M, pad, body_top + 42.0 * sc, fw - pad * 2.0, 26.0 * sc, 1);
                    }
                    let mut my = body_top + 34.0 * sc;
                    for (idx, tog_r, cfg_r, del_r) in &b.mod_rows {
                        let m = &s.mods[*idx];
                        fill_rr(g, C_CARD, pad, my, fw - pad * 2.0, 42.0 * sc, 5.0 * sc);
                        stroke_rr(g, if m.enabled { C_ON_G_BD } else { C_BORDER }, 1.0, pad, my, fw - pad * 2.0, 42.0 * sc, 5.0 * sc);
                        text(g, &m.name, 10.0 * sc, true, if m.enabled { C_TEXT_W } else { C_TEXT_P }, pad + 8.0 * sc, my + 4.0 * sc, tog_r.x - pad - 12.0 * sc, 16.0 * sc, 0);
                        text(g, &m.desc, 8.6 * sc, false, C_TEXT_M, pad + 8.0 * sc, my + 21.0 * sc, tog_r.x - pad - 12.0 * sc, 15.0 * sc, 0);
                        fill_rr(g, if m.enabled { C_ACCENT } else { C_TRACK }, tog_r.x, tog_r.y, tog_r.width, tog_r.height, 9.0 * sc);
                        let kx = if m.enabled { tog_r.x + tog_r.width - 15.0 * sc } else { tog_r.x + 3.0 * sc };
                        fill_circle(g, if m.enabled { 0xFF101010 } else { C_TEXT_W }, kx, tog_r.y + 3.0 * sc, 12.0 * sc, 12.0 * sc);
                        fill_rr(g, if hover == Hit::ModConfig(*idx) { C_BTN_HOV } else { C_BTN }, cfg_r.x, cfg_r.y, cfg_r.width, cfg_r.height, 4.0 * sc);
                        draw_icon_gear(g, cfg_r.x + cfg_r.width / 2.0, cfg_r.y + cfg_r.height / 2.0, 5.0 * sc, C_TEXT_S, 1.3 * sc);
                        fill_rr(g, if hover == Hit::ModDelete(*idx) { C_ON_R_BG } else { C_BTN }, del_r.x, del_r.y, del_r.width, del_r.height, 4.0 * sc);
                        draw_icon_trash(g, del_r.x + del_r.width / 2.0, del_r.y + del_r.height / 2.0, 4.8 * sc, if hover == Hit::ModDelete(*idx) { C_RED } else { C_TEXT_M }, 1.3 * sc);
                        my += 48.0 * sc;
                    }
                    // Small rounded square button with drawn plus icon (no text)
                    fill_rr(g, if hover == Hit::ModAdd { C_ON_G_BG } else { C_BTN }, b.mod_add.x, b.mod_add.y, b.mod_add.width, b.mod_add.height, 7.0 * sc);
                    stroke_rr(g, if hover == Hit::ModAdd { C_ON_G_BD } else { C_BORDER }, 1.0, b.mod_add.x, b.mod_add.y, b.mod_add.width, b.mod_add.height, 7.0 * sc);
                    draw_icon_plus(g, b.mod_add.x + b.mod_add.width / 2.0, b.mod_add.y + b.mod_add.height / 2.0, 5.5 * sc, C_ACCENT_HI, 1.8 * sc);
                }
            } else if s.active_tab == 5 {
                // Settings tab: 2x3 visual theme swatch picker (+ custom loader), Text Size, UI Size, Tabs Only, Reset
                text(g, "Themes", 9.6 * sc * tx_scale, true, th.text_m, pad + 2.0 * sc, body_top + 7.0 * sc, 120.0 * sc, 20.0 * sc, 0);
                fill_rr(g, if hover == Hit::SetThemeCustom { th.on_bg } else { th.btn }, b.set_custom.x, b.set_custom.y, b.set_custom.width, b.set_custom.height, 4.0 * sc);
                stroke_rr(g, th.border, 1.0, b.set_custom.x, b.set_custom.y, b.set_custom.width, b.set_custom.height, 4.0 * sc);
                draw_icon_plus(g, b.set_custom.x + b.set_custom.width / 2.0, b.set_custom.y + b.set_custom.height / 2.0, 4.2 * sc, th.accent_hi, 1.45 * sc);

                let short_names = ["Mono", "Lichess", "Duolingo", "Solar Dk", "Solar Lt", "Catpuc."];
                for i in 0..6 {
                    let rc = b.set_themes[i];
                    let tp = crate::theme::THEMES[i];
                    let active = s.custom_theme_path.is_empty() && s.theme_idx == i;
                    fill_rr(g, if active { th.on_bg } else if hover == Hit::SetTheme(i) { th.btn_hov } else { th.card }, rc.x, rc.y, rc.width, rc.height, 4.0 * sc);
                    stroke_rr(g, if active { tp.accent } else { th.border }, if active { 1.4 } else { 1.0 }, rc.x, rc.y, rc.width, rc.height, 4.0 * sc);
                    // Color swatch dot (bg + accent)
                    fill_circle(g, tp.bg, rc.x + 5.0 * sc, rc.y + 5.5 * sc, 11.0 * sc, 11.0 * sc);
                    fill_circle(g, tp.accent, rc.x + 7.5 * sc, rc.y + 8.0 * sc, 6.0 * sc, 6.0 * sc);
                    text(g, short_names[i], 8.6 * sc * tx_scale, active, if active { th.text_w } else { th.text_p }, rc.x + 19.0 * sc, rc.y, rc.width - 21.0 * sc, rc.height, 0);
                }

                // Text Size stepper
                fill_rr(g, th.card, pad, body_top + 90.0 * sc, fw - pad * 2.0, 32.0 * sc, 5.0 * sc);
                stroke_rr(g, th.border, 1.0, pad, body_top + 90.0 * sc, fw - pad * 2.0, 32.0 * sc, 5.0 * sc);
                text(g, "Text Size", 9.8 * sc * tx_scale, true, th.text_s, pad + 9.0 * sc, body_top + 90.0 * sc, 120.0 * sc, 32.0 * sc, 0);
                fill_rr(g, if hover == Hit::SetTextMinus { th.btn_hov } else { th.btn }, b.set_text_m.x, b.set_text_m.y, b.set_text_m.width, b.set_text_m.height, 4.0 * sc);
                text(g, "\u{2212}", 10.5 * sc, true, th.text_p, b.set_text_m.x, b.set_text_m.y, b.set_text_m.width, b.set_text_m.height, 1);
                text(g, &format!("{}%", s.text_pct), 9.4 * sc, true, th.accent_hi, b.set_text_m.x + 20.0 * sc, b.set_text_m.y, 42.0 * sc, b.set_text_m.height, 1);
                fill_rr(g, if hover == Hit::SetTextPlus { th.btn_hov } else { th.btn }, b.set_text_p.x, b.set_text_p.y, b.set_text_p.width, b.set_text_p.height, 4.0 * sc);
                text(g, "+", 10.5 * sc, true, th.text_p, b.set_text_p.x, b.set_text_p.y, b.set_text_p.width, b.set_text_p.height, 1);

                // Interface Size stepper
                fill_rr(g, th.card, pad, body_top + 126.0 * sc, fw - pad * 2.0, 32.0 * sc, 5.0 * sc);
                stroke_rr(g, th.border, 1.0, pad, body_top + 126.0 * sc, fw - pad * 2.0, 32.0 * sc, 5.0 * sc);
                text(g, "UI Size", 9.8 * sc * tx_scale, true, th.text_s, pad + 9.0 * sc, body_top + 126.0 * sc, 120.0 * sc, 32.0 * sc, 0);
                fill_rr(g, if hover == Hit::SetUiMinus { th.btn_hov } else { th.btn }, b.set_ui_m.x, b.set_ui_m.y, b.set_ui_m.width, b.set_ui_m.height, 4.0 * sc);
                text(g, "\u{2212}", 10.5 * sc, true, th.text_p, b.set_ui_m.x, b.set_ui_m.y, b.set_ui_m.width, b.set_ui_m.height, 1);
                text(g, &format!("{}%", s.ui_pct), 9.4 * sc, true, th.accent_hi, b.set_ui_m.x + 20.0 * sc, b.set_ui_m.y, 42.0 * sc, b.set_ui_m.height, 1);
                fill_rr(g, if hover == Hit::SetUiPlus { th.btn_hov } else { th.btn }, b.set_ui_p.x, b.set_ui_p.y, b.set_ui_p.width, b.set_ui_p.height, 4.0 * sc);
                text(g, "+", 10.5 * sc, true, th.text_p, b.set_ui_p.x, b.set_ui_p.y, b.set_ui_p.width, b.set_ui_p.height, 1);

                // Supported Tabs Only toggle
                fill_rr(g, th.card, pad, body_top + 162.0 * sc, fw - pad * 2.0, 32.0 * sc, 5.0 * sc);
                stroke_rr(g, th.border, 1.0, pad, body_top + 162.0 * sc, fw - pad * 2.0, 32.0 * sc, 5.0 * sc);
                text(g, "Chess Tabs Only", 9.8 * sc * tx_scale, true, th.text_s, pad + 9.0 * sc, body_top + 162.0 * sc, 180.0 * sc, 32.0 * sc, 0);
                fill_rr(g, if s.supported_tabs_only { th.accent } else { th.track }, b.set_tabs_only.x, b.set_tabs_only.y, b.set_tabs_only.width, b.set_tabs_only.height, 9.0 * sc);
                let st_kx = if s.supported_tabs_only { b.set_tabs_only.x + b.set_tabs_only.width - 15.0 * sc } else { b.set_tabs_only.x + 3.0 * sc };
                fill_circle(g, if s.supported_tabs_only { ink } else { C_TEXT_W }, st_kx, b.set_tabs_only.y + 3.0 * sc, 12.0 * sc, 12.0 * sc);

                // Customizable hotkey toggles (click to rebind; Esc cancels)
                for (idx, code, lbl, rc, hit, row_y) in [
                    (0usize, s.hotkey_ui, "Toggle UI", b.set_hotkey_ui, Hit::SetHotkeyUi, body_top + 198.0 * sc),
                    (1usize, s.hotkey_pause, "Pause", b.set_hotkey_pause, Hit::SetHotkeyPause, body_top + 234.0 * sc),
                    (2usize, s.hotkey_hide, "Panic Hide", b.set_hotkey_hide, Hit::SetHotkeyHide, body_top + 270.0 * sc),
                ] {
                    let pending = s.bind_pending == idx;
                    fill_rr(g, th.card, pad, row_y, fw - pad * 2.0, 32.0 * sc, 5.0 * sc);
                    stroke_rr(g, th.border, 1.0, pad, row_y, fw - pad * 2.0, 32.0 * sc, 5.0 * sc);
                    text(g, lbl, 9.8 * sc * tx_scale, true, th.text_s, pad + 9.0 * sc, row_y, 120.0 * sc, 32.0 * sc, 0);
                    fill_rr(g, if pending { th.on_bg } else if hover == hit { th.btn_hov } else { th.btn }, rc.x, rc.y, rc.width, rc.height, 4.0 * sc);
                    stroke_rr(g, if pending || hover == hit { th.accent } else { th.border }, 1.0, rc.x, rc.y, rc.width, rc.height, 4.0 * sc);
                    if pending {
                        text(g, "Press key\u{2026}", 8.4 * sc, true, th.accent_hi, rc.x, rc.y, rc.width, rc.height, 1);
                    } else {
                        text(g, &hotkey_label(code), 9.2 * sc * tx_scale, true, th.accent_hi, rc.x, rc.y, rc.width, rc.height, 1);
                    }
                }

                // Display selector
                let y0 = body_top + 306.0 * sc;
                let mode = crate::display::mode();
                text(g, "Display", 10.0 * sc * tx_scale, true, th.text_p, pad, y0, 55.0 * sc, 32.0 * sc, 0);
                for (i, rc) in b.set_display.iter().enumerate() {
                    let active = mode == i;
                    let color = if active { th.accent } else if hover == Hit::SetDisplay(i) { th.btn_hov } else { th.btn };
                    fill_rr(g, color, rc.x, rc.y, rc.width, rc.height, 5.0 * sc);
                    text(g, crate::display::LABELS[i], 9.6 * sc * tx_scale, true, if active { ink } else { th.text_p }, rc.x, rc.y, rc.width, rc.height, 1);
                }

                // Stockfish path (only relevant in stockfish mode)
                let path_y = body_top + 342.0 * sc;
                let sf_lbl = if s.stockfish_path.trim().is_empty() {
                    "Not set"
                } else {
                    std::path::Path::new(&s.stockfish_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Path set")
                };
                fill_rr(g, th.card, pad, path_y, fw - pad * 2.0, 32.0 * sc, 5.0 * sc);
                stroke_rr(g, th.border, 1.0, pad, path_y, fw - pad * 2.0, 32.0 * sc, 5.0 * sc);
                text(g, "Stockfish Path", 9.6 * sc * tx_scale, true, th.text_s, pad + 9.0 * sc, path_y + 2.0 * sc, b.set_sf_path.x - pad - 14.0 * sc, 15.0 * sc, 0);
                text(g, sf_lbl, 8.2 * sc, false, th.text_m, pad + 9.0 * sc, path_y + 16.0 * sc, b.set_sf_path.x - pad - 14.0 * sc, 13.0 * sc, 0);
                fill_rr(g, if hover == Hit::SetStockfishPath { th.btn_hov } else { th.btn }, b.set_sf_path.x, b.set_sf_path.y, b.set_sf_path.width, b.set_sf_path.height, 4.0 * sc);
                stroke_rr(g, if hover == Hit::SetStockfishPath { th.accent } else { th.border }, 1.0, b.set_sf_path.x, b.set_sf_path.y, b.set_sf_path.width, b.set_sf_path.height, 4.0 * sc);
                text(g, "Select\u{2026}", 9.0 * sc, true, th.text_s, b.set_sf_path.x, b.set_sf_path.y, b.set_sf_path.width, b.set_sf_path.height, 1);

                let rc = b.reset_colors;
                fill_rr(g, th.card, pad, rc.y - 5.0 * sc, fw - pad * 2.0, 35.0 * sc, 6.0 * sc);
                text(g, "Arrow colors", 9.6 * sc * tx_scale, true, th.text_s, pad + 9.0 * sc, rc.y, 100.0 * sc, rc.height, 0);
                let palette = s.arrow_palette(true);
                for (i, swatch) in b.arrow_colors.iter().enumerate() {
                    let rgb = palette[i];
                    let light = ((rgb >> 16) * 299 + ((rgb >> 8) & 255) * 587 + (rgb & 255) * 114) > 140000;
                    fill_rr(g, 0xFF000000 | rgb, swatch.x, swatch.y, swatch.width, swatch.height, 5.0 * sc);
                    stroke_rr(g, if hover == Hit::SetArrowColor(i) { th.accent_hi } else { th.text_m }, 1.0,
                        swatch.x, swatch.y, swatch.width, swatch.height, 5.0 * sc);
                    text(g, &format!("{}", i + 1), 10.0 * sc * tx_scale, true, if light { 0xFF101010 } else { 0xFFFFFFFF },
                        swatch.x, swatch.y, swatch.width, swatch.height, 1);
                }
                fill_rr(g, if hover == Hit::ResetArrowColors { th.btn_hov } else { th.btn }, rc.x, rc.y, rc.width, rc.height, 5.0 * sc);
                text(g, "Reset", 9.2 * sc * tx_scale, true, th.text_p, rc.x, rc.y, rc.width, rc.height, 1);

                // Reset Settings
                fill_rr(g, if hover == Hit::SetReset { th.btn_hov } else { th.btn }, b.set_reset.x, b.set_reset.y, b.set_reset.width, b.set_reset.height, 5.0 * sc);
                stroke_rr(g, th.border, 1.0, b.set_reset.x, b.set_reset.y, b.set_reset.width, b.set_reset.height, 5.0 * sc);
                text(g, "Reset Settings", 9.8 * sc * tx_scale, true, th.text_s, b.set_reset.x, b.set_reset.y, b.set_reset.width, b.set_reset.height, 1);
            } else if s.picker_open {
                for (cat, lbl, rc, h) in [
                    (Category::Gambit, "Gambit (20)", b.pk_gambit, Hit::PkGambit),
                    (Category::Defense, "Defense (20)", b.pk_defense, Hit::PkDefense),
                    (Category::Strategy, "Strategy (20)", b.pk_strategy, Hit::PkStrategy),
                ] {
                    let on = s.book_cat == cat;
                    fill_rr(g, if on { C_ON_G_BG } else if hover == h { C_BTN_HOV } else { C_BTN }, rc.x, rc.y, rc.width, rc.height, 4.0 * sc);
                    stroke_rr(g, if on { C_ON_G_BD } else { C_BORDER }, 1.0, rc.x, rc.y, rc.width, rc.height, 4.0 * sc);
                    text(g, lbl, 9.5 * sc, true, if on { C_ACCENT_HI } else { C_TEXT_S }, rc.x, rc.y, rc.width, rc.height, 1);
                }
                let auto_on = s.book_cat == Category::Auto;
                fill_rr(g, if auto_on { C_ON_G_BG } else if hover == Hit::PkAuto { C_BTN_HOV } else { C_BTN }, b.pk_auto.x, b.pk_auto.y, b.pk_auto.width, b.pk_auto.height, 4.0 * sc);
                stroke_rr(g, if auto_on { C_ON_G_BD } else { C_BORDER }, 1.0, b.pk_auto.x, b.pk_auto.y, b.pk_auto.width, b.pk_auto.height, 4.0 * sc);
                text(g, "Engine Best (No Book Override)", 9.5 * sc, true, if auto_on { C_ACCENT_HI } else { C_TEXT_S }, b.pk_auto.x, b.pk_auto.y, b.pk_auto.width, b.pk_auto.height, 1);
                let items = openings::list(s.book_cat);
                for i in 0..20 {
                    let on = s.book_cat != Category::Auto && s.book_idx == i;
                    let rc = b.pk_items[i];
                    fill_rr(g, if on { C_ON_G_BG } else if hover == Hit::PkItem(i) { C_BTN_HOV } else { C_BTN }, rc.x, rc.y, rc.width, rc.height, 3.0 * sc);
                    stroke_rr(g, if on { C_ON_G_BD } else { C_BORDER }, 1.0, rc.x, rc.y, rc.width, rc.height, 3.0 * sc);
                    text(g, items[i].name, 8.8 * sc, on, if on { C_ACCENT_HI } else { C_TEXT_P }, rc.x + 4.0 * sc, rc.y, rc.width - 8.0 * sc, rc.height, 0);
                }
            } else {
                for (on, lbl, rc, h, obg, obd, otx) in [
                    (s.show_opp, "Opp Arrows", b.opp, Hit::OppToggle, C_ON_O_BG, C_ON_O_BD, C_ORANGE),
                    (s.show_arrows, "Arrows", b.arrows, Hit::ArrowsToggle, th.on_bg, th.accent, th.accent_hi),
                    (s.hide_shot, "Hide Shot", b.shot, Hit::HideShot, C_ON_R_BG, C_ON_R_BD, C_RED),
                    (s.hide_rec, "Hide Rec", b.rec, Hit::HideRec, C_ON_R_BG, C_ON_R_BD, C_RED),
                ] {
                    fill_rr(g, if on { obg } else if hover == h { th.btn_hov } else { th.card }, rc.x, rc.y, rc.width, rc.height, 6.0 * sc);
                    stroke_rr(g, if on { obd } else { th.border }, 1.0, rc.x, rc.y, rc.width, rc.height, 6.0 * sc);
                    text(g, lbl, 9.6 * sc * tx_scale, true, if on { otx } else { th.text_s }, rc.x + 10.0 * sc, rc.y, rc.width - 42.0 * sc, rc.height, 0);
                    // Mini pill switch
                    let sw_w = 24.0 * sc;
                    let sw_h = 12.0 * sc;
                    let sw_x = rc.x + rc.width - sw_w - 7.0 * sc;
                    let sw_y = rc.y + (rc.height - sw_h) / 2.0;
                    fill_rr(g, if on { otx } else { th.track }, sw_x, sw_y, sw_w, sw_h, 6.0 * sc);
                    let kx = if on { sw_x + sw_w - 10.0 * sc } else { sw_x + 2.0 * sc };
                    fill_circle(g, if on { ink } else { C_TEXT_W }, kx, sw_y + 2.0 * sc, 8.0 * sc, 8.0 * sc);
                }

                let mut y = body_top + ctrl_h + 5.0 * sc;
                line(g, th.div, 1.0, 0.0, y, fw, y);
                if s.show_eval {
                    let bar_h = 6.0 * sc;
                    let ex = pad;
                    let ew = fw - pad * 2.0;
                    let ey = y + 4.0 * sc;
                    fill_rr(g, 0xFF181818, ex, ey, ew, bar_h, 3.0 * sc);
                    let w_pct = (s.eval_white_pct / 100.0).clamp(0.04, 0.96) as f32;
                    fill_rr(g, 0xFFF6F6F6, ex, ey, ew * w_pct, bar_h, 3.0 * sc);
                    line(g, th.accent, 1.2 * sc, ex + ew * 0.5, ey - 1.0 * sc, ex + ew * 0.5, ey + bar_h + 1.0 * sc);
                    y += bar_h + 9.0 * sc;
                }
                if !s.opp_notify.is_empty() && s.enabled {
                    fill_rr(g, C_ON_O_BG, pad, y + 2.0 * sc, fw - pad * 2.0, 22.0 * sc, 5.0 * sc);
                    stroke_rr(g, C_ON_O_BD, 0.9, pad, y + 2.0 * sc, fw - pad * 2.0, 22.0 * sc, 5.0 * sc);
                    text(g, &s.opp_notify, 9.4 * sc * tx_scale, true, C_ORANGE, pad + 8.0 * sc, y + 2.0 * sc, fw - pad * 2.0 - 16.0 * sc, 22.0 * sc, 0);
                    y += 28.0 * sc;
                }
                if !s.enabled || s.rows.is_empty() {
                    let msg = if !s.enabled { "Cheats paused \u{2014} enable in Home tab" } else if s.status.is_empty() { "Analysing position\u{2026}" } else { &s.status };
                    text(g, msg, 10.0 * sc * tx_scale, false, th.text_m, pad, y + 9.0 * sc, fw - pad * 2.0, 22.0 * sc, 0);
                } else {
                    text(g, &s.subtitle, 8.8 * sc, true, th.text_m, pad, y + 3.0 * sc, 160.0 * sc, 14.0 * sc, 0);
                    text(g, "WIN %", 8.8 * sc, true, th.text_m, fw - pad - 50.0 * sc, y + 3.0 * sc, 50.0 * sc, 14.0 * sc, 2);
                    y += 19.0 * sc;
                    for r in &s.rows {
                        let has_pv = s.show_pv && !r.pv.is_empty();
                        let rh = if has_pv { 46.0 * sc } else { 32.0 * sc };
                        fill_rr(g, if r.best { th.on_bg } else { th.card }, pad - 2.0 * sc, y + 1.5 * sc, fw - pad * 2.0 + 4.0 * sc, rh - 3.0 * sc, 6.0 * sc);
                        stroke_rr(g, if r.best { th.accent } else { th.border }, if r.best { 1.1 } else { 0.85 }, pad - 2.0 * sc, y + 1.5 * sc, fw - pad * 2.0 + 4.0 * sc, rh - 3.0 * sc, 6.0 * sc);
                        fill_rr(g, if r.best { th.accent } else { th.btn_hov }, pad + 4.0 * sc, y + 6.0 * sc, 17.0 * sc, 16.0 * sc, 4.0 * sc);
                        text(g, &format!("{}", r.rank), 9.0 * sc, true, if r.best { ink } else { th.text_s }, pad + 4.0 * sc, y + 6.0 * sc, 17.0 * sc, 16.0 * sc, 1);
                        text(g, &r.mv, 12.2 * sc * tx_scale, true, if r.best { th.accent_hi } else { th.text_p }, pad + 26.0 * sc, y + 4.0 * sc, 120.0 * sc, 19.0 * sc, 0);
                        text(g, &r.eval, 10.2 * sc, true, th.text_s, fw - pad - 92.0 * sc, y + 4.0 * sc, 50.0 * sc, 19.0 * sc, 2);
                        text(g, &r.pct, 10.2 * sc, true, th.text_p, fw - pad - 39.0 * sc, y + 4.0 * sc, 35.0 * sc, 19.0 * sc, 2);
                        let p_val = r.pct.trim_end_matches('%').parse::<f32>().unwrap_or(50.0).clamp(0.0, 100.0) / 100.0;
                        fill_rr(g, th.track, pad + 26.0 * sc, y + 24.5 * sc, fw - pad * 2.0 - 30.0 * sc, 3.0 * sc, 1.5 * sc);
                        fill_rr(g, if r.best { th.accent } else { C_SLATE }, pad + 26.0 * sc, y + 24.5 * sc, (fw - pad * 2.0 - 30.0 * sc) * p_val, 3.0 * sc, 1.5 * sc);
                        if has_pv {
                            text(g, &r.pv, 8.8 * sc, false, th.text_m, pad + 26.0 * sc, y + 28.0 * sc, fw - pad * 2.0 - 30.0 * sc, 14.0 * sc, 0);
                        }
                        y += rh;
                    }
                }

                let fy = b.best.y - 7.0 * sc;
                line(g, th.div, 1.0, 0.0, fy, fw, fy);
                let auto = if s.adaptive { format!("Human Auto · {}", s.effective_elo) } else { "Human · Auto".into() };
                for (rc, level) in b.levels.iter().zip(crate::engine::LEVELS) {
                    let active = !s.adaptive && s.human_elo == level;
                    let label = if level == 0 { "Stockfish".to_owned() } else { level.to_string() };
                    let color = if active { th.accent } else if hover == Hit::Level(level) { th.btn_hov } else { th.btn };
                    fill_rr(g, color, rc.x, rc.y, rc.width, rc.height, 5.0 * sc);
                    text(g, &label, 10.5 * sc * tx_scale, true, if active { ink } else { th.text_p }, rc.x, rc.y, rc.width, rc.height, 1);
                }
                let d_lbl = format!("D:{}", s.depth);
                let p_lbl = format!("{} \u{25BE}", openings::label(s.book_cat, s.book_idx));
                for (on, lbl, rc, h) in [
                    (s.adaptive, auto.as_str(), b.adaptive, Hit::Adaptive),
                    (s.best_only, "Best", b.best, Hit::BestOnly),
                    (s.show_pv, "PV", b.pv, Hit::Pv),
                    (s.show_eval, "Eval", b.eval, Hit::EvalBar),
                    (false, d_lbl.as_str(), b.depth, Hit::Depth),
                    (false, "FEN", b.fen, Hit::CopyFen),
                    (s.book_cat != Category::Auto, p_lbl.as_str(), b.picker, Hit::PickerBtn),
                ] {
                    fill_rr(g, if on { th.on_bg } else if hover == h { th.btn_hov } else { th.btn }, rc.x, rc.y, rc.width, rc.height, 5.0 * sc);
                    stroke_rr(g, if on { th.accent } else { th.border }, 1.0, rc.x, rc.y, rc.width, rc.height, 5.0 * sc);
                    text(g, lbl, 9.2 * sc, true, if on { th.accent_hi } else { th.text_s }, rc.x, rc.y, rc.width, rc.height, 1);
                }
                if !s.note.is_empty() {
                    text(g, &s.note, 9.2 * sc, false, th.text_m, pad, b.levels[10].y + b.levels[10].height + 4.0 * sc, fw - pad * 2.0, 16.0 * sc, 0);
                }
            }
        }
        present(hwnd, surf.dc, scr, pw, ph);
    }
    ReleaseDC(null_mut(), scr);
}

pub unsafe fn render_fab(surf: &mut Surface, hwnd: HWND, s: &UiState, d_scale: f64, hover: bool, show_ok: bool, moved: bool) {
    let sz = (FAB_SZ as f64 * d_scale).round() as i32;
    if !show_ok || !s.fab_visible || sz <= 0 {
        ShowWindow(hwnd, SW_HIDE);
        return;
    }
    let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
    let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
    let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
    let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
    if !moved {
        let fx = ((s.fab_x * d_scale).round() as i32).clamp(vx, (vx + vw - sz).max(vx));
        let fy = ((s.fab_y * d_scale).round() as i32).clamp(vy, (vy + vh - sz).max(vy));
        SetWindowPos(hwnd, HWND_TOPMOST, fx, fy, sz, sz, SWP_NOACTIVATE);
    } else {
        let mut cur = RECT::default();
        GetWindowRect(hwnd, &mut cur);
        if (cur.right - cur.left) != sz || (cur.bottom - cur.top) != sz {
            SetWindowPos(hwnd, HWND_TOPMOST, cur.left, cur.top, sz, sz, SWP_NOACTIVATE);
        }
    }
    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    let scr = GetDC(null_mut());
    if surf.ensure(scr, sz, sz) {
        if let Some(gp) = mk_gp(surf) {
            let g = gp.0;
            GdipGraphicsClear(g, 0x00000000);
            // Pure floating icon — zero outer container/border
            let fsz = sz as f32;
            let pad_i = (if hover { 1.0 } else { 2.5 }) * d_scale as f32;
            draw_unchess_logo(g, pad_i, pad_i, fsz - pad_i * 2.0, s.enabled);
        }
        present(hwnd, surf.dc, scr, sz, sz);
    }
    ReleaseDC(null_mut(), scr);
}

#[cfg(test)]
mod arrow_tests {
    use super::*;

    #[test]
    fn auto_play_fits_its_own_tab() {
        let mut s = UiState::default();
        s.active_tab = 3;
        for scale in [0.8,1.,1.3] {
            let h = panel_height_css(&s)*scale;
            let b = compute_hits(&s,PANEL_W*scale,scale,h);
            for (i,r) in b.play.iter().enumerate() {
                assert!(r.y >= (HEAD_H+TABS_H)*scale);
                for prev in &b.play[..i] {
                    assert!(prev.x + prev.width <= r.x || prev.y + prev.height <= r.y);
                }
                assert!(r.x + r.width <= PANEL_W*scale && r.y + r.height <= h);
            }
        }
    }

    #[test]
    fn custom_colors_override_only_the_selected_rank_and_reset_to_active_theme() {
        let mut s = UiState::default();
        assert_eq!(s.arrow_palette(true), [0xFFFFFF, 0x242424, 0xABABAB]);
        s.arrow_colors[1] = Some(0x123456);
        assert_eq!(s.arrow_palette(true), [0xFFFFFF, 0x123456, 0xABABAB]);
        s.theme_idx = 1;
        let theme = crate::theme::get(1);
        assert_eq!(s.arrow_palette(false)[1], 0x123456);
        s.arrow_colors = [None; 3];
        assert_eq!(s.arrow_palette(true), [theme.accent_hi, theme.btn, theme.text_m].map(|c| c & 0xFFFFFF));
    }

    #[test]
    fn arrow_controls_do_not_overlap_the_other_settings() {
        let mut state = UiState::default();
        state.active_tab = 5;
        for scale in [0.8, 1., 1.3, 2.] {
            let b = compute_hits(&state, PANEL_W * scale, scale, panel_height_css(&state) * scale);
            let mut right = 0.;
            for rc in b.arrow_colors.iter().chain([&b.reset_colors]) {
                assert!(rc.x > right && rc.x + rc.width < PANEL_W * scale);
                assert!(rc.y > b.set_sf_path.y + b.set_sf_path.height);
                assert!(rc.y + rc.height < b.set_reset.y);
                right = rc.x + rc.width;
            }
        }
    }
}
