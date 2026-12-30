//! Everything around the grid: title bar with search, lists, text editor and
//! the separate map windows.

use crate::app::*;
use crate::draw::Vers;
use crate::imap::{LiveState, LIVE, NO_MAP};
use crate::input::{wasd, wheel, Mode};
use crate::layout::*;
use crate::live::{Geo, Part, Then};
use crate::look::*;
use crate::model::*;
use crate::win;
use egui::{pos2, vec2, Align2, Color32, CursorIcon, Key, PointerButton, Pos2, Rect, ResizeDirection, Sense, Stroke, StrokeKind, Ui, ViewportCommand};
use std::time::{Duration, Instant};

pub const BAR_H: f32 = 32.0;
const BTN: f32 = 34.0;

/// Background of a title bar; moves the window and maximizes it.
fn bar_back(ui: &mut Ui, r: Rect, native: bool) {
    ui.painter().rect_filled(r, 0.0, BAR);
    ui.painter().hline(r.x_range(), r.max.y - 0.5, Stroke::new(1.0, GRID2));
    let resp = ui.interact(r, ui.scope_id().with("bar"), Sense::click_and_drag());
    if native {
        if resp.double_clicked() {
            let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!max));
        } else if resp.drag_started_by(PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
    }
}

/// Buttons at the right end of a title bar. Returns their left edge and
/// whether the window should close or stay in front.
fn window_buttons(ui: &mut Ui, r: Rect, on_top: &mut bool) -> (f32, bool) {
    let mut x = r.max.x;
    let mut next = |w: f32| {
        x -= w;
        Rect::from_min_size(pos2(x, r.min.y), vec2(w, r.height() - 1.0))
    };
    let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
    let close = ibtn(ui, next(BTN), Icon::Close, false, "Close");
    if ibtn(ui, next(BTN), if max { Icon::Restore } else { Icon::Max }, false, if max { "Restore size" } else { "Maximize" }) {
        ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!max));
    }
    if ibtn(ui, next(BTN), Icon::Min, false, "Minimize") {
        ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
    }
    if ibtn(ui, next(BTN), Icon::Pin, *on_top, "Always on top") {
        *on_top = !*on_top;
        ui.ctx().send_viewport_cmd(ViewportCommand::WindowLevel(level(*on_top)));
    }
    (x, close)
}

pub fn level(on_top: bool) -> egui::WindowLevel {
    if on_top {
        egui::WindowLevel::AlwaysOnTop
    } else {
        egui::WindowLevel::Normal
    }
}

/// Thin frame of a window without decorations, and resizing at its edges.
pub fn edges(ui: &mut Ui, native: bool) {
    let r = ui.max_rect();
    ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, GRID2), StrokeKind::Inside);
    if !native || ui.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let (t, c) = (4.0, 10.0);
    let q = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
    let (a, b) = (r.min, r.max);
    let zones = [
        (q(a.x + c, a.y, b.x - c, a.y + t), ResizeDirection::North, CursorIcon::ResizeVertical),
        (q(a.x + c, b.y - t, b.x - c, b.y), ResizeDirection::South, CursorIcon::ResizeVertical),
        (q(a.x, a.y + c, a.x + t, b.y - c), ResizeDirection::West, CursorIcon::ResizeHorizontal),
        (q(b.x - t, a.y + c, b.x, b.y - c), ResizeDirection::East, CursorIcon::ResizeHorizontal),
        (q(a.x, a.y, a.x + c, a.y + t), ResizeDirection::NorthWest, CursorIcon::ResizeNwSe),
        (q(b.x - c, a.y, b.x, a.y + t), ResizeDirection::NorthEast, CursorIcon::ResizeNeSw),
        (q(a.x, b.y - c, a.x + c, b.y), ResizeDirection::SouthWest, CursorIcon::ResizeNeSw),
        (q(b.x - c, b.y - c, b.x, b.y), ResizeDirection::SouthEast, CursorIcon::ResizeNwSe),
    ];
    for (i, (z, dir, cur)) in zones.into_iter().enumerate() {
        let resp = ui.interact(z, ui.scope_id().with(("edge", i)), Sense::drag());
        if resp.contains_pointer() {
            ui.ctx().set_cursor_icon(cur);
            if ui.input(|i| i.pointer.button_pressed(PointerButton::Primary)) {
                ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(dir));
            }
        }
    }
}

// ---- main title bar --------------------------------------------------------

