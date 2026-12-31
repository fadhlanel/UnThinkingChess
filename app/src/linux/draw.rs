//! Render one panel frame. Each control registers its own clickable area.
use super::panel::Action;
use crate::{display, theme::Theme};
use fontdue::Font;
use tiny_skia::{Color, FillRule, FilterQuality, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

pub type Rect = [i32; 4];
pub const WIDTH: i32 = 346;
pub const PAD: i32 = 12;
pub const BODY: i32 = WIDTH - 2 * PAD;

pub struct Assets {
    regular: Font,
    bold: Font,
    logo: Pixmap,
}

impl Assets {
    pub fn load() -> Result<Self, String> {
        Ok(Self {
            regular: Font::from_bytes(display::REGULAR, Default::default())?,
            bold: Font::from_bytes(display::BOLD, Default::default())?,
            logo: Pixmap::decode_png(include_bytes!("../../../assets/unthinkingchess.png"))
                .map_err(|e| e.to_string())?,
        })
    }
}

pub struct Frame<'a> {
    pub image: Pixmap,
    pub hits: Vec<(Action, Rect)>,
    pub th: Theme,
    pub hover: Option<Action>,
    assets: &'a Assets,
}

fn rgb(c: u32) -> Color {
    Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255)
}

impl<'a> Frame<'a> {
    pub fn new(assets: &'a Assets, th: Theme, height: i32, hover: Option<Action>) -> Self {
        let mut image = Pixmap::new(WIDTH as u32, height as u32).unwrap();
        image.fill(rgb(th.bg));
        Self { image, hits: vec![], th, hover, assets }
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<Action> {
        self.hits.iter().find(|(_, [l, t, w, h])| x >= *l && x < l + w && y >= *t && y < t + h).map(|(a, _)| *a)
    }

    pub fn logo(&mut self) {
        let scale = 26.0 / self.assets.logo.width() as f32;
        let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
        self.image.draw_pixmap(
            0,
            0,
            self.assets.logo.as_ref(),
            &paint,
            Transform::from_row(scale, 0., 0., scale, PAD as f32, 10.),
            None,
        );
    }

    pub fn fill(&mut self, [x, y, w, h]: Rect, radius: i32, color: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let r = radius.min(w / 2).min(h / 2) as f32;
        let (l, t, b, u) = (x as f32, y as f32, (y + h) as f32, (x + w) as f32);
        let mut p = PathBuilder::new();
        p.move_to(l + r, t);
        p.line_to(u - r, t);
        p.quad_to(u, t, u, t + r);
        p.line_to(u, b - r);
        p.quad_to(u, b, u - r, b);
        p.line_to(l + r, b);
        p.quad_to(l, b, l, b - r);
        p.line_to(l, t + r);
        p.quad_to(l, t, l + r, t);
        p.close();
        let mut paint = Paint::default();
        paint.set_color(rgb(color));
        self.image.fill_path(&p.finish().unwrap(), &paint, FillRule::Winding, Transform::identity(), None);
    }

    pub fn card(&mut self, rect: Rect, bg: u32, edge: u32) {
        let [x, y, w, h] = rect;
        self.fill(rect, 6, edge);
        self.fill([x + 1, y + 1, w - 2, h - 2], 5, bg);
    }

    pub fn icon(&mut self, x: i32, y: i32, points: &[(i32, i32)], color: u32, solid: bool) {
        let mut p = PathBuilder::new();
        for (i, (dx, dy)) in points.iter().enumerate() {
            let (a, b) = ((x + dx) as f32, (y + dy) as f32);
            if i == 0 {
                p.move_to(a, b);
            } else {
                p.line_to(a, b);
            }
        }
        let mut paint = Paint::default();
        paint.set_color(rgb(color));
        if solid {
            p.close();
            self.image.fill_path(&p.finish().unwrap(), &paint, FillRule::Winding, Transform::identity(), None);
        } else {
            let stroke = Stroke {
                width: 1.6,
                line_join: tiny_skia::LineJoin::Round,
                line_cap: tiny_skia::LineCap::Round,
                ..Default::default()
            };
            self.image.stroke_path(&p.finish().unwrap(), &paint, &stroke, Transform::identity(), None);
        }
    }

    pub fn text(&mut self, [x, y, w, h]: Rect, text: &str, size: f32, bold: bool, color: u32, align: i32) {
        let font = if bold { &self.assets.bold } else { &self.assets.regular };
        let width: f32 = text.chars().map(|c| font.metrics(c, size).advance_width).sum();
        let mut pen = x as f32 + (w as f32 - width).max(0.) * align as f32 * 0.5;
        let baseline = y + (h as f32 * 0.5 + size * 0.35).round() as i32;
        let height = self.image.height() as i32;
        let pixels = self.image.data_mut();
        for ch in text.chars() {
            if pen >= (x + w) as f32 {
                break;
            }
            let (m, coverage) = font.rasterize(ch, size);
            let x0 = pen.round() as i32 + m.xmin;
            let y0 = baseline - m.height as i32 - m.ymin;
            for (i, alpha) in coverage.into_iter().enumerate() {
                if alpha == 0 {
                    continue;
                }
                let px = x0 + (i % m.width) as i32;
                let py = y0 + (i / m.width) as i32;
                if px < x.max(0) || px >= (x + w).min(WIDTH) || py < 0 || py >= height {
                    continue;
                }
                let offset = ((py * WIDTH + px) * 4) as usize;
                let a = alpha as u32;
                for (j, shift) in [16, 8, 0].into_iter().enumerate() {
                    let dst = &mut pixels[offset + j];
                    *dst = (((color >> shift & 255) * a + *dst as u32 * (255 - a)) / 255) as u8;
                }
            }
            pen += m.advance_width;
        }
    }

    pub fn button(&mut self, action: Action, rect: Rect, name: &str, active: bool) {
        self.hits.push((action, rect));
        let t = self.th;
        let bg = if active {
            t.on_bg
        } else if self.hover == Some(action) {
            t.btn_hov
        } else {
            t.btn
        };
        self.card(rect, bg, if active { t.accent } else { t.border });
        self.text(rect, name, 12., true, if active { t.accent_hi } else { t.text_p }, 1);
    }

    pub fn toggle(&mut self, action: Action, rect: Rect, name: &str, on: bool) {
        self.hits.push((action, rect));
        let t = self.th;
        let [x, y, w, h] = rect;
        let bg = if on {
            t.on_bg
        } else if self.hover == Some(action) {
            t.btn_hov
        } else {
            t.card
        };
        self.card(rect, bg, if on { t.accent } else { t.border });
        self.text([x + 10, y, w - 50, h], name, 12., true, if on { t.accent_hi } else { t.text_s }, 0);
        self.fill([x + w - 35, y + h / 2 - 7, 26, 14], 7, if on { t.accent } else { t.track });
        self.fill([x + w - if on { 21 } else { 33 }, y + h / 2 - 5, 10, 10], 5, if on { t.bg } else { 0xFFFFFF });
    }
}
