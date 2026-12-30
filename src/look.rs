//! Colours, fonts, icons and small controls.

use crate::layout::{Face, DIM, TEXT, TITLE};
use egui::{pos2, vec2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Ui};
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(12, 13, 14);
pub const GRID: Color32 = Color32::from_rgb(27, 29, 31);
pub const GRID2: Color32 = Color32::from_rgb(38, 41, 44);
pub const BAR: Color32 = Color32::from_rgb(17, 18, 20);
pub const TILE: Color32 = Color32::from_rgb(20, 22, 24);
pub const STRIP: Color32 = Color32::from_rgb(29, 32, 35);
pub const EDGE: Color32 = Color32::from_rgb(58, 63, 67);
pub const EDGE_HOT: Color32 = Color32::from_rgb(118, 124, 128);
pub const ACCENT: Color32 = Color32::from_rgb(203, 178, 118);
pub const GOOD: Color32 = Color32::from_rgb(96, 170, 96);
pub const BAD: Color32 = Color32::from_rgb(214, 92, 78);

/// Colours for groups on the grid; index 0 means "no colour".
pub const ZONES: [Color32; 9] = [
    Color32::TRANSPARENT,
    Color32::from_rgb(158, 58, 48),
    Color32::from_rgb(184, 108, 40),
    Color32::from_rgb(176, 156, 56),
    Color32::from_rgb(84, 134, 62),
    Color32::from_rgb(46, 130, 124),
    Color32::from_rgb(54, 108, 168),
    Color32::from_rgb(116, 82, 158),
    Color32::from_rgb(118, 124, 128),
];
pub const INKS: [[u8; 3]; 6] = [[216, 213, 198], [226, 98, 82], [232, 176, 74], [124, 192, 98], [106, 170, 226], [184, 142, 220]];
pub const SIZES: [(&str, f32); 4] = [("S", 14.0), ("M", 22.0), ("L", 36.0), ("XL", 64.0)];

pub fn setup(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    let base = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let add = |f: &mut FontDefinitions, face: Face, files: &[&str]| {
        let mut list = vec![];
        for n in files {
            if !f.font_data.contains_key(*n) {
                let Ok(d) = std::fs::read(format!("{dir}\\Fonts\\{n}")) else { continue };
                let mut d = FontData::from_owned(d);
                if *n == "bahnschrift.ttf" {
                    // Sits higher in its line than other fonts.
                    d.tweak.y_offset_factor = 0.1;
                }
                f.font_data.insert(n.to_string(), Arc::new(d));
            }
            list.push(n.to_string());
        }
        list.extend(base.iter().cloned());
        f.families.insert(face.family(), list);
    };
    add(&mut f, Face::Regular, &["segoeui.ttf", "seguisym.ttf"]);
    add(&mut f, Face::Bold, &["seguisb.ttf", "segoeuib.ttf", "seguisym.ttf"]);
    add(&mut f, Face::Italic, &["segoeuii.ttf", "segoeui.ttf"]);
    add(&mut f, Face::BoldItalic, &["segoeuiz.ttf", "segoeuib.ttf"]);
    add(&mut f, Face::Head, &["bahnschrift.ttf", "seguisb.ttf"]);
    ctx.set_fonts(f);
    ctx.set_theme(egui::Theme::Dark);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = BAR;
        v.extreme_bg_color = Color32::from_rgb(10, 11, 12);
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = Color32::from_rgb(84, 76, 54);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.widgets.hovered.corner_radius = CornerRadius::ZERO;
        v.widgets.inactive.corner_radius = CornerRadius::ZERO;
        v.widgets.active.corner_radius = CornerRadius::ZERO;
        v.window_corner_radius = CornerRadius::ZERO;
        v.menu_corner_radius = CornerRadius::ZERO;
        s.interaction.tooltip_delay = 0.4;
    });
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icon {
    Search,
    Brush,
    Text,
    Map,
    Pin,
    Min,
    Max,
    Restore,
    Close,
    Plus,
    Down,
    Trash,
    Check,
    Frame,
    Tidy,
    Eye,
    NoEye,
    Left,
    Right,
}