pub fn bar(app: &mut App, ui: &mut Ui, r: Rect) {
    bar_back(ui, r, app.native);
    let mut top = app.st.on_top;
    let (mut x, close) = window_buttons(ui, r, &mut top);
    if top != app.st.on_top {
        app.st.on_top = top;
        app.touch();
    }
    if close {
        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
    }
    x -= 10.0;
    let mut tool = |ui: &mut Ui, i: Icon, on: bool, tip: &str| {
        x -= BTN;
        let q = Rect::from_min_size(pos2(x, r.min.y), vec2(BTN, r.height() - 1.0));
        (ibtn(ui, q, i, on, tip), q)
    };
    let map_open = matches!(&app.pop, Some(p) if matches!(p.what, Pop::MapWhere | Pop::MapPick { .. }));
    let (map, q) = tool(ui, Icon::Map, map_open, "Open a map");
    if map {
        app.finish_edit();
        app.pop = (!map_open).then(|| OpenPop { what: Pop::MapWhere, at: q.left_bottom(), fresh: true });
    }
    if tool(ui, Icon::Text, app.mode == Mode::Text, "Add text").0 {
        app.finish_edit();
        app.mode = if app.mode == Mode::Text { Mode::Move } else { Mode::Text };
    }
    if tool(ui, Icon::Brush, app.mode == Mode::Paint, "Colour the grid").0 {
        app.finish_edit();
        app.mode = if app.mode == Mode::Paint { Mode::Move } else { Mode::Paint };
    }
    let some = (app.sel.len() > 1).then(|| app.sel.clone());
    if tool(ui, Icon::Tidy, false, if some.is_some() { "Tidy up the selection" } else { "Tidy up: same sizes, no gaps" }).0 {
        app.finish_edit();
        app.tidy(some.as_ref());
    }
    let right = x - 8.0;
    let want = (r.width() * 0.34).clamp(180.0, 460.0);
    // The search stays in the middle as long as there is room for it.
    let sx = (r.center().x - want * 0.5).min(right - want).max(r.min.x + 90.0);
    let field = Rect::from_min_max(pos2(sx, r.min.y + 5.0), pos2((sx + want).min(right), r.max.y - 6.0));
    tabs(app, ui, Rect::from_min_max(r.min + vec2(6.0, 0.0), pos2(field.min.x - 8.0, r.max.y - 1.0)));
    search(app, ui, field);
    let hint = match app.mode {
        Mode::Move => return,
        Mode::Text => "Click where the text should go",
        Mode::Paint => "Drag over the grid  ·  Ctrl removes colour",
    };
    let paint = app.mode == Mode::Paint;
    panel(ui.ctx(), egui::Id::unique("mode"), pos2(r.center().x - 130.0, r.max.y + 6.0), 260.0, |ui| {
        if paint {
            if let Some(c) = swatches(ui, Some(app.st.brush)) {
                app.st.brush = c;
                app.touch();
            }
        }
        let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        ui.painter().text(q.center(), Align2::CENTER_CENTER, hint, Face::Regular.id(12.0), DIM);
    });
}

fn tabs(app: &mut App, ui: &mut Ui, r: Rect) {
    let mut x = r.min.x;
    let mut go = None;
    for i in 0..app.st.boards.len() {
        if let Some((_, text)) = app.rename.as_mut().filter(|n| n.0 == i) {
            let q = Rect::from_min_size(pos2(x, r.min.y + 5.0), vec2(120.0, r.height() - 10.0));
            let resp = ui.put(q, egui::TextEdit::singleline(text).font(Face::Head.id(13.0)));
            let first = ui.memory(|m| m.focused()).is_none();
            if resp.lost_focus() {
                if let Some((_, t)) = app.rename.take().filter(|t| !t.1.trim().is_empty() && !ui.input(|i| i.key_pressed(Key::Escape))) {
                    app.st.boards[i].name = t.trim().to_owned();
                    app.touch();
                }
            } else if first {
                resp.request_focus();
            }
            x += 126.0;
            continue;
        }
        let on = i == app.st.active;
        let g = ui.painter().layout_no_wrap(app.st.boards[i].name.clone(), Face::Head.id(13.0), if on { TITLE } else { DIM });
        let q = Rect::from_min_size(pos2(x, r.min.y), vec2(g.size().x + 18.0, r.height()));
        if q.max.x > r.max.x - 24.0 && i > 0 {
            break;
        }
        let resp = ui.interact(q, ui.scope_id().with(("tab", i)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &app.st.boards[i].name));
        if resp.hovered() && !on {
            ui.painter().rect_filled(q, 0.0, STRIP);
        }
        ui.painter().galley(pos2(q.min.x + 9.0, q.center().y - g.size().y * 0.5), g, TEXT);
        if on {
            ui.painter().hline((q.min.x + 6.0)..=(q.max.x - 6.0), q.max.y - 2.0, Stroke::new(2.0, ACCENT));
        }
        if resp.double_clicked() {
            app.rename = Some((i, app.st.boards[i].name.clone()));
        } else if resp.clicked() {
            go = Some(i);
        } else if resp.secondary_clicked() {
            app.pop = Some(OpenPop { what: Pop::Tab(i), at: q.left_bottom(), fresh: true });
        }
        x = q.max.x;
    }
    if x + 24.0 <= r.max.x && ibtn(ui, Rect::from_min_size(pos2(x, r.min.y), vec2(24.0, r.height())), Icon::Plus, false, "New board") {
        app.new_board();
    }
    if let Some(i) = go {
        app.go_board(i);
    }
}

