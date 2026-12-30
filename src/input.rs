//! Camera, mouse and keyboard on the grid.

use crate::app::*;
use crate::live::{Geo, Part, Then};
use crate::model::*;
use egui::{pos2, vec2, CursorIcon, Event, Key, PointerButton, Pos2, Rect, Ui, Vec2};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

/// Part of the window at each edge where dragging moves the camera.
const EDGE_PART: f32 = 0.05;
/// The camera rests on steps of a quarter octave.
const STEP_MIN: f64 = -20.0;
const STEP_MAX: f64 = 12.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Move,
    Paint,
    Text,
}

pub enum Drag {
    /// The button is down, but the pointer has not moved far enough yet.
    Press { hit: Hit, from: Pos2, grab: [f64; 2] },
    Pan,
    Move { ids: Vec<u64>, off: (f32, f32), grab: [f64; 2], to: (i32, i32), key: Option<(i32, i32)> },
    Size { id: u64, from: GRect, grab: [f64; 2] },
    Paint { from: (i32, i32), to: (i32, i32), erase: bool },
    Select { from: [f64; 2] },
    Scroll { id: u64, start: f32, y: f32 },
    /// List of an interactive map.
    List { id: u64, start: f32, y: f32 },
}

/// What is under the pointer.
#[derive(Clone, PartialEq, Debug)]
pub enum Hit {
    Empty,
    Item(u64),
    Close(u64),
    Corner(u64),
    Bar(u64),
    Link(u64, Arc<str>),
    MapList(u64),
    VerList(u64),
    Live(u64, Part),
}

impl Hit {
    pub fn id(&self) -> Option<u64> {
        match self {
            Hit::Empty => None,
            Hit::Item(i) | Hit::Close(i) | Hit::Corner(i) | Hit::Bar(i) | Hit::Link(i, _) | Hit::MapList(i) | Hit::VerList(i) | Hit::Live(i, _) => Some(*i),
        }
    }
}

/// Camera movement to a new place.
pub struct Fly {
    from: ([f64; 2], f64),
    to: ([f64; 2], f64),
    t: f32,
}

/// Where the camera looks, and the area it is shown in.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub r: Rect,
    pub cam: [f64; 2],
    pub z: f64,
}

impl View {
    pub fn pos(&self, x: f64, y: f64) -> Pos2 {
        self.r.center() + vec2(((x - self.cam[0]) * self.z) as f32, ((y - self.cam[1]) * self.z) as f32)
    }
    pub fn world(&self, p: Pos2) -> [f64; 2] {
        let d = p - self.r.center();
        [self.cam[0] + d.x as f64 / self.z, self.cam[1] + d.y as f64 / self.z]
    }
    pub fn cells(&self, g: &GRect) -> Rect {
        let c = CELL as f64;
        Rect::from_min_max(self.pos(g.x as f64 * c, g.y as f64 * c), self.pos((g.x + g.w) as f64 * c, (g.y + g.h) as f64 * c))
    }
    pub fn cell_at(&self, p: Pos2) -> (i32, i32) {
        let w = self.world(p);
        ((w[0] / CELL as f64).floor() as i32, (w[1] / CELL as f64).floor() as i32)
    }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Wheel movement of this frame in notches: normal, and with Shift held.
pub fn wheel(ui: &Ui) -> (f64, f32) {
    let (mut steps, mut side) = (0.0, 0.0);
    ui.input(|i| {
        for e in &i.events {
            if let Event::MouseWheel { unit, delta, modifiers, .. } = e {
                let n = (delta.x + delta.y)
                    * match unit {
                        egui::MouseWheelUnit::Point => 0.02,
                        egui::MouseWheelUnit::Line => 1.0,
                        egui::MouseWheelUnit::Page => 4.0,
                    };
                if modifiers.shift {
                    side += n
                } else {
                    steps += n as f64
                }
            }
        }
    });
    (steps, side)
}

/// Direction of W, A, S, D and the arrow keys.
pub fn wasd(ui: &Ui) -> Vec2 {
    if ui.ctx().egui_wants_keyboard_input() {
        return Vec2::ZERO;
    }
    ui.input(|i| {
        if i.modifiers.ctrl || i.modifiers.alt || i.modifiers.command {
            return Vec2::ZERO;
        }
        let k = |a, b| (i.key_down(a) || i.key_down(b)) as i32 as f32;
        vec2(k(Key::D, Key::ArrowRight) - k(Key::A, Key::ArrowLeft), k(Key::S, Key::ArrowDown) - k(Key::W, Key::ArrowUp)).normalized()
    })
}

/// Push of the camera while dragging: grows within the outer 5 % of the area.
pub fn edge_push(area: Rect, p: Pos2) -> Vec2 {
    let one = |v: f32, lo: f32, hi: f32| {
        let m = (hi - lo) * EDGE_PART;
        if v < lo + m {
            -((lo + m - v) / m).min(1.0)
        } else if v > hi - m {
            ((v - hi + m) / m).min(1.0)
        } else {
            0.0
        }
    };
    vec2(one(p.x, area.min.x, area.max.x), one(p.y, area.min.y, area.max.y))
}

impl App {
    // ---- camera ----------------------------------------------------------