pub fn icon(p: &Painter, r: Rect, i: Icon, c: Color32) {
    let s = r.width().min(r.height());
    let o = r.center() - vec2(s, s) * 0.5;
    let at = |x: f32, y: f32| o + vec2(x, y) * s;
    let st = Stroke::new((s * 0.085).max(1.0), c);
    let line = |a: Pos2, b: Pos2| {
        p.line_segment([a, b], st);
    };
    let path = |v: Vec<Pos2>| {
        p.add(egui::Shape::line(v, st));
    };
    match i {
        Icon::Search => {
            p.circle_stroke(at(0.43, 0.43), s * 0.27, st);
            line(at(0.63, 0.63), at(0.86, 0.86));
        }
        Icon::Brush => {
            path(vec![at(0.84, 0.14), at(0.46, 0.54)]);
            path(vec![at(0.36, 0.52), at(0.50, 0.66), at(0.40, 0.84), at(0.14, 0.86), at(0.24, 0.72), at(0.26, 0.58), at(0.36, 0.52)]);
        }
        Icon::Text => {
            path(vec![at(0.2, 0.32), at(0.2, 0.2), at(0.8, 0.2), at(0.8, 0.32)]);
            line(at(0.5, 0.2), at(0.5, 0.82));
            line(at(0.38, 0.82), at(0.62, 0.82));
        }
        Icon::Map => {
            path(vec![at(0.12, 0.26), at(0.38, 0.16), at(0.62, 0.28), at(0.88, 0.18), at(0.88, 0.74), at(0.62, 0.84), at(0.38, 0.72), at(0.12, 0.82), at(0.12, 0.26)]);
            line(at(0.38, 0.16), at(0.38, 0.72));
            line(at(0.62, 0.28), at(0.62, 0.84));
        }
        Icon::Pin => {
            path(vec![at(0.32, 0.16), at(0.68, 0.16)]);
            path(vec![at(0.39, 0.16), at(0.36, 0.44), at(0.24, 0.58), at(0.76, 0.58), at(0.64, 0.44), at(0.61, 0.16)]);
            line(at(0.5, 0.58), at(0.5, 0.88));
        }
        Icon::Min => line(at(0.22, 0.52), at(0.78, 0.52)),
        Icon::Max => {
            p.rect_stroke(Rect::from_min_max(at(0.24, 0.24), at(0.76, 0.76)), 0.0, st, StrokeKind::Middle);
        }
        Icon::Restore => {
            p.rect_stroke(Rect::from_min_max(at(0.2, 0.34), at(0.66, 0.8)), 0.0, st, StrokeKind::Middle);
            path(vec![at(0.36, 0.34), at(0.36, 0.2), at(0.8, 0.2), at(0.8, 0.64), at(0.66, 0.64)]);
        }
        Icon::Close => {
            line(at(0.24, 0.24), at(0.76, 0.76));
            line(at(0.76, 0.24), at(0.24, 0.76));
        }
        Icon::Plus => {
            line(at(0.5, 0.22), at(0.5, 0.78));
            line(at(0.22, 0.5), at(0.78, 0.5));
        }
        Icon::Down => path(vec![at(0.26, 0.4), at(0.5, 0.64), at(0.74, 0.4)]),
        Icon::Trash => {
            line(at(0.18, 0.28), at(0.82, 0.28));
            path(vec![at(0.28, 0.28), at(0.32, 0.84), at(0.68, 0.84), at(0.72, 0.28)]);
            path(vec![at(0.4, 0.28), at(0.4, 0.16), at(0.6, 0.16), at(0.6, 0.28)]);
        }
        Icon::Check => path(vec![at(0.18, 0.52), at(0.42, 0.76), at(0.84, 0.26)]),
        Icon::Frame => {
            p.rect_stroke(Rect::from_min_max(at(0.16, 0.24), at(0.84, 0.76)), 0.0, st, StrokeKind::Middle);
            line(at(0.34, 0.5), at(0.66, 0.5));
        }
        Icon::Left => path(vec![at(0.62, 0.24), at(0.36, 0.5), at(0.62, 0.76)]),
        Icon::Right => path(vec![at(0.38, 0.24), at(0.64, 0.5), at(0.38, 0.76)]),
        Icon::Eye | Icon::NoEye => {
            let lid = |k: f32| (0..=8).map(|i| i as f32 / 8.0).map(|t| at(0.06 + 0.88 * t, 0.5 + k * (1.0 - (2.0 * t - 1.0).powi(2)))).collect::<Vec<_>>();
            path(lid(-0.27));
            path(lid(0.27));
            p.circle_filled(at(0.5, 0.5), s * 0.13, c);
            if i == Icon::NoEye {
                line(at(0.16, 0.14), at(0.84, 0.86));
            }
        }
        Icon::Tidy => {
            for (x0, y0, x1, y1) in [(0.16, 0.18, 0.46, 0.46), (0.54, 0.18, 0.84, 0.46), (0.16, 0.54, 0.84, 0.82)] {
                p.rect_stroke(Rect::from_min_max(at(x0, y0), at(x1, y1)), 0.0, st, StrokeKind::Middle);
            }
        }
    }
}