fn search(app: &mut App, ui: &mut Ui, r: Rect) {
    let id = egui::Id::unique("search");
    let focus = ui.memory(|m| m.has_focus(id));
    if focus {
        let (up, down, enter) = ui.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, Key::ArrowUp), i.consume_key(egui::Modifiers::NONE, Key::ArrowDown), i.key_pressed(Key::Enter)));
        let n = app.search.hits.len();
        if n > 0 && (up || down) {
            app.search.sel = (app.search.sel + if down { 1 } else { n - 1 }) % n;
        }
        app.search.go |= enter;
    }
    // Enter counts for the text as it is now, not for an older list.
    if app.search.go && !app.search.busy && app.search.due.is_none() {
        app.search.go = false;
        if let Some(t) = app.search.hits.get(app.search.sel).cloned() {
            pick(app, ui, &t);
            return;
        }
    }
    ui.painter().rect(r, 0.0, Color32::from_rgb(10, 11, 12), Stroke::new(1.0, if focus { EDGE_HOT } else { GRID2 }), StrokeKind::Inside);
    icon(ui.painter(), Rect::from_center_size(pos2(r.min.x + 13.0, r.center().y), vec2(15.0, 15.0)), Icon::Search, if app.search.busy { ACCENT } else { DIM });
    let q = Rect::from_min_max(pos2(r.min.x + 24.0, r.min.y), pos2(r.max.x - 4.0, r.max.y));
    let edit = egui::TextEdit::singleline(&mut app.search.text)
        .id(id)
        .font(Face::Regular.id(13.5))
        .hint_text("Search the wiki")
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::symmetric(2, 0))
        .align(egui::Align2::LEFT_CENTER)
        .desired_width(q.width());
    let resp = ui.put(q, edit);
    if std::mem::take(&mut app.search.focus) {
        resp.request_focus();
        ui.ctx().request_repaint();
    }
    if resp.gained_focus() || resp.clicked() {
        app.finish_edit();
        app.pop = None;
        app.search.open = true;
    }
    if resp.changed() {
        app.search.open = true;
        app.search.go = false;
        app.search.sel = 0;
        app.search.due = Some(Instant::now() + Duration::from_millis(160));
        if app.search.text.trim().is_empty() {
            app.search.hits.clear();
        }
    }
    if let Some(t) = app.search.due {
        let left = t.saturating_duration_since(Instant::now());
        if left.is_zero() {
            app.search.due = None;
            app.start_search();
        } else {
            ui.ctx().request_repaint_after(left);
        }
    }
    if ui.input(|i| i.key_pressed(Key::Escape)) {
        app.search.open = false;
        app.search.go = false;
    }
    let s = &app.search;
    if !s.open || s.text.trim().is_empty() {
        return;
    }
    let mut chosen = None;
    let (area, _) = panel(ui.ctx(), egui::Id::unique("hits"), pos2(r.min.x, r.max.y + 3.0), r.width(), |ui| {
        if s.hits.is_empty() {
            row(ui, if s.busy || s.due.is_some() { "Searching …" } else { "Nothing found" }, "", false);
        }
        egui::ScrollArea::vertical().max_height((ui.ctx().content_rect().height() - 80.0).max(100.0)).show(ui, |ui| {
            for (i, h) in s.hits.iter().enumerate() {
                let here = app.board().items.iter().any(|t| t.page == *h);
                if row(ui, h, if here { "on the grid" } else { "" }, i == s.sel).clicked() {
                    chosen = Some(h.clone());
                }
            }
        });
    });
    if let Some(t) = chosen {
        pick(app, ui, &t);
    } else if ui.input(|i| i.pointer.any_pressed() && i.pointer.latest_pos().is_some_and(|p| !area.contains(p) && !r.contains(p))) {
        app.search.open = false;
    }
}

fn pick(app: &mut App, ui: &Ui, title: &str) {
    app.open_page(title, None);
    app.search = Search { seq: app.search.seq + 1, ..Default::default() };
    // From here on the keys move the camera again.
    ui.memory_mut(|m| m.surrender_focus(egui::Id::unique("search")));
}

