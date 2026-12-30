//! Drawing of the grid and its elements.

use crate::app::*;
use crate::images::Shown;
use crate::imap::LiveState;
use crate::input::*;
use crate::layout::*;
use crate::look::*;
use crate::model::*;
use egui::{pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Ui};
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// Versions of a map, as far as they are known.
pub enum Vers {
    Loading,
    Ready(Vec<MapVer>),
    Failed(String, Instant),
}

/// Zoom level for which letters are prepared; in between they are scaled.
fn text_zoom(z: f32) -> f32 {
    2f32.powf((z.log2() * 8.0).round() / 8.0)
}

pub fn draw_text(p: &Painter, left_mid: Pos2, z: f32, size: f32, face: Face, c: Color32, t: &str) {
    if size * z < 2.5 || t.is_empty() {
        return;
    }
    let q = text_zoom(z).min(400.0 / size);
    let g = p.layout_no_wrap(t.to_owned(), face.id(size * q), c);
    let k = z / q;
    let at = left_mid - vec2(0.0, g.size().y * k * 0.5);
    if (k - 1.0).abs() < 0.003 {
        p.galley(at, g, c);
    } else {
        let mut s = egui::epaint::TextShape::new(Pos2::ZERO, g, c);
        s.transform(egui::emath::TSTransform::new(at.to_vec2(), k));
        p.add(s);
    }
}

impl App {
    /// One complete frame of the main window.
    pub fn frame(&mut self, ui: &mut Ui) {
        self.messages();
        self.images.begin(ui.ctx());
        let full = ui.max_rect();
        let bar = Rect::from_min_size(full.min, vec2(full.width(), crate::ui::BAR_H));
        self.canvas = Rect::from_min_max(pos2(full.min.x, bar.max.y), full.max);
        let resp = ui.interact(self.canvas, ui.scope_id().with("canvas"), Sense::click_and_drag());
        self.keys(ui);
        self.pointer(ui, &resp);
        self.camera(ui, &resp);
        self.draw(ui);
        crate::ui::bar(self, ui, bar);
        crate::ui::note_editor(self, ui.ctx());
        crate::ui::find_in_tile(self, ui.ctx());
        crate::ui::popups(self, ui.ctx(), None);
        crate::ui::map_windows(self, ui.ctx());
        self.persist(false);
    }