    /// Flies to a rectangle. `close` zooms in on it, otherwise the zoom only
    /// changes as far as needed to see all of it.
    pub fn look_at(&mut self, r: &GRect, close: bool) {
        let c = CELL as f64;
        let area = self.canvas.size();
        let z = (area.x as f64 * 0.94 / (r.w as f64 * c)).min(area.y as f64 * 0.94 / (r.h as f64 * c));
        let z = 2f64.powf((z.log2() * 4.0).floor() / 4.0);
        let z = if close { z.min(4.0) } else { z.min(self.zoom_to.max(1.0)) };
        self.fly_to(mid(r), z.clamp(2f64.powf(STEP_MIN / 4.0), 2f64.powf(STEP_MAX / 4.0)));
    }

    pub fn fly_to(&mut self, cam: [f64; 2], zoom: f64) {
        let b = self.board();
        self.fly = Some(Fly { from: (b.cam, b.zoom), to: (cam, zoom), t: 0.0 });
        self.zoom_to = zoom;
        self.ctx.request_repaint();
    }

    pub fn look_at_all(&mut self) {
        let b = self.board();
        let cells = b.cells.keys().map(|&(x, y)| GRect::new(x, y, 1, 1));
        if let Some(r) = b.items.iter().map(|i| i.r).chain(cells).reduce(|a, b| a.union(&b)) {
            self.look_at(&r, false);
        }
    }

    fn pan(&mut self, d: Vec2) {
        if d != Vec2::ZERO {
            self.fly = None;
            let b = self.board_mut();
            b.cam[0] -= d.x as f64 / b.zoom;
            b.cam[1] -= d.y as f64 / b.zoom;
            self.touch();
        }
    }

    pub fn camera(&mut self, ui: &Ui, resp: &egui::Response) {
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        let fast = ui.input(|i| i.modifiers.shift);
        let mut goal = wasd(ui) * if fast { 2600.0 } else { 1200.0 };
        // Dragging near the edge takes the camera along.
        if matches!(self.drag, Some(Drag::Move { .. } | Drag::Size { .. } | Drag::Select { .. } | Drag::Paint { .. })) {
            if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                goal += edge_push(self.canvas, p) * 1500.0;
            }
        }
        self.speed += (goal - self.speed) * (1.0 - (-dt * 16.0).exp());
        if goal == Vec2::ZERO && self.speed.length() < 4.0 {
            self.speed = Vec2::ZERO;
        }
        if self.speed != Vec2::ZERO {
            self.pan(-self.speed * dt);
            ui.ctx().request_repaint();
        }