fn swatches(ui: &mut Ui, cur: Option<u8>) -> Option<u8> {
    let mut out = None;
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    let step = ((r.width() - 12.0) / ZONES.len() as f32).min(28.0);
    let x0 = r.center().x - step * ZONES.len() as f32 * 0.5;
    for i in 0..ZONES.len() {
        // "No colour" is the last one.
        let c = (i + 1) % ZONES.len();
        let q = Rect::from_min_size(pos2(x0 + step * i as f32, r.min.y), vec2(step, r.height()));
        let resp = ui.interact(q, ui.scope_id().with(("colour", c)), Sense::click());
        let tip = if c == 0 { "No colour".to_owned() } else { format!("Colour {c}") };
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));
        let s = Rect::from_center_size(q.center(), vec2(18.0, 18.0));
        if c == 0 {
            ui.painter().rect_stroke(s, 0.0, Stroke::new(1.0, EDGE), StrokeKind::Inside);
            ui.painter().line_segment([s.left_bottom(), s.right_top()], Stroke::new(1.5, BAD));
        } else {
            ui.painter().rect_filled(s, 0.0, ZONES[c]);
        }
        if cur == Some(c as u8) || resp.hovered() {
            ui.painter().rect_stroke(s.expand(3.0), 0.0, Stroke::new(1.5, if cur == Some(c as u8) { TITLE } else { EDGE_HOT }), StrokeKind::Inside);
        }
        if resp.clicked() {
            out = Some(c as u8);
        }
    }
    out
}

// ---- lists -----------------------------------------------------------------

/// Draws the open list, if it belongs to this window (`None` = main window).
pub fn popups(app: &mut App, ctx: &egui::Context, win: Option<u64>) {
    let Some(pop) = &app.pop else { return };
    let owner = match pop.what {
        Pop::WinMap(id) | Pop::WinVer(id) => Some(id),
        _ => None,
    };
    if owner != win {
        return;
    }
    let (what, at, fresh) = (pop.what.clone(), pop.at, pop.fresh);
    let head = |ui: &mut Ui, t: &str| {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
        ui.painter().text(r.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, t, Face::Head.id(12.0), DIM);
    };
    let width = match what {
        Pop::TileVer(_) | Pop::WinVer(_) => 280.0,
        Pop::Item(_) => 270.0,
        _ => 200.0,
    };
    // What the click leads to: another list, or none.
    let mut next: Option<Option<Pop>> = None;
    let (area, _) = panel(ctx, egui::Id::unique(("pop", win)), at, width, |ui| match &what {
        Pop::MapWhere => {
            head(ui, "OPEN A MAP");
            if row(ui, "On the grid", "", false).clicked() {
                next = Some(Some(Pop::MapPick { own: false }));
            }
            if row(ui, "In its own window", "", false).clicked() {
                next = Some(Some(Pop::MapPick { own: true }));
            }
        }
        Pop::MapPick { .. } | Pop::TileMap(_) | Pop::WinMap(_) => {
            if let Pop::MapPick { own } = what {
                head(ui, if own { "MAP IN ITS OWN WINDOW" } else { "MAP ON THE GRID" });
            }
            let cur = app.map_of(&what);
            egui::ScrollArea::vertical().max_height((ui.ctx().content_rect().height() - 60.0).max(80.0)).show(ui, |ui| {
                for m in app.locations.clone() {
                    if row(ui, &m, "", m == cur).clicked() {
                        app.choose_map(&what, Some(m), None);
                        next = Some(None);
                    }
                }
            });
        }
        Pop::TileVer(_) | Pop::WinVer(_) => {
            let map = app.map_of(&what);
            let state = app.map_state(&map);
            app.need_live(&map);
            if !matches!(app.lives.get(&map), Some(LiveState::Failed(why, _)) if why == NO_MAP) && row(ui, LIVE, "with markers", false).clicked() {
                let v = MapVer { label: LIVE.into(), img: ImgRef { url: String::new(), w: 0.0, h: 0.0 } };
                app.choose_map(&what, None, Some(v));
                next = Some(None);
            }
            match app.vers.get(&map) {
                Some(Vers::Ready(v)) => {
                    for v in v.clone() {
                        if row(ui, &v.label, "", false).clicked() {
                            app.choose_map(&what, None, Some(v));
                            next = Some(None);
                        }
                    }
                }
                _ => {
                    row(ui, &state, "", false);
                }
            }
        }
        Pop::Item(id) => {
            if item_menu(app, ui, *id) {
                next = Some(None);
            }
        }
        Pop::Ground([x, y]) => {
            if row(ui, "Add text here", "", false).clicked() {
                app.new_note((*x, *y));
                next = Some(None);
            }
            if row(ui, "Show everything", "Home", false).clicked() {
                app.look_at_all();
                next = Some(None);
            }
        }
        Pop::Tab(i) => {
            if row(ui, "Rename", "", false).clicked() {
                app.rename = app.st.boards.get(*i).map(|b| (*i, b.name.clone()));
                next = Some(None);
            }
            if app.st.boards.len() > 1 && row(ui, "Delete board …", "", false).clicked() {
                next = Some(Some(Pop::TabDelete(*i)));
            }
        }
        Pop::TabDelete(i) => {
            head(ui, "THIS CANNOT BE UNDONE");
            let name = app.st.boards.get(*i).map(|b| b.name.clone()).unwrap_or_default();
            if row(ui, &format!("Delete “{name}”"), "", false).clicked() {
                app.drop_board(*i);
                next = Some(None);
            }
            if row(ui, "Keep it", "", false).clicked() {
                next = Some(None);
            }
        }
    });
    let outside = !fresh && ctx.input(|i| i.pointer.any_pressed() && i.pointer.latest_pos().is_some_and(|p| !area.contains(p)));
    match next {
        Some(Some(what)) => app.pop = Some(OpenPop { what, at, fresh: true }),
        Some(None) => app.pop = None,
        None if outside => app.pop = None,
        None => {
            if let Some(p) = &mut app.pop {
                p.fresh = false;
            }
        }
    }
}