    fn draw(&mut self, ui: &mut Ui) {
        let v = self.view();
        let z = v.z as f32;
        let p = ui.painter().with_clip_rect(self.canvas);
        p.rect_filled(self.canvas, 0.0, BG);
        draw_grid(&p, &v);
        for [x, y, n, c] in runs(&self.board().cells) {
            let r = v.cells(&GRect::new(x, y, n, 1));
            if r.intersects(self.canvas) {
                let c = ZONES.get(c as usize).copied().unwrap_or(EDGE);
                p.add(egui::epaint::RectShape::filled(r, 0.0, c.gamma_multiply(0.62)).with_round_to_pixels(true));
            }
        }
        // The grid stays visible on coloured cells as well.
        if z > 0.35 && !self.board().cells.is_empty() {
            lines(&p, &v, 1, Color32::from_black_alpha(46));
        }

        let moving: HashSet<u64> = match &self.drag {
            Some(Drag::Move { ids, .. }) => ids.iter().copied().collect(),
            _ => HashSet::new(),
        };
        self.slide.retain(|_, s| s.1.elapsed() < Duration::from_millis(130));
        let items: Vec<Item> =
            self.board().items.iter().filter(|i| !moving.contains(&i.id) && (v.cells(&i.r).intersects(self.canvas) || self.slide.contains_key(&i.id))).cloned().collect();
        for i in &items {
            let mut r = v.cells(&i.r);
            if let Some((d, t)) = self.slide.get(&i.id) {
                let k = 1.0 - (t.elapsed().as_secs_f32() / 0.13).min(1.0);
                r = r.translate(*d * k * k * z);
                ui.ctx().request_repaint();
            }
            self.draw_item(&p, i, r, z);
        }
        if z < 0.32 {
            self.draw_names(&p, &v);
        }
        self.draw_drag(ui, &p, &v);

        let b = self.board();
        if b.items.is_empty() && b.cells.is_empty() && self.reqs.is_empty() {
            let c = self.canvas.center();
            p.text(c - vec2(0.0, 14.0), Align2::CENTER_CENTER, "Search the wiki above to put a page on the grid", Face::Head.id(18.0), TEXT);
            p.text(c + vec2(0.0, 14.0), Align2::CENTER_CENTER, "WASD to move  ·  scroll to zoom  ·  drag elements to arrange them", Face::Regular.id(13.0), DIM);
        }
        self.draw_status(ui, &p);
        if let (None, Hit::Link(_, u)) = (&self.drag, &self.hover) {
            // Which page a link leads to.
            let t = u.strip_prefix("wiki:").unwrap_or(u).to_owned();
            egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), egui::Id::unique("link"), egui::PopupAnchor::Pointer).gap(14.0).show(|ui| ui.label(t));
        }
        if let (None, Hit::Live(id, part)) = (&self.drag, &self.hover) {
            if let Some(Kind::Map(m)) = self.board().item(*id).map(|i| &i.kind) {
                self.live_tip(ui, m, part);
            }
        }
    }

    /// From far away every page carries its name.
    fn draw_names(&self, p: &Painter, v: &View) {
        for i in self.board().items.iter().filter(|i| i.key.strip_prefix("text:") == Some(i.page.as_str())) {
            let r = v.cells(&i.r);
            let g = p.layout_no_wrap(i.page.clone(), Face::Head.id(14.0), TITLE);
            let b = Rect::from_min_size(r.left_top() - vec2(0.0, 21.0), g.size() + vec2(12.0, 4.0));
            if b.intersects(self.canvas) {
                p.rect(b, 0.0, BAR, Stroke::new(1.0, EDGE), StrokeKind::Inside);
                p.galley(b.min + vec2(6.0, 2.0), g, TITLE);
            }
        }
    }

    fn draw_drag(&mut self, ui: &Ui, p: &Painter, v: &View) {
        let z = v.z as f32;
        match &self.drag {
            Some(Drag::Move { ids, off, to, .. }) => {
                let (off, to) = (*off, *to);
                let group: Vec<Item> = self.board().items.iter().filter(|i| ids.contains(&i.id)).cloned().collect();
                for i in &group {
                    let r = v.cells(&i.r.at(to.0, to.1)).shrink(GAP * z * 0.5);
                    p.rect(r, 0.0, GOOD.gamma_multiply(0.22), Stroke::new(1.5, GOOD), StrokeKind::Inside);
                }
                for i in &group {
                    let r = v.cells(&i.r).translate(vec2(off.0, off.1) * CELL * z);
                    p.rect_filled(r.translate(vec2(5.0, 7.0)), 3.0, Color32::from_black_alpha(90));
                    self.draw_item(p, i, r, z);
                }
            }
            Some(Drag::Paint { from, to, erase }) => {
                let r = GRect::new(from.0.min(to.0), from.1.min(to.1), (from.0 - to.0).abs() + 1, (from.1 - to.1).abs() + 1);
                let c = if *erase { BAD } else { ZONES[self.st.brush as usize % ZONES.len()] };
                p.rect(v.cells(&r), 0.0, c.gamma_multiply(0.35), Stroke::new(1.5, c), StrokeKind::Inside);
            }
            Some(Drag::Select { from }) => {
                if let Some(q) = ui.input(|i| i.pointer.latest_pos()) {
                    p.rect(Rect::from_two_pos(v.pos(from[0], from[1]), q), 0.0, ACCENT.gamma_multiply(0.08), Stroke::new(1.0, ACCENT), StrokeKind::Inside);
                }
            }
            _ => {}
        }
    }

    fn draw_item(&mut self, p: &Painter, i: &Item, outer: Rect, z: f32) {
        let r = outer.shrink(GAP * z);
        let vis = r.intersect(p.clip_rect());
        if !vis.is_positive() {
            return;
        }
        let hot = self.hover.id() == Some(i.id) && self.drag.is_none();
        let picked = self.sel.contains(&i.id);
        let bare = matches!(&i.kind, Kind::Note(n) if !n.frame);
        if !bare {
            p.rect_filled(r, 0.0, TILE);
        }
        let inner = p.with_clip_rect(vis);
        match &i.kind {
            Kind::Doc(d) => {
                self.strip(&inner, r, z, &d.title, if d.title == i.page { "" } else { &i.page });
                self.draw_doc(&inner, i, d, r, z);
            }
            Kind::Image { img, title, caption } => {
                self.strip(&inner, r, z, if caption.is_empty() { title } else { caption }, &i.page);
                self.picture(&inner, body_rect(r, z), img, z);
            }
            Kind::Map(m) => self.draw_map(&inner, i.id, m, r, z),
            Kind::Note(n) => {
                if self.edit.as_ref().is_none_or(|e| e.id != i.id) {
                    self.draw_note(&inner, n, i.r.w, r, z);
                }
            }
        }
        let flash = self.flash.as_ref().filter(|f| f.0 == i.page && !i.page.is_empty()).map_or(0.0, |f| 1.0 - f.1.elapsed().as_secs_f32() / 1.1).max(0.0);
        if flash > 0.0 {
            p.ctx().request_repaint();
        }
        if !bare || picked || hot {
            let c = if picked {
                ACCENT
            } else if hot {
                EDGE_HOT
            } else {
                EDGE.lerp_to_gamma(ACCENT, flash)
            };
            p.rect_stroke(r, 0.0, Stroke::new(if picked { 1.5 } else { 1.0 }, c), StrokeKind::Inside);
        }
        if hot && self.mode == Mode::Move {
            let c = close_rect(r, z);
            let on = matches!(self.hover, Hit::Close(_));
            p.rect_filled(c, 0.0, if on { Color32::from_rgb(120, 40, 34) } else { Color32::from_rgba_unmultiplied(29, 32, 35, 230) });
            let s = c.height().min(c.width()) * 0.66;
            icon(p, Rect::from_center_size(c.center(), vec2(s, s)), Icon::Close, if on { TITLE } else { TEXT });
            let k = corner_rect(r);
            let st = Stroke::new(1.5, if matches!(self.hover, Hit::Corner(_)) { ACCENT } else { EDGE_HOT });
            for d in [0.3, 0.65] {
                p.line_segment([pos2(k.max.x - 3.0, k.min.y + k.height() * d), pos2(k.min.x + k.width() * d, k.max.y - 3.0)], st);
            }
        }
    }

    fn strip(&mut self, p: &Painter, r: Rect, z: f32, title: &str, page: &str) {
        let s = strip_rect(r, z);
        p.rect_filled(s, 0.0, STRIP);
        if 13.0 * z < 3.0 {
            return;
        }
        let ctx = self.ctx.clone();
        draw_text(p, pos2(s.min.x + PAD * z, s.center().y), z, 13.0, Face::Head, TITLE, title);
        if !page.is_empty() {
            let used = self.measure.width(&ctx, Face::Head, 13.0, title) * z;
            let w = self.measure.width(&ctx, Face::Regular, 11.0, page) * z;
            let x = s.max.x - PAD * z - w;
            if x > s.min.x + used + 2.5 * PAD * z {
                draw_text(p, pos2(x, s.center().y), z, 11.0, Face::Regular, DIM, page);
            }
        }
    }

    fn picture(&mut self, p: &Painter, area: Rect, img: &ImgRef, z: f32) {
        let size = self.images.size(&img.url).unwrap_or(vec2(img.w, img.h));
        let k = (area.width() / size.x.max(1.0)).min(area.height() / size.y.max(1.0));
        p.rect_filled(area, 0.0, Color32::from_rgb(9, 10, 11));
        self.picture_at(&p.with_clip_rect(area.intersect(p.clip_rect())), Rect::from_center_size(area.center(), size * k), area.center(), img, 13.0 * z);
    }

    /// Draws a picture, or says at `mid` why it is not there.
    pub fn picture_at(&mut self, p: &Painter, r: Rect, mid: Pos2, img: &ImgRef, size: f32) {
        let t = match self.images.draw(p, r, &img.url) {
            Shown::Yes => return,
            Shown::Loading => "Loading picture …".to_owned(),
            Shown::Failed(w) if w == "paused" => "Picture waits for the wiki check".to_owned(),
            Shown::Failed(w) => format!("Picture: {w}"),
        };
        p.text(mid, Align2::CENTER_CENTER, t, Face::Regular.id(size.clamp(5.0, 26.0)), DIM);
    }

    /// Why a map without a picture has none.
    pub fn live_state(&mut self, map: &str) -> String {
        self.need_live(map);
        match self.lives.get(map) {
            Some(LiveState::Failed(why, _)) => format!("{map}: {why}"),
            _ => format!("Loading {map} …"),
        }
    }

    /// The same for the versions of a map.
    pub fn map_state(&mut self, map: &str) -> String {
        self.need_vers(map);
        match self.vers.get(map) {
            Some(Vers::Failed(why, _)) => format!("{map}: {why}"),
            _ => format!("Loading {map} …"),
        }
    }

    fn draw_map(&mut self, p: &Painter, id: u64, m: &MapSel, r: Rect, z: f32) {
        let body = body_rect(r, z);
        if m.live.is_some() {
            self.need_live(&m.map);
        }
        match &m.img {
            _ if m.live.is_some() => match self.live_map(m) {
                Some(im) => {
                    let hot = match &self.hover {
                        Hit::Live(i, part) if *i == id && self.drag.is_none() => Some(part.clone()),
                        _ => None,
                    };
                    let g = self.tile_geo(r, z, m, im.aspect());
                    self.draw_live(p, m, &im, &g, hot.as_ref());
                }
                None => {
                    let t = self.live_state(&m.map);
                    p.text(body.center(), Align2::CENTER_CENTER, t, Face::Regular.id((14.0 * z).clamp(6.0, 40.0)), DIM);
                }
            },
            Some(img) => self.picture(p, body, img, z),
            None => {
                let t = self.map_state(&m.map);
                p.text(body.center(), Align2::CENTER_CENTER, t, Face::Regular.id((14.0 * z).clamp(6.0, 40.0)), DIM);
            }
        }
        p.rect_filled(strip_rect(r, z), 0.0, STRIP);
        let (a, b) = map_lists(r, z);
        let ver = if m.ver.is_empty() { "…" } else { &m.ver };
        for (q, t, on) in [(a, m.map.as_str(), self.hover == Hit::MapList(id)), (b, ver, self.hover == Hit::VerList(id))] {
            if on {
                p.rect_filled(q, 0.0, Color32::from_rgb(48, 52, 56));
            }
            let c = if on { TITLE } else { TEXT };
            let room = Rect::from_min_max(q.min, pos2(q.max.x - 18.0 * z, q.max.y));
            draw_text(&p.with_clip_rect(room.intersect(p.clip_rect())), pos2(q.min.x + 7.0 * z, q.center().y), z, 13.0, Face::Head, c, t);
            if z > 0.3 {
                icon(p, Rect::from_center_size(pos2(q.max.x - 10.0 * z, q.center().y), vec2(12.0, 12.0) * z), Icon::Down, DIM);
            }
        }
    }

    fn draw_note(&mut self, p: &Painter, n: &Note, w: i32, r: Rect, z: f32) {
        let c = Color32::from_rgb(n.color[0], n.color[1], n.color[2]);
        let lh = n.size * 1.25;
        let lines = self.wrap_note(n, w);
        let top = r.min.y + if n.auto { (r.height() - lines.len() as f32 * lh * z) * 0.5 } else { 4.0 * z };
        for (k, l) in lines.iter().enumerate() {
            draw_text(p, pos2(r.min.x + PAD * z, top + (k as f32 + 0.5) * lh * z), z, n.size, Face::Head, c, l);
        }
    }

    fn wrap_note(&mut self, n: &Note, w: i32) -> Vec<String> {
        if n.auto {
            return n.text.split('\n').map(str::to_owned).collect();
        }
        let ctx = self.ctx.clone();
        let mut out = vec![];
        for l in n.text.split('\n') {
            let mut cur = String::new();
            for word in l.split(' ') {
                let t = if cur.is_empty() { word.to_owned() } else { format!("{cur} {word}") };
                if !cur.is_empty() && self.measure.width(&ctx, Face::Head, n.size, &t) > content_w(w) {
                    out.push(std::mem::replace(&mut cur, word.to_owned()));
                } else {
                    cur = t;
                }
            }
            out.push(cur);
        }
        out
    }

    fn draw_doc(&mut self, p: &Painter, i: &Item, d: &Doc, r: Rect, z: f32) {
        let Some((l, f)) = self.laid_for(i) else { return };
        let body = body_rect(r, z);
        let clip = body.intersect(p.clip_rect());
        if !clip.is_positive() {
            return;
        }
        let q = p.with_clip_rect(clip);
        let k = z * f;
        let o = body.min + vec2(PAD, PAD - i.scroll) * z;
        let hot = match &self.hover {
            Hit::Link(id, u) if *id == i.id => Some(u.clone()),
            _ => None,
        };
        let far = BODY * k < 3.6;
        self.draw_prims(&q, &l, o, k, hot);
        // From far away the name alone tells what an element is.
        if far {
            let ctx = self.ctx.clone();
            let w = self.measure.width(&ctx, Face::Head, 14.0, &d.title);
            let size = (14.0 * (r.width() - 6.0) / w).min(14.0).min(r.height() * 0.5);
            if size >= 6.0 {
                let b = Rect::from_center_size(r.center(), vec2(w * size / 14.0 + 8.0, size * 1.5));
                p.rect_filled(b, 2.0, Color32::from_rgba_unmultiplied(20, 22, 24, 215));
                p.text(r.center(), Align2::CENTER_CENTER, &d.title, Face::Head.id(size), TITLE);
            }
        }
        let (seen, all) = self.reach(i);
        if all > seen + 1.0 {
            let track = Rect::from_min_max(pos2(r.max.x - 5.0 * z, body.min.y + 2.0 * z), pos2(r.max.x - 2.0 * z, r.max.y - 12.0 * z));
            let h = track.height() * seen / all;
            let y = track.min.y + (track.height() - h) * i.scroll / (all - seen);
            let on = self.hover == Hit::Bar(i.id);
            p.rect_filled(Rect::from_min_size(pos2(track.min.x, y), vec2(track.width(), h)), 0.0, if on { ACCENT } else { EDGE_HOT });
        }
    }

    /// Draws laid out content with its upper left corner at `o`; the link
    /// `hot` is underlined.
    pub fn draw_prims(&mut self, q: &Painter, l: &Laid, o: Pos2, k: f32, hot: Option<std::sync::Arc<str>>) {
        let clip = q.clip_rect();
        let far = BODY * k < 3.6;
        for prim in &l.prims {
            let w = prim.rect();
            let s = Rect::from_min_max(o + w.min.to_vec2() * k, o + w.max.to_vec2() * k);
            if !s.intersects(clip) {
                continue;
            }
            match prim {
                Prim::Text { color, .. } if far => {
                    q.rect_filled(s.shrink2(vec2(0.0, s.height() * 0.3)), 0.0, color.gamma_multiply(0.38));
                }
                Prim::Text { size, face, color, t, link, strike, .. } => {
                    draw_text(q, pos2(s.min.x, s.center().y), k, *size, *face, *color, t);
                    if *strike {
                        q.hline(s.x_range(), s.center().y, Stroke::new(1.0, *color));
                    }
                    if link.is_some() && *link == hot {
                        q.hline(s.x_range(), s.max.y - 2.0 * k, Stroke::new(1.0, *color));
                    }
                }
                Prim::Img { img, .. } => {
                    if s.width() > 3.0 && !matches!(self.images.draw(q, s, &img.url), Shown::Yes) {
                        q.rect_filled(s.shrink(1.0), 0.0, STRIP);
                    }
                }
                Prim::Fill { c, .. } => {
                    q.rect_filled(s, 0.0, *c);
                }
                Prim::Frame { c, .. } => {
                    if k > 0.22 {
                        q.rect_stroke(s, 0.0, Stroke::new(1.0, *c), StrokeKind::Middle);
                    }
                }
            }
        }
    }

    /// Short messages at the lower left.
    fn draw_status(&mut self, ui: &mut Ui, p: &Painter) {
        let mut y = self.canvas.max.y - 12.0;
        let x = self.canvas.min.x + 12.0;
        let mut line = |t: String, c: Color32, click: bool| {
            let g = p.layout_no_wrap(t, Face::Regular.id(13.0), c);
            let r = Rect::from_min_size(pos2(x, y - 26.0), vec2(g.size().x + 20.0, 26.0));
            let resp = click.then(|| ui.interact(r, ui.scope_id().with("resume"), Sense::click()));
            let hot = resp.as_ref().is_some_and(|r| r.hovered());
            p.rect(r, 0.0, BAR, Stroke::new(1.0, if hot { ACCENT } else { EDGE }), StrokeKind::Inside);
            p.galley(r.left_center() + vec2(10.0, -g.size().y * 0.5), g, c);
            y -= 30.0;
            resp.is_some_and(|r| r.clicked())
        };
        let b = &self.net.browser;
        if b.paused.load(Ordering::Relaxed) && line("The wiki check was closed – click here to try again".into(), ACCENT, true) {
            b.paused.store(false, Ordering::Relaxed);
            self.images.retry();
        }
        if b.visible.load(Ordering::Relaxed) {
            line("The wiki asks for a confirmation – please answer it in the extra window".into(), ACCENT, false);
        }
        if let Some((t, at)) = &self.toast {
            let left = Duration::from_secs(7).saturating_sub(at.elapsed());
            if left.is_zero() {
                self.toast = None;
            } else {
                line(t.clone(), TITLE, false);
                self.ctx.request_repaint_after(left);
            }
        }
        for r in &self.reqs {
            line(format!("Loading “{}” …", r.title), TEXT, false);
        }
    }
}