        // Every notch of the wheel is one step on a fixed ladder of zoom
        // levels, so that text is always sharp when the camera rests.
        if resp.contains_pointer() {
            let (mut steps, side) = wheel(ui);
            // Over the list of an interactive map the wheel scrolls it.
            if let (true, Hit::Live(id, part)) = (steps != 0.0, self.hover.clone()) {
                if part.in_panel() && self.with_live(id, |s, l, im, g| s.live_scroll(l, im, g, -steps as f32 * 63.0)) == Some(true) {
                    steps = 0.0;
                }
            }
            if let (true, Some(id)) = (side != 0.0, self.hover.id()) {
                self.scroll(id, -side * 60.0);
            }
            if steps != 0.0 {
                let l = (self.zoom_to.log2() * 4.0 + steps).clamp(STEP_MIN, STEP_MAX);
                self.zoom_to = 2f64.powf(if steps.fract() == 0.0 { l.round() } else { l } / 4.0);
                self.anchor = ui.input(|i| i.pointer.latest_pos());
                self.fly = None;
            }
        }
        if let Some(f) = &mut self.fly {
            f.t = (f.t + dt / 0.28).min(1.0);
            let t = (1.0 - (1.0 - f.t).powi(3)) as f64;
            let at = if f.t >= 1.0 {
                f.to
            } else {
                let cam = [lerp(f.from.0[0], f.to.0[0], t), lerp(f.from.0[1], f.to.0[1], t)];
                (cam, 2f64.powf(lerp(f.from.1.log2(), f.to.1.log2(), t)))
            };
            if f.t >= 1.0 {
                self.fly = None;
            }
            let b = self.board_mut();
            (b.cam, b.zoom) = at;
            self.touch();
            ui.ctx().request_repaint();
        } else if self.board().zoom != self.zoom_to {
            // The point under the mouse stays where it is.
            let to = self.zoom_to;
            let v = self.view();
            let a = self.anchor.unwrap_or(v.r.center());
            let w = v.world(a);
            let d = (to / v.z).log2();
            let z = if d.abs() < 0.004 { to } else { v.z * 2f64.powf(d * (1.0 - (-dt as f64 * 20.0).exp())) };
            let off = a - v.r.center();
            let b = self.board_mut();
            b.zoom = z;
            b.cam = [w[0] - off.x as f64 / z, w[1] - off.y as f64 / z];
            self.touch();
            ui.ctx().request_repaint();
        }
    }

    // ---- keyboard --------------------------------------------------------