/// Menu of an element. Returns whether something was chosen.
fn item_menu(app: &mut App, ui: &mut Ui, id: u64) -> bool {
    let Some(item) = app.board().item(id).cloned() else { return true };
    let group = app.group(id);
    let mut done = false;
    if let Some(c) = swatches(ui, None) {
        app.color_under(&group, c);
        done = true;
    }
    if group.len() == 1 && row(ui, "Fit to content", "", false).clicked() {
        app.fit_size(id);
        done = true;
    }
    if let Kind::Map(m) = &item.kind {
        if row(ui, "Show in its own window", "", false).clicked() {
            app.map_window(m.clone());
            done = true;
        }
        if row(ui, "Open page in browser", "", false).clicked() {
            let page = if m.live.is_some() { format!("Map:{}", m.map) } else { m.map.clone() };
            ui.ctx().open_url(egui::OpenUrl::new_tab(crate::wiki::web_url(&page)));
            done = true;
        }
    }
    if !item.page.is_empty() {
        let page = app.page_ids(id);
        if row(ui, "Select whole page", &format!("{}", page.len()), false).clicked() {
            app.sel = page.clone();
            done = true;
        }
        if row(ui, "Open page in browser", "", false).clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(crate::wiki::web_url(&item.page)));
            done = true;
        }
        if row(ui, "Remove whole page", &format!("{}", page.len()), false).clicked() {
            app.remove(&page);
            return true;
        }
    }
    let t = if group.len() > 1 { format!("Remove selection ({})", group.len()) } else { "Remove".into() };
    if row(ui, &t, "Del", false).clicked() {
        app.remove(&group);
        done = true;
    }
    done
}

// ---- text on the grid --------------------------------------------------------