fn draw_grid(p: &Painter, v: &View) {
    let s = CELL * v.z as f32;
    // Fine lines fade before they turn into a grey surface.
    let fade = |px: f32| ((px - 7.0) / 14.0).clamp(0.0, 1.0);
    if fade(s) > 0.0 {
        lines(p, v, 1, GRID.gamma_multiply(fade(s)));
    }
    if fade(s * 5.0) > 0.0 {
        lines(p, v, 5, GRID2.gamma_multiply(fade(s * 5.0)));
    }
    if s < 6.0 {
        lines(p, v, 25, GRID2);
    }
}

fn lines(p: &Painter, v: &View, every: i32, c: Color32) {
    let step = every as f64 * CELL as f64;
    let (a, b) = (v.world(v.r.min), v.world(v.r.max));
    let st = Stroke::new(1.0, c);
    let ppp = p.pixels_per_point();
    let snap = |x: f32| ((x * ppp).round() + 0.5) / ppp;
    for i in (a[0] / step).floor() as i64..=(b[0] / step).ceil() as i64 {
        p.vline(snap(v.pos(i as f64 * step, 0.0).x), v.r.y_range(), st);
    }
    for i in (a[1] / step).floor() as i64..=(b[1] / step).ceil() as i64 {
        p.hline(v.r.x_range(), snap(v.pos(0.0, i as f64 * step).y), st);
    }
}