    pub fn keys(&mut self, ui: &Ui) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let hit = |k: Key, ctrl: bool| ui.input(|i| i.key_pressed(k) && i.modifiers.command == ctrl);
        let shift = ui.input(|i| i.modifiers.shift);
        if (hit(Key::Delete, false) || hit(Key::Backspace, false)) && self.drag.is_none() {
            let s = self.sel.clone();
            self.remove(&s);
        }
        if hit(Key::Escape, false) {
            if self.pop.take().is_some() || self.drag.take().is_some() {
            } else if self.mode != Mode::Move {
                self.mode = Mode::Move;
            } else {
                self.sel.clear();
            }
        }
        if hit(Key::Z, true) && self.drag.is_none() {
            self.step(!shift);
        }
        if hit(Key::Y, true) && self.drag.is_none() {
            self.step(false);
        }
        if hit(Key::F, true) || hit(Key::Slash, false) {
            self.search.focus = true;
        }
        if hit(Key::A, true) {
            self.sel = self.board().items.iter().map(|i| i.id).collect();
        }
        if hit(Key::Home, false) {
            self.look_at_all();
        }
    }

    // ---- mouse -----------------------------------------------------------

    pub fn hit(&mut self, v: &View, p: Pos2) -> Hit {
        let c = v.cell_at(p);
        let here = GRect::new(c.0, c.1, 1, 1);
        let Some(i) = self.board().items.iter().find(|i| i.r.hits(&here)).cloned() else { return Hit::Empty };
        let z = v.z as f32;
        let r = v.cells(&i.r).shrink(GAP * z);
        if !v.r.contains(p) || !r.expand(1.0).contains(p) {
            return Hit::Empty;
        }
        if close_rect(r, z).contains(p) {
            return Hit::Close(i.id);
        }
        if corner_rect(r).contains(p) {
            return Hit::Corner(i.id);
        }
        match &i.kind {
            Kind::Map(m) => {
                let (a, b) = map_lists(r, z);
                if a.contains(p) {
                    return Hit::MapList(i.id);
                }
                if b.contains(p) {
                    return Hit::VerList(i.id);
                }
                if let Some(im) = self.live_map(m).filter(|_| body_rect(r, z).contains(p)) {
                    let g = self.tile_geo(r, z, m, im.aspect());
                    return Hit::Live(i.id, self.live_part(m, &im, &g, p));
                }
            }
            Kind::Doc(_) => {
                let body = body_rect(r, z);
                let (seen, all) = self.reach(&i);
                if !body.contains(p) {
                    return Hit::Item(i.id);
                }
                if all > seen + 1.0 && p.x > r.max.x - (PAD * z).max(8.0) {
                    return Hit::Bar(i.id);
                }
                if let Some((l, f)) = self.laid_for(&i).filter(|_| z > 0.3) {
                    let q = (p - body.min - vec2(PAD, PAD - i.scroll) * z) / (z * f);
                    if let Some((_, u)) = l.links.iter().find(|(r, _)| r.contains(q.to_pos2())) {
                        return Hit::Link(i.id, u.clone());
                    }
                }
            }
            _ => {}
        }
        Hit::Item(i.id)
    }

    /// Places of the parts of an interactive map in the element `r`.
    pub fn tile_geo(&self, r: Rect, z: f32, m: &MapSel, aspect: f32) -> Geo {
        let none = Live::default();
        Geo::new(body_rect(r, z), z, m.live.as_deref().unwrap_or(&none), self.canvas).fit(aspect)
    }

    /// Changes the settings of the interactive map in element `id`.
    fn with_live<T>(&mut self, id: u64, f: impl FnOnce(&mut Self, &mut Live, &crate::imap::IMap, &Geo) -> T) -> Option<T> {
        let i = self.board().item(id)?.clone();
        let Kind::Map(mut m) = i.kind else { return None };
        let im = self.live_map(&m)?;
        let v = self.view();
        let z = v.z as f32;
        let g = self.tile_geo(v.cells(&i.r).shrink(GAP * z), z, &m, im.aspect());
        let old = m.live.clone();
        let out = f(self, m.live.as_mut()?, &im, &g);
        if m.live != old {
            if let Some(i) = self.board_mut().item_mut(id) {
                i.kind = Kind::Map(m);
            }
            self.touch();
            self.ctx.request_repaint();
        }
        Some(out)
    }

    fn click_live(&mut self, id: u64, part: &Part) {
        let Some(Kind::Map(sel)) = self.board().item(id).map(|i| i.kind.clone()) else { return };
        let then = self.with_live(id, |s, l, im, g| {
            let mut sel = MapSel { live: Some(Box::new(l.clone())), ..sel };
            let then = s.live_click(&mut sel, im, part);
            if let Some(new) = sel.live {
                *l = *new;
            }
            then.map(|t| {
                let at = if let Then::Go(m) = &t { Some(g.pos(&im.marks[*m])) } else { None };
                (t, at)
            })
        });
        match then.flatten() {
            Some((Then::Follow(u), _)) => self.follow(&u, id),
            Some((Then::Type, _)) => self.finding = Some((id, true)),
            // The camera only moves if the marker cannot be seen.
            Some((Then::Go(_), Some(p))) if !self.canvas.shrink(60.0).contains(p) => {
                let to = self.view().world(p);
                self.fly_to(to, self.zoom_to);
            }
            _ => {}
        }
    }

    pub fn pointer(&mut self, ui: &Ui, resp: &egui::Response) {
        let v = self.view();
        let (pos, pressed, down, released, delta, mods, double) = ui.input(|i| {
            let p = &i.pointer;
            let b = PointerButton::Primary;
            (p.latest_pos(), p.button_pressed(b), p.button_down(b), p.button_released(b), p.delta(), i.modifiers, p.button_double_clicked(b))
        });
        let Some(p) = pos else { return };
        let over = resp.contains_pointer();
        let busy = matches!(self.drag, Some(Drag::Move { .. } | Drag::Pan | Drag::Select { .. }));
        self.hover = if over && self.mode == Mode::Move && !busy { self.hit(&v, p) } else { Hit::Empty };

        // The middle or right button always moves the view.
        if resp.dragged_by(PointerButton::Middle) || resp.dragged_by(PointerButton::Secondary) {
            self.pan(delta);
        }
        if resp.secondary_clicked() {
            self.finish_edit();
            let what = match self.hit(&v, p).id() {
                Some(id) => Pop::Item(id),
                None => Pop::Ground(v.cell_at(p).into()),
            };
            self.pop = Some(OpenPop { what, at: p, fresh: true });
        }

        if pressed && over {
            if let Some(f) = ui.memory(|m| m.focused()) {
                ui.memory_mut(|m| m.surrender_focus(f));
            }
            let closed = self.search.open || self.pop.is_some() || self.edit.is_some();
            self.finish_edit();
            self.search.open = false;
            self.pop = None;
            // A click that closes something does nothing else.
            if !closed {
                let c = v.cell_at(p);
                self.drag = Some(match self.mode {
                    Mode::Paint => Drag::Paint { from: c, to: c, erase: self.st.brush == 0 || mods.command },
                    _ => Drag::Press { hit: self.hit(&v, p), from: p, grab: v.world(p) },
                });
            }
        }
        if let Some(d) = self.drag.take() {
            // Without `released` the button went up while the window was away.
            self.drag = self.drag_on(d, &v, p, delta, released || !down, mods, double);
        }
        if over || self.drag.is_some() {
            self.cursor(ui);
        }
    }

    /// Continues a drag. Returns it as long as it goes on.
    #[allow(clippy::too_many_arguments)]
    fn drag_on(&mut self, d: Drag, v: &View, p: Pos2, delta: Vec2, end: bool, mods: egui::Modifiers, double: bool) -> Option<Drag> {
        let w = v.world(p);
        let c = CELL as f64;
        let d = match d {
            Drag::Press { hit, .. } if end => {
                self.click(hit, v, p, mods.command, double);
                return None;
            }
            Drag::Press { hit, from, grab } => {
                if (p - from).length() <= 4.0 || self.mode != Mode::Move {
                    return Some(Drag::Press { hit, from, grab });
                }
                self.ctx.request_repaint();
                self.begin_drag(hit, from, grab, p, mods)?
            }
            Drag::Pan => {
                self.pan(delta);
                Drag::Pan
            }
            Drag::Move { ids, grab, to, key, .. } => {
                let off = (((w[0] - grab[0]) / c) as f32, ((w[1] - grab[1]) / c) as f32);
                let at = (off.0.round() as i32, off.1.round() as i32);
                let to = if key != Some(at) || end { self.landing(&ids, off, v.cell_at(p)) } else { to };
                if end {
                    self.drop_items(&ids, off, to);
                }
                Drag::Move { ids, off, grab, to, key: Some(at) }
            }
            Drag::Size { id, from, grab } => {
                let (nw, nh) = (from.w as f64 + (w[0] - grab[0]) / c, from.h as f64 + (w[1] - grab[1]) / c);
                // In whole slots; texts and with Shift in single cells.
                let fine = mods.shift || matches!(self.board().item(id)?.kind, Kind::Note(_));
                if fine {
                    self.resize(id, (nw.round() as i32).max(2), (nh.round() as i32).max(1), false);
                } else {
                    let whole = |n: f64, s: i32| ((n / s as f64).round() as i32).max(1) * s;
                    self.resize(id, whole(nw, SLOT.0), whole(nh, SLOT.1), true);
                }
                Drag::Size { id, from, grab }
            }
            Drag::Paint { from, erase, .. } => {
                let to = v.cell_at(p);
                if end {
                    self.paint(from, to, erase);
                }
                Drag::Paint { from, to, erase }
            }
            Drag::Select { from } => {
                let lo = |k: usize| (from[k].min(w[k]) / c).floor() as i32;
                let hi = |k: usize| (from[k].max(w[k]) / c).ceil() as i32;
                let r = GRect::new(lo(0), lo(1), (hi(0) - lo(0)).max(1), (hi(1) - lo(1)).max(1));
                self.sel = self.board().items.iter().filter(|i| i.r.hits(&r)).map(|i| i.id).collect();
                Drag::Select { from }
            }
            Drag::Scroll { id, start, y } => {
                if let Some(i) = self.board().item(id).cloned() {
                    let (seen, all) = self.reach(&i);
                    self.scroll(id, start + (p.y - y) / v.z as f32 * all / seen.max(1.0) - i.scroll);
                }
                Drag::Scroll { id, start, y }
            }
            Drag::List { id, start, y } => {
                self.with_live(id, |s, l, im, g| {
                    l.scroll = start + (p.y - y) * s.live_bar(l, im, g);
                    s.live_scroll(l, im, g, 0.0)
                });
                Drag::List { id, start, y }
            }
        };
        (!end).then_some(d)
    }

    fn begin_drag(&mut self, hit: Hit, from: Pos2, grab: [f64; 2], p: Pos2, mods: egui::Modifiers) -> Option<Drag> {
        Some(match hit {
            Hit::Empty if mods.shift => Drag::Select { from: grab },
            Hit::Empty => {
                self.pan(p - from);
                Drag::Pan
            }
            Hit::Corner(id) => {
                let r = self.board().item(id)?.r;
                self.remember();
                Drag::Size { id, from: r, grab }
            }
            Hit::Live(id, Part::Bar) => Drag::List { id, start: self.with_live(id, |_, l, _, _| l.scroll)?, y: from.y },
            Hit::Bar(id) => Drag::Scroll { id, start: self.board().item(id)?.scroll, y: from.y },
            h => {
                let id = h.id()?;
                if !self.sel.contains(&id) {
                    if !mods.command {
                        self.sel.clear();
                    }
                    self.sel.insert(id);
                }
                let ids: Vec<u64> = self.board().items.iter().map(|i| i.id).filter(|i| self.sel.contains(i)).collect();
                Drag::Move { ids, off: (0.0, 0.0), grab, to: (0, 0), key: None }
            }
        })
    }

    fn drop_items(&mut self, ids: &[u64], off: (f32, f32), to: (i32, i32)) {
        let gap = vec2(off.0 - to.0 as f32, off.1 - to.1 as f32) * CELL;
        for id in ids {
            self.slide.insert(*id, (gap, Instant::now()));
        }
        self.ctx.request_repaint();
        if to != (0, 0) {
            self.remember();
            for i in self.board_mut().items.iter_mut().filter(|i| ids.contains(&i.id)) {
                i.r = i.r.at(to.0, to.1);
            }
        }
    }

    fn click(&mut self, hit: Hit, v: &View, p: Pos2, add: bool, double: bool) {
        if self.mode == Mode::Text {
            self.mode = Mode::Move;
            self.new_note(v.cell_at(p));
            return;
        }
        let z = v.z as f32;
        let tile = |s: &Self, id: u64| s.board().item(id).map(|i| v.cells(&i.r).shrink(GAP * z));
        match hit {
            Hit::Empty => {
                if !add {
                    self.sel.clear()
                }
            }
            Hit::Close(id) => {
                let g = self.group(id);
                self.remove(&g);
            }
            Hit::Link(id, u) if !add => self.follow(&u, id),
            Hit::MapList(id) => {
                if let Some(r) = tile(self, id) {
                    self.pop = Some(OpenPop { what: Pop::TileMap(id), at: map_lists(r, z).0.left_bottom(), fresh: true });
                }
            }
            Hit::VerList(id) => {
                if let Some(r) = tile(self, id) {
                    self.pop = Some(OpenPop { what: Pop::TileVer(id), at: map_lists(r, z).1.left_bottom(), fresh: true });
                }
            }
            Hit::Corner(id) if double => self.fit_size(id),
            Hit::Live(id, part) if !add && part != Part::Map => self.click_live(id, &part),
            h => {
                let Some(id) = h.id() else { return };
                if matches!(h, Hit::Live(..)) {
                    self.click_live(id, &Part::Map);
                }
                if double {
                    self.double_click(id);
                } else if add {
                    if !self.sel.remove(&id) {
                        self.sel.insert(id);
                    }
                } else {
                    self.sel = HashSet::from([id]);
                }
            }
        }
    }

    /// Edits a text; anything else is looked at closely, and with the next
    /// double click the camera goes back again.
    fn double_click(&mut self, id: u64) {
        let Some(i) = self.board().item(id).cloned() else { return };
        if let Kind::Note(n) = i.kind {
            self.edit = Some(Edit { id, text: n.text, focus: true, new: false });
            return;
        }
        match self.back.take() {
            Some((b, cam, zoom)) if b == id => self.fly_to(cam, zoom),
            _ => {
                self.back = Some((id, self.board().cam, self.zoom_to));
                self.look_at(&i.r, true);
            }
        }
    }

    fn cursor(&self, ui: &Ui) {
        let icon = match (&self.drag, &self.hover, self.mode) {
            (Some(Drag::Move { .. } | Drag::Pan), ..) => CursorIcon::Grabbing,
            (Some(Drag::Size { .. }), ..) | (None, Hit::Corner(_), Mode::Move) => CursorIcon::ResizeNwSe,
            (_, _, Mode::Paint) => CursorIcon::Crosshair,
            (_, _, Mode::Text) => CursorIcon::Text,
            (_, Hit::Link(..) | Hit::Close(_) | Hit::MapList(_) | Hit::VerList(_), _) => CursorIcon::PointingHand,
            (_, Hit::Live(_, Part::Find), _) => CursorIcon::Text,
            (_, Hit::Item(_) | Hit::Live(_, Part::Map | Part::Panel | Part::Card | Part::Bar), _) => CursorIcon::Grab,
            (_, Hit::Live(..), _) => CursorIcon::PointingHand,
            _ => CursorIcon::Default,
        };
        ui.ctx().set_cursor_icon(icon);
    }
}