pub fn note_editor(app: &mut App, ctx: &egui::Context) {
    let Some(mut e) = app.edit.take() else { return };
    let v = app.view();
    let Some(Item { r, kind: Kind::Note(n), .. }) = app.board().item(e.id).cloned() else { return };
    let z = v.z as f32;
    let r = v.cells(&r).shrink(GAP * z);
    let size = (n.size * z).clamp(9.0, 300.0);
    let mut new = n.clone();
    let mut done = false;

    // Above the text, or below it where there is no room.
    let lines = e.text.split('\n').count() as f32;
    let above = r.min.y - 38.0;
    let tools = pos2(r.min.x, if above > app.canvas.min.y + 2.0 { above } else { r.min.y + lines * size * 1.25 + 16.0 });
    panel(ctx, egui::Id::unique("note-tools"), tools, 352.0, |ui| {
        let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        let mut x = q.min.x + 5.0;
        let mut next = |w: f32| {
            x += w;
            Rect::from_min_size(pos2(x - w, q.min.y), vec2(w, q.height()))
        };
        for (t, s) in SIZES {
            let q = next(28.0);
            let resp = ui.interact(q, ui.scope_id().with(("size", t)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Size {t}")));
            let on = n.size == s;
            if on || resp.hovered() {
                ui.painter().rect_filled(q, 0.0, STRIP);
            }
            ui.painter().text(q.center(), Align2::CENTER_CENTER, t, Face::Head.id(13.0), if on { ACCENT } else { TEXT });
            if resp.clicked() {
                new.size = s;
            }
        }
        next(6.0);
        for (i, c) in INKS.into_iter().enumerate() {
            let q = next(25.0);
            let resp = ui.interact(q, ui.scope_id().with(("ink", i)), Sense::click());
            ui.painter().circle_filled(q.center(), 7.0, Color32::from_rgb(c[0], c[1], c[2]));
            if c == n.color || resp.hovered() {
                ui.painter().circle_stroke(q.center(), 10.0, Stroke::new(1.5, if c == n.color { TITLE } else { EDGE_HOT }));
            }
            if resp.clicked() {
                new.color = c;
            }
        }
        next(6.0);
        if ibtn(ui, next(26.0), Icon::Frame, n.frame, "Background") {
            new.frame = !new.frame;
        }
        if ibtn(ui, next(26.0), Icon::Trash, false, "Remove text") {
            e.text.clear();
            done = true;
        }
        if ibtn(ui, next(26.0), Icon::Check, false, "Done") {
            done = true;
        }
    });
    if new != n {
        if !e.new {
            app.remember();
        }
        (app.st.note_size, app.st.note_color, app.st.note_frame) = (new.size, new.color, new.frame);
        if let Some(i) = app.board_mut().item_mut(e.id) {
            i.kind = Kind::Note(new);
        }
        app.touch();
        e.focus = true;
    }

    let wide = e.text.split('\n').map(|l| app.measure.width(ctx, Face::Head, size, l)).fold(0.0, f32::max) + size;
    let width = if n.auto { wide.max(170.0) } else { r.width() - 2.0 * PAD * z };
    egui::Area::new(egui::Id::unique("note-edit")).order(egui::Order::Middle).fixed_pos(r.min).constrain(false).fade_in(false).show(ctx, |ui| {
        ui.set_clip_rect(app.canvas);
        egui::Frame::new().fill(Color32::from_rgb(24, 26, 29)).stroke(Stroke::new(1.0, ACCENT)).inner_margin(egui::Margin::symmetric((PAD * z).min(40.0) as i8, 3)).show(ui, |ui| {
            let resp = ui.add(
                egui::TextEdit::multiline(&mut e.text)
                    .font(Face::Head.id(size))
                    .text_color(Color32::from_rgb(n.color[0], n.color[1], n.color[2]))
                    .hint_text("Text")
                    .frame(egui::Frame::NONE)
                    .margin(egui::Margin::ZERO)
                    .desired_rows(1)
                    .desired_width(width),
            );
            if e.focus {
                resp.request_focus();
                e.focus = false;
            }
        });
    });
    let (esc, enter) = ctx.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Enter) && i.modifiers.command));
    app.edit = Some(e);
    if done || esc || enter {
        app.finish_edit();
    }
}

/// The search of an interactive map on the grid, while it is typed into.
pub fn find_in_tile(app: &mut App, ctx: &egui::Context) {
    let Some((id, _)) = app.finding else { return };
    if app.st.map_wins.iter().any(|w| w.id == id) {
        return;
    }
    let item = app.board().item(id).cloned();
    let Some(Item { r, kind: Kind::Map(mut m), .. }) = item else {
        app.finding = None;
        return;
    };
    let v = app.view();
    let z = v.z as f32;
    let g = app.tile_geo(v.cells(&r).shrink(GAP * z), z, &m, 1.0);
    let old = m.live.clone();
    if let Some(l) = &mut m.live {
        app.find_editor(ctx, id, g.find_field(), l);
    }
    if m.live != old {
        if let Some(i) = app.board_mut().item_mut(id) {
            i.kind = Kind::Map(m);
        }
        app.touch();
    }
}

// ---- separate map windows ------------------------------------------------------

pub fn map_windows(app: &mut App, ctx: &egui::Context) {
    let ids: Vec<u64> = app.st.map_wins.iter().map(|w| w.id).collect();
    for id in ids {
        let Some(mut w) = app.st.map_wins.iter().find(|w| w.id == id).cloned() else { continue };
        let before = w.clone();
        let title = format!("{} – map {id}", w.sel.map);
        let quiet = std::env::var_os("TWB_QUIET").is_some();
        let builder = egui::ViewportBuilder::default()
            .with_title(&title)
            .with_decorations(false)
            .with_inner_size(vec2(960.0, 660.0))
            .with_min_inner_size(vec2(260.0, 180.0))
            .with_active(!quiet)
            .with_window_level(level(w.on_top));
        let close = ctx.show_viewport_immediate(egui::ViewportId::from_hash_of(("map", id)), builder, |ui, class| {
            let native = app.native && class != egui::ViewportClass::EmbeddedWindow;
            let close = map_window(app, ui, &mut w, native);
            if native {
                place_window(app, ui.ctx(), &mut w, &title);
            }
            close
        });
        // A list may have changed the map while the window was drawn.
        if let Some(s) = app.st.map_wins.iter_mut().find(|w| w.id == id) {
            if s.sel != before.sel {
                (w.sel, w.cam, w.zoom) = (s.sel.clone(), s.cam, s.zoom);
            }
            *s = w.clone();
        }
        if close {
            app.st.map_wins.retain(|w| w.id != id);
            app.handles.remove(&format!("map{id}"));
            app.settle.remove(&id);
            app.touch();
        } else if w != before {
            app.touch();
        }
    }
}