/// Icon button without a frame of its own.
pub fn ibtn(ui: &mut Ui, r: Rect, i: Icon, on: bool, tip: &str) -> bool {
    let resp = ui.interact(r, ui.scope_id().with(("ibtn", tip, r.min.x as i32, r.min.y as i32)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    let hot = resp.hovered();
    if on || hot {
        let c = if i == Icon::Close && hot { Color32::from_rgb(120, 40, 34) } else { Color32::from_rgb(40, 44, 47) };
        ui.painter().rect_filled(r, 0.0, c);
    }
    let c = if on {
        ACCENT
    } else if hot {
        TITLE
    } else {
        DIM
    };
    let s = r.height().min(r.width()).min(26.0) * 0.62;
    icon(ui.painter(), Rect::from_center_size(r.center(), vec2(s, s)), i, c);
    resp.on_hover_text(tip).clicked()
}

/// One line of a list.
pub fn row(ui: &mut Ui, t: &str, note: &str, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 25.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t));
    if ui.is_rect_visible(r) {
        if on || resp.hovered() {
            ui.painter().rect_filled(r, 0.0, Color32::from_rgb(42, 46, 49));
        }
        let p = ui.painter().with_clip_rect(r.shrink2(vec2(6.0, 0.0)).intersect(ui.clip_rect()));
        p.text(pos2(r.min.x + 10.0, r.center().y), egui::Align2::LEFT_CENTER, t, Face::Regular.id(13.0), if on || resp.hovered() { TITLE } else { TEXT });
        if !note.is_empty() {
            p.text(pos2(r.max.x - 10.0, r.center().y), egui::Align2::RIGHT_CENTER, note, Face::Regular.id(11.5), DIM);
        }
    }
    resp
}

/// Floating panel in the style of the board. Returns its area.
pub fn panel<R>(ctx: &egui::Context, id: egui::Id, at: Pos2, width: f32, add: impl FnOnce(&mut Ui) -> R) -> (Rect, R) {
    let r = egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(at).constrain_to(ctx.content_rect().shrink(3.0)).fade_in(false).show(ctx, |ui| {
        egui::Frame::new().fill(Color32::from_rgb(21, 23, 25)).stroke(Stroke::new(1.0, EDGE)).inner_margin(egui::Margin::symmetric(0, 3)).show(ui, |ui| {
            ui.set_width(width);
            // Otherwise a list could not grow beyond what was here before.
            ui.set_max_height(ctx.content_rect().height() - 12.0);
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            add(ui)
        })
    });
    (r.response.rect, r.inner.inner)
}