// ---- parts of an element on screen ----------------------------------------

pub fn strip_rect(r: Rect, z: f32) -> Rect {
    Rect::from_min_size(r.min, vec2(r.width(), (STRIP_H * z).min(r.height())))
}
pub fn body_rect(r: Rect, z: f32) -> Rect {
    Rect::from_min_max(pos2(r.min.x, (r.min.y + STRIP_H * z).min(r.max.y)), r.max)
}
pub fn close_rect(r: Rect, z: f32) -> Rect {
    let s = (STRIP_H * z).max(15.0).min(r.width() * 0.5).min(r.height() * 0.5);
    Rect::from_min_size(pos2(r.max.x - s, r.min.y), vec2(s, s))
}
pub fn corner_rect(r: Rect) -> Rect {
    let s = 14f32.min(r.width() * 0.34).min(r.height() * 0.34);
    Rect::from_min_size(r.max - vec2(s, s), vec2(s, s))
}
/// The two lists in the title strip of a map: location and version.
pub fn map_lists(r: Rect, z: f32) -> (Rect, Rect) {
    let s = strip_rect(r, z);
    let room = (s.width() - STRIP_H * z).max(0.0);
    let w = (170.0 * z).min(room * 0.5);
    let a = Rect::from_min_size(s.min, vec2(w, s.height()));
    (a, Rect::from_min_size(a.right_top(), vec2((260.0 * z).min(room - w), s.height())))
}