/// Puts a new window where it was last time, later remembers where it is.
fn place_window(app: &mut App, ctx: &egui::Context, w: &mut MapWin, title: &str) {
    let key = format!("map{}", w.id);
    let Some(h) = app.handles.get(&key).copied().or_else(|| win::find(title, true)) else {
        ctx.request_repaint();
        return;
    };
    app.handles.insert(key, h);
    let n = app.settle.entry(w.id).or_insert(0);
    if *n < 4 {
        *n += 1;
        if let Some(r) = &w.win {
            win::set(h, r);
            if *n == 4 && r.max {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            }
        }
        ctx.request_repaint();
    } else {
        remember_place(&mut w.win, h);
    }
}

/// Takes over the current place; a maximized window keeps its normal size.
pub fn remember_place(at: &mut Option<WinRect>, h: isize) -> bool {
    let Some(now) = win::get(h) else { return false };
    let new = match at {
        Some(old) if now.max => WinRect { max: true, ..*old },
        _ => now,
    };
    let changed = *at != Some(new);
    *at = Some(new);
    changed
}

/// Contents of a map window. Returns whether it should be closed.
fn map_window(app: &mut App, ui: &mut Ui, w: &mut MapWin, native: bool) -> bool {
    let full = ui.max_rect();
    let r = Rect::from_min_size(full.min, vec2(full.width(), 28.0));
    let area = Rect::from_min_max(pos2(full.min.x, r.max.y), full.max);
    let resp = ui.interact(area, ui.scope_id().with(("map", w.id)), Sense::click_and_drag());
    let p = ui.painter().with_clip_rect(area);
    p.rect_filled(area, 0.0, Color32::from_rgb(9, 10, 11));

    if w.sel.live.is_some() {
        app.need_live(&w.sel.map);
    }
    let im = app.live_map(&w.sel);
    let img = if w.sel.live.is_some() { im.as_ref().map(|m| m.base.clone()) } else { w.sel.img.clone() };
    if let Some(img) = img {
        let size = app.images.size(&img.url).unwrap_or(vec2(img.w, img.h));
        // Beside the list of an interactive map there is less room.
        let geo = |w: &MapWin| {
            let live = w.sel.live.as_deref().filter(|_| im.is_some());
            let mut g = Geo::new(area, 1.0, live.unwrap_or(&Live { panel: false, ..Default::default() }), area);
            let s = (g.map.width() / size.x.max(1.0)).min(g.map.height() / size.y.max(1.0)) * w.zoom as f32;
            g.pic = Rect::from_min_size(g.map.center() - vec2(w.cam[0] as f32 * size.x, w.cam[1] as f32 * size.y) * s, size * s);
            g.mark = 26.0;
            g
        };
        let mut g = geo(w);
        let at = ui.input(|i| i.pointer.latest_pos());
        let mut hot = None;
        if let (Some(im), Some(p), true) = (&im, at, resp.contains_pointer()) {
            hot = Some(app.live_part(&w.sel, im, &g, p));
        }
        let begun = ui.input(|i| i.pointer.press_origin());
        let on_list = im.is_some() && begun.is_some_and(|p| g.panel.contains(p));
        let (mut steps, _) = if resp.contains_pointer() { wheel(ui) } else { (0.0, 0.0) };
        if let (Some(im), Some(l)) = (&im, &mut w.sel.live) {
            if steps != 0.0 && hot.as_ref().is_some_and(Part::in_panel) {
                app.live_scroll(l, im, &g, -steps as f32 * 63.0);
                steps = 0.0;
            }
            if resp.dragged() && on_list && begun.is_some_and(|p| p.x > g.panel.max.x - 12.0) {
                let by = resp.drag_delta().y * app.live_bar(l, im, &g);
                app.live_scroll(l, im, &g, by);
            }
        }
        let on_map = hot.as_ref().is_none_or(|h| *h == Part::Map);
        if resp.double_clicked() && on_map {
            (w.cam, w.zoom) = ([0.5, 0.5], 1.0);
        } else if let (Some(im), Some(part), true) = (&im, &hot, resp.clicked()) {
            match app.live_click(&mut w.sel, im, part) {
                Some(Then::Follow(u)) => app.follow(&u, w.id),
                Some(Then::Go(m)) => {
                    let p = im.marks[m].at;
                    (w.cam, w.zoom) = ([p.x as f64, p.y as f64], w.zoom.max(3.0));
                }
                Some(Then::Home) => (w.cam, w.zoom) = ([0.5, 0.5], 1.0),
                Some(Then::Type) => app.finding = Some((w.id, true)),
                None => {}
            }
        }

        let dt = ui.input(|i| i.stable_dt).min(0.05);
        let mut shift = if on_list { egui::Vec2::ZERO } else { -resp.drag_delta() };
        let keys = wasd(ui);
        if keys != egui::Vec2::ZERO {
            shift += keys * 1200.0 * dt;
            ui.ctx().request_repaint();
        }
        g = geo(w);
        if let (true, Some(m)) = (steps != 0.0, at) {
            let z = (w.zoom * 2f64.powf(steps / 4.0)).clamp(0.25, 60.0);
            // The point under the mouse stays where it is.
            let d = m - g.map.center();
            let k = 1.0 - w.zoom / z;
            w.cam[0] += d.x as f64 * k / g.pic.width() as f64;
            w.cam[1] += d.y as f64 * k / g.pic.height() as f64;
            w.zoom = z;
            g = geo(w);
        }
        w.cam[0] = (w.cam[0] + (shift.x / g.pic.width()) as f64).clamp(0.0, 1.0);
        w.cam[1] = (w.cam[1] + (shift.y / g.pic.height()) as f64).clamp(0.0, 1.0);
        g = geo(w);
        match &im {
            Some(im) => {
                app.draw_live(&p, &w.sel, im, &g, hot.as_ref());
                if let Some(l) = &mut w.sel.live {
                    app.find_editor(ui.ctx(), w.id, g.find_field(), l);
                }
                if let Some(part) = &hot {
                    app.live_tip(ui, &w.sel, part);
                    if !matches!(part, Part::Map | Part::Panel | Part::Card | Part::Bar) {
                        ui.ctx().set_cursor_icon(if *part == Part::Find { CursorIcon::Text } else { CursorIcon::PointingHand });
                    }
                }
            }
            None => app.picture_at(&p, g.pic, area.center(), &img, 14.0),
        }
        if resp.dragged() && !on_list {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
    } else {
        let t = if w.sel.live.is_some() { app.live_state(&w.sel.map) } else { app.map_state(&w.sel.map) };
        p.text(area.center(), Align2::CENTER_CENTER, t, Face::Regular.id(14.0), DIM);
    }

    bar_back(ui, r, native);
    let (right, mut close) = window_buttons(ui, r, &mut w.on_top);
    let room = right - r.min.x - 20.0;
    let a = Rect::from_min_size(r.min, vec2((room * 0.42).min(170.0), r.height() - 1.0));
    let b = Rect::from_min_size(a.right_top(), vec2((room * 0.58).min(280.0), r.height() - 1.0));
    for (q, t, what) in [(a, w.sel.map.clone(), Pop::WinMap(w.id)), (b, if w.sel.ver.is_empty() { "…".into() } else { w.sel.ver.clone() }, Pop::WinVer(w.id))] {
        let resp = ui.interact(q, ui.scope_id().with(("list", format!("{what:?}"))), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &t));
        if resp.hovered() {
            ui.painter().rect_filled(q, 0.0, Color32::from_rgb(48, 52, 56));
        }
        let text = Rect::from_min_max(q.min, pos2(q.max.x - 20.0, q.max.y));
        draw_label(ui, text, &t, if resp.hovered() { TITLE } else { TEXT });
        icon(ui.painter(), Rect::from_center_size(pos2(q.max.x - 12.0, q.center().y), vec2(12.0, 12.0)), Icon::Down, DIM);
        if resp.clicked() {
            app.pop = Some(OpenPop { what, at: q.left_bottom(), fresh: true });
        }
    }
    popups(app, ui.ctx(), Some(w.id));
    edges(ui, native);
    close |= ui.input(|i| i.viewport().close_requested());
    close
}

fn draw_label(ui: &Ui, r: Rect, t: &str, c: Color32) {
    ui.painter().with_clip_rect(r.intersect(ui.clip_rect())).text(Pos2::new(r.min.x + 10.0, r.center().y), Align2::LEFT_CENTER, t, Face::Head.id(13.0), c);
}
