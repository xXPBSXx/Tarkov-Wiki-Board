//! State of the program and everything that changes it. Input is handled in
//! `input.rs`, drawing in `draw.rs` and `ui.rs`.

use crate::draw::Vers;
use crate::images::Images;
use crate::imap::{self, IMap, LiveState, LIVE, NO_MAP};
use crate::input::{Drag, Fly, Hit, Mode, View};
use crate::layout::{Face, Laid, Layouter, Measure};
use crate::model::*;
use crate::net::Net;
use crate::place;
use crate::store::Store;
use crate::wiki;
use egui::{Pos2, Rect, Vec2};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Half of the gap between two neighbouring elements, in world units. The
/// colour of the grid shows through here.
pub const GAP: f32 = 3.0;
/// Height of the title strip of an element.
pub const STRIP_H: f32 = 22.0;
pub const PAD: f32 = 8.0;
pub const TITLE_MAIN: &str = "Tarkov Wiki Board";

pub enum Msg {
    Found { seq: u64, hits: Vec<String>, last: bool },
    Page { req: u64, res: Result<(wiki::Page, bool), String> },
    Vers { map: String, res: Result<Vec<MapVer>, String> },
    Locations(Vec<String>),
    Live { map: String, res: Result<IMap, String> },
    Files { names: Vec<String>, found: HashMap<String, ImgRef> },
    Say(String),
}

/// A page on its way.
pub struct Req {
    pub id: u64,
    pub title: String,
    pub board: usize,
    pub near: [f64; 2],
}

#[derive(Default)]
pub struct Search {
    /// Enter was pressed before the list for this text was there.
    pub go: bool,
    pub text: String,
    pub hits: Vec<String>,
    pub sel: usize,
    pub open: bool,
    pub busy: bool,
    pub seq: u64,
    pub due: Option<Instant>,
    pub focus: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Pop {
    MapWhere,
    MapPick { own: bool },
    TileMap(u64),
    TileVer(u64),
    WinMap(u64),
    WinVer(u64),
    Item(u64),
    Ground([i32; 2]),
    Tab(usize),
    TabDelete(usize),
}

pub struct OpenPop {
    pub what: Pop,
    pub at: Pos2,
    /// Opened in this frame; the same click must not close it again.
    pub fresh: bool,
}

pub struct Edit {
    pub id: u64,
    pub text: String,
    pub focus: bool,
    pub new: bool,
}

struct Snap {
    board: usize,
    items: Vec<Item>,
    cells: HashMap<(i32, i32), u8>,
}

pub struct App {
    pub st: State,
    pub net: Arc<Net>,
    pub images: Images,
    pub measure: Measure,
    laid: HashMap<u64, (usize, i32, Arc<Laid>)>,
    store: Store,
    changed: Option<Instant>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    pub ctx: egui::Context,

    pub search: Search,
    pub mode: Mode,
    pub drag: Option<Drag>,
    pub sel: HashSet<u64>,
    pub edit: Option<Edit>,
    pub pop: Option<OpenPop>,
    pub hover: Hit,
    /// Zoom the camera is moving to.
    pub zoom_to: f64,
    pub anchor: Option<Pos2>,
    pub speed: Vec2,
    pub fly: Option<Fly>,
    pub back: Option<(u64, [f64; 2], f64)>,
    /// Elements gliding into their final place.
    pub slide: HashMap<u64, (Vec2, Instant)>,
    /// Page whose elements light up for a moment.
    pub flash: Option<(String, Instant)>,
    undo: Vec<Snap>,
    redo: Vec<Snap>,
    pub reqs: Vec<Req>,
    next_req: u64,
    pub vers: HashMap<String, Vers>,
    /// Interactive maps, and pictures of their markers (`None` = not there).
    pub lives: HashMap<String, LiveState>,
    pub files: HashMap<String, Option<ImgRef>>,
    asked: HashSet<(String, usize)>,
    /// Laid out cards: known pictures, width, content.
    #[allow(clippy::type_complexity)]
    pub cards: HashMap<(String, String), (usize, f32, Arc<Laid>)>,
    /// Map whose search is being typed into; `true` until it has the focus.
    pub finding: Option<(u64, bool)>,
    /// New map elements that take the shape of their map once it is known.
    shapeless: HashSet<u64>,
    pub locations: Vec<String>,
    pub toast: Option<(String, Instant)>,
    pub rename: Option<(usize, String)>,
    pub canvas: Rect,
    /// Real windows are present (not a test).
    pub native: bool,
    pub handles: HashMap<String, isize>,
    /// Frames since a map window was opened, until it has found its place.
    pub settle: HashMap<u64, u8>,
}

impl App {
    pub fn new(ctx: &egui::Context, dir: PathBuf, offline: bool, native: bool) -> Self {
        crate::look::setup(ctx);
        let (store, st) = Store::open(&dir);
        let net = Net::new(&dir, offline);
        let c = ctx.clone();
        if let Ok(mut w) = net.browser.wake.lock() {
            *w = Some(Box::new(move || c.request_repaint()));
        }
        let (tx, rx) = channel();
        let zoom_to = st.boards[st.active].zoom;
        let app = Self {
            images: Images::new(net.clone(), ctx),
            settle: st.map_wins.iter().map(|m| (m.id, 0)).collect(),
            st,
            net,
            measure: Measure::default(),
            laid: HashMap::new(),
            store,
            changed: None,
            tx,
            rx,
            ctx: ctx.clone(),
            search: Search::default(),
            mode: Mode::Move,
            drag: None,
            sel: HashSet::new(),
            edit: None,
            pop: None,
            hover: Hit::Empty,
            zoom_to,
            anchor: None,
            speed: Vec2::ZERO,
            fly: None,
            back: None,
            slide: HashMap::new(),
            flash: None,
            undo: vec![],
            redo: vec![],
            reqs: vec![],
            next_req: 1,
            vers: HashMap::new(),
            lives: HashMap::new(),
            files: HashMap::new(),
            asked: HashSet::new(),
            cards: HashMap::new(),
            finding: None,
            shapeless: HashSet::new(),
            locations: wiki::LOCATIONS.iter().map(|s| s.to_string()).collect(),
            toast: None,
            rename: None,
            canvas: Rect::ZERO,
            native,
            handles: HashMap::new(),
        };
        app.load_locations();
        app
    }

    // ---- boards and history ----------------------------------------------

    pub fn board(&self) -> &Board {
        &self.st.boards[self.st.active]
    }
    pub fn board_mut(&mut self) -> &mut Board {
        let a = self.st.active;
        &mut self.st.boards[a]
    }
    pub fn view(&self) -> View {
        let b = self.board();
        View { r: self.canvas, cam: b.cam, z: b.zoom }
    }
    /// Something worth saving has changed.
    pub fn touch(&mut self) {
        self.changed.get_or_insert_with(Instant::now);
    }
    pub fn say(&mut self, t: impl Into<String>) {
        self.toast = Some((t.into(), Instant::now()));
        self.ctx.request_repaint();
    }

    fn snap(&self) -> Snap {
        let b = self.board();
        Snap { board: self.st.active, items: b.items.clone(), cells: b.cells.clone() }
    }
    /// Remembers the board as it is, before something is changed.
    pub fn remember(&mut self) {
        let s = self.snap();
        self.undo.push(s);
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.touch();
    }
    pub fn step(&mut self, back: bool) {
        self.finish_edit();
        let Some(s) = (if back { self.undo.pop() } else { self.redo.pop() }) else { return };
        if s.board >= self.st.boards.len() {
            return;
        }
        self.go_board(s.board);
        let now = self.snap();
        if back {
            self.redo.push(now)
        } else {
            self.undo.push(now)
        }
        let b = self.board_mut();
        let old = std::mem::replace(&mut b.items, s.items);
        b.cells = s.cells;
        // What is set in an interactive map is no step of its own.
        for i in &mut b.items {
            let now = old.iter().find(|o| o.id == i.id).map(|o| &o.kind);
            if let (Kind::Map(m), Some(Kind::Map(n))) = (&mut i.kind, now) {
                if m.live.is_some() && n.live.is_some() && m.map == n.map {
                    m.live = n.live.clone();
                }
            }
        }
        self.sel.clear();
        self.fill_maps();
        self.touch();
    }

    /// Leaves everything that belongs to the board shown so far.
    fn leave_board(&mut self) {
        self.zoom_to = self.board().zoom;
        self.sel.clear();
        self.drag = None;
        self.fly = None;
        self.back = None;
        self.hover = Hit::Empty;
        self.finding = None;
        self.touch();
    }
    pub fn go_board(&mut self, i: usize) {
        if i == self.st.active || i >= self.st.boards.len() {
            return;
        }
        self.finish_edit();
        self.st.active = i;
        self.leave_board();
    }
    pub fn new_board(&mut self) {
        let n = (1..).find(|n| self.st.boards.iter().all(|b| b.name != format!("Board {n}"))).unwrap_or(1);
        self.st.boards.push(Board::new(format!("Board {n}")));
        self.go_board(self.st.boards.len() - 1);
    }
    pub fn drop_board(&mut self, i: usize) {
        if self.st.boards.len() < 2 || i >= self.st.boards.len() {
            return;
        }
        self.finish_edit();
        self.st.boards.remove(i);
        // Positions in the history and in open requests refer to the old list.
        self.undo.clear();
        self.redo.clear();
        self.reqs.clear();
        let a = self.st.active;
        self.st.active = if a > i { a - 1 } else { a.min(self.st.boards.len() - 1) };
        self.leave_board();
    }

    /// Saves when there is something to save; `now` waits until it is written.
    pub fn persist(&mut self, now: bool) {
        if now {
            self.finish_edit();
            if let Err(e) = self.store.save_now(&self.st) {
                self.say(format!("Saving failed: {e}"));
            }
            self.changed = None;
        } else if let Some(t) = self.changed {
            let wait = Duration::from_millis(700);
            if t.elapsed() >= wait && self.drag.is_none() {
                self.store.save(&self.st);
                self.changed = None;
            } else {
                self.ctx.request_repaint_after(wait);
            }
        }
    }

    // ---- wiki ------------------------------------------------------------

    pub fn start_search(&mut self) {
        let q = self.search.text.trim().to_owned();
        self.search.seq += 1;
        self.search.sel = 0;
        self.search.busy = false;
        if q.is_empty() {
            self.search.hits.clear();
            return;
        }
        if let Some(t) = q.contains("/wiki/").then(|| wiki::title_from_link(&q)).flatten() {
            self.search.hits = vec![t];
            return;
        }
        self.search.busy = true;
        let (seq, tx, net, ctx) = (self.search.seq, self.tx.clone(), self.net.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let mut hits = match net.get(&wiki::suggest_url(&q)) {
                Ok(d) => wiki::parse_suggest(&d),
                Err(e) => {
                    let _ = tx.send(Msg::Say(format!("Search: {e}")));
                    vec![]
                }
            };
            let _ = tx.send(Msg::Found { seq, hits: hits.clone(), last: false });
            ctx.request_repaint();
            if let Ok(d) = net.get(&wiki::search_url(&q)) {
                for t in wiki::parse_search(&d) {
                    if !hits.contains(&t) {
                        hits.push(t);
                    }
                }
            }
            let _ = tx.send(Msg::Found { seq, hits, last: true });
            ctx.request_repaint();
        });
    }

    /// Opens a wiki page as a block of elements next to `near`.
    pub fn open_page(&mut self, title: &str, near: Option<[f64; 2]>) {
        if self.reqs.iter().any(|r| r.title == title && r.board == self.st.active) {
            return;
        }
        let near = near.unwrap_or(self.board().cam);
        let id = self.next_req;
        self.next_req += 1;
        self.reqs.push(Req { id, title: title.to_owned(), board: self.st.active, near });
        let (title, tx, net, ctx) = (title.to_owned(), self.tx.clone(), self.net.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let res = net.page(&title).and_then(|(d, old)| wiki::parse_page(&d).map(|p| (p, old)));
            let _ = tx.send(Msg::Page { req: id, res });
            ctx.request_repaint();
        });
    }

    /// A link inside an element was clicked.
    pub fn follow(&mut self, link: &str, from: u64) {
        let Some(t) = link.strip_prefix("wiki:") else {
            // Anybody can write into the wiki: only ordinary web addresses.
            if link.starts_with("https://") || link.starts_with("http://") {
                self.ctx.open_url(egui::OpenUrl::new_tab(link));
            }
            return;
        };
        if self.board().items.iter().any(|i| i.page == t) {
            self.show_page(t);
            return;
        }
        let near = self.board().item(from).map(|i| mid(&i.r));
        self.open_page(t, near);
    }

    /// Moves the camera to the elements of a page that is already there.
    fn show_page(&mut self, page: &str) {
        let r = self.board().items.iter().filter(|i| i.page == page).map(|i| i.r).reduce(|a, b| a.union(&b));
        if let Some(r) = r {
            self.look_at(&r, false);
            self.flash = Some((page.to_owned(), Instant::now()));
        }
    }

    fn load_locations(&self) {
        let (tx, net, ctx) = (self.tx.clone(), self.net.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            if let Ok((d, _)) = net.page("Map of Tarkov") {
                let _ = tx.send(Msg::Locations(wiki::parse_locations(&d)));
                ctx.request_repaint();
            }
        });
    }

    /// Makes sure the versions of a map are known or on their way.
    pub fn need_vers(&mut self, map: &str) {
        match self.vers.get(map) {
            Some(Vers::Failed(_, t)) if t.elapsed() > Duration::from_secs(15) => {}
            Some(_) => return,
            None => {}
        }
        let cached = self.net.cached_page(map).and_then(|d| wiki::parse_map_versions(&d).ok()).filter(|v| !v.is_empty());
        self.vers.insert(map.to_owned(), cached.map(Vers::Ready).unwrap_or(Vers::Loading));
        let (map, tx, net, ctx) = (map.to_owned(), self.tx.clone(), self.net.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let res = net.page(&map).and_then(|(d, _)| wiki::parse_map_versions(&d));
            let _ = tx.send(Msg::Vers { map, res });
            ctx.request_repaint();
        });
    }

    /// Makes sure an interactive map is known or on its way.
    pub fn need_live(&mut self, map: &str) {
        match self.lives.get(map) {
            Some(LiveState::Failed(_, t)) if t.elapsed() > Duration::from_secs(20) => {}
            Some(_) => return,
            None => {}
        }
        let old = imap::load(map, |name, _| self.net.cached_page(name).ok_or_else(String::new));
        self.lives.insert(map.to_owned(), old.map_or(LiveState::Loading, |m| LiveState::Ready(Arc::new(m))));
        let (map, tx, net, ctx) = (map.to_owned(), self.tx.clone(), self.net.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let res = imap::load(&map, |name, url| net.kept(name, url));
            let _ = tx.send(Msg::Live { map, res });
            ctx.request_repaint();
        });
    }

    /// Asks for the addresses of the pictures of a marker, together with
    /// others of the same map.
    pub fn need_files(&mut self, map: &str, im: &IMap, mark: usize) {
        for f in im.files_of(mark).into_iter().filter(|f| !self.files.contains_key(f)) {
            let Some(part) = im.pics.iter().position(|p| *p == f).map(|i| i / 50) else { continue };
            if !self.asked.insert((map.to_owned(), part)) {
                continue;
            }
            let names: Vec<String> = im.pics.iter().skip(part * 50).take(50).cloned().collect();
            let (map, tx, net, ctx) = (map.to_owned(), self.tx.clone(), self.net.clone(), self.ctx.clone());
            std::thread::spawn(move || {
                let found = net.kept(&format!("Map pictures:{map} {part}"), &imap::files_url(&names)).map(|d| imap::parse_files(&d)).unwrap_or_default();
                let _ = tx.send(Msg::Files { names, found });
                ctx.request_repaint();
            });
        }
    }

    /// Fills in what was not known yet when a map was chosen: its picture, and
    /// the first version if there is no interactive map.
    fn fill_maps(&mut self) {
        let mut hit = false;
        let (vers, lives) = (&self.vers, &self.lives);
        let on_boards = self.st.boards.iter_mut().flat_map(|b| b.items.iter_mut()).filter_map(|i| match &mut i.kind {
            Kind::Map(m) => Some(m),
            _ => None,
        });
        let in_windows = self.st.map_wins.iter_mut().map(|w| &mut w.sel);
        for m in on_boards.chain(in_windows) {
            if m.live.is_some() {
                match lives.get(&m.map) {
                    Some(LiveState::Ready(im)) if m.img.as_ref() != Some(&im.base) => {
                        m.img = Some(im.base.clone());
                        hit = true;
                    }
                    Some(LiveState::Failed(why, _)) if why == NO_MAP => {
                        (m.live, m.img, m.ver) = (None, None, String::new());
                        hit = true;
                    }
                    _ => {}
                }
            }
            if m.live.is_none() && m.img.is_none() {
                if let Some(v) = first_ver(vers, &m.map) {
                    m.ver = v.label;
                    m.img = Some(v.img);
                    hit = true;
                }
            }
        }
        let ready = |i: &&Item| self.shapeless.contains(&i.id) && matches!(&i.kind, Kind::Map(m) if m.img.is_some());
        let new: Vec<Item> = self.board().items.iter().filter(ready).cloned().collect();
        for i in new {
            self.shapeless.remove(&i.id);
            let (w, h) = self.size_for(&i.kind, "");
            let (x, y) = place::nearest_free(&[GRect::new(0, 0, w, h)], &self.rects_without(&[i.id]), (i.r.x as f32, i.r.y as f32));
            if let Some(i) = self.board_mut().item_mut(i.id) {
                i.r = GRect::new(x, y, w, h);
            }
        }
        if hit {
            self.touch();
        }
    }

    pub fn messages(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Found { seq, hits, last } => {
                    if seq == self.search.seq {
                        self.search.hits = hits;
                        self.search.busy = !last;
                        self.search.sel = self.search.sel.min(self.search.hits.len().saturating_sub(1));
                    }
                }
                Msg::Locations(l) => self.locations = l,
                Msg::Files { names, mut found } => {
                    for n in names {
                        let img = found.remove(&n);
                        self.files.insert(n, img);
                    }
                }
                Msg::Live { map, res } => {
                    match res {
                        Ok(m) => {
                            self.lives.insert(map, LiveState::Ready(Arc::new(m)));
                            self.cards.clear();
                        }
                        // A refresh that fails does not take away what is known.
                        Err(_) if matches!(self.lives.get(&map), Some(LiveState::Ready(_))) => {}
                        Err(e) => {
                            self.lives.insert(map, LiveState::Failed(e, Instant::now()));
                        }
                    }
                    self.fill_maps();
                }
                Msg::Say(t) => self.say(t),
                Msg::Vers { map, res } => {
                    match res {
                        Ok(v) if !v.is_empty() => {
                            self.vers.insert(map, Vers::Ready(v));
                        }
                        // A refresh that fails does not take away what is known.
                        _ if matches!(self.vers.get(&map), Some(Vers::Ready(_))) => {}
                        r => {
                            let why = r.err().unwrap_or_else(|| "the wiki has no map picture for it".into());
                            self.vers.insert(map, Vers::Failed(why, Instant::now()));
                        }
                    }
                    self.fill_maps();
                }
                Msg::Page { req, res } => {
                    let Some(i) = self.reqs.iter().position(|r| r.id == req) else { continue };
                    let r = self.reqs.remove(i);
                    match res {
                        Ok((p, old)) => {
                            if old {
                                self.say(format!("No connection – “{}” is the copy from last time", p.title));
                            }
                            self.add_page(p, r.board, r.near)
                        }
                        Err(e) => self.say(format!("“{}”: {e}", r.title)),
                    }
                }
            }
        }
    }

    // ---- elements --------------------------------------------------------

    /// Laid out content for an element `w` cells wide, and the factor it has
    /// to be drawn with so that nothing sticks out at the side.
    fn lay(&mut self, d: &Doc, w: i32) -> (Laid, f32) {
        let ctx = self.ctx.clone();
        let l = Layouter { ctx: &ctx, m: &mut self.measure }.doc(d, content_w(w));
        let f = (content_w(w) / l.size.x).min(1.0);
        (l, f)
    }

    pub fn laid_for(&mut self, i: &Item) -> Option<(Arc<Laid>, f32)> {
        let Kind::Doc(d) = &i.kind else { return None };
        let key = Arc::as_ptr(d) as usize;
        if let Some((k, w, l)) = self.laid.get(&i.id) {
            if (*k, *w) == (key, i.r.w) {
                return Some((l.clone(), (content_w(i.r.w) / l.size.x).min(1.0)));
            }
        }
        let (l, f) = self.lay(d, i.r.w);
        let l = Arc::new(l);
        self.laid.insert(i.id, (key, i.r.w, l.clone()));
        Some((l, f))
    }

    /// Height of the visible part and of the whole content, in world units.
    pub fn reach(&mut self, i: &Item) -> (f32, f32) {
        let seen = i.r.h as f32 * CELL - 2.0 * GAP - STRIP_H - 2.0 * PAD;
        (seen, self.laid_for(i).map_or(0.0, |(l, f)| l.size.y * f))
    }

    pub fn scroll(&mut self, id: u64, by: f32) {
        let Some(i) = self.board().item(id).cloned() else { return };
        let (seen, all) = self.reach(&i);
        let to = (i.scroll + by).clamp(0.0, (all - seen).max(0.0));
        if to != i.scroll {
            if let Some(i) = self.board_mut().item_mut(id) {
                i.scroll = to;
            }
            self.touch();
            self.ctx.request_repaint();
        }
    }

    /// Default size of an element in cells: whole slots, except for texts of
    /// one's own, which are as large as what they say.
    fn size_for(&mut self, kind: &Kind, page: &str) -> (i32, i32) {
        if let Kind::Note(n) = kind {
            return self.note_size(n);
        }
        let (w, h) = self.slots(kind, page);
        (w * SLOT.0, h * SLOT.1)
    }

    /// Slots an element needs.
    fn slots(&mut self, kind: &Kind, page: &str) -> (i32, i32) {
        // Slots whose height comes closest to a picture `w` slots wide.
        let rows = |w: i32, aspect: f32| (image_rows(w * SLOT.0, aspect) as f32 / SLOT.1 as f32).round() as i32;
        match kind {
            Kind::Doc(d) => {
                let table = d.blocks.iter().any(|b| matches!(b, Block::Table { plain: false, .. }));
                let widest = if d.title == page { 1 } else if table { 4 } else { 3 };
                const MOST: i32 = 8;
                let mut best = (f32::INFINITY, (1, 1));
                for w in 1..=widest {
                    let (l, f) = self.lay(d, w * SLOT.0);
                    let need = l.size.y * f + STRIP_H + 2.0 * PAD + 2.0 * GAP;
                    let h = (need / (SLOT.1 as f32 * CELL)).ceil() as i32;
                    // The smallest one wins, but not at any price: tables stay
                    // readable, nothing becomes a tower, and lines of text do
                    // not become too long to follow.
                    let mut cost = (w * h) as f32 + 60.0 * (1.0 - f) + 0.5 * (h - 2 * w).max(0) as f32;
                    if !table && w > 2 {
                        cost += 2.0;
                    }
                    // Rather a little wider than having to scroll.
                    cost += 2.0 * (h - MOST).max(0) as f32;
                    if cost <= best.0 {
                        best = (cost, (w, h.clamp(1, MOST)));
                    }
                }
                best.1
            }
            Kind::Image { img, .. } => {
                let a = img.w / img.h.max(1.0);
                let w = if img.w >= 500.0 || a > 2.8 { 2 } else { 1 };
                (w, rows(w, a).clamp(1, 4))
            }
            Kind::Map(m) => {
                let a = m.img.as_ref().map_or(1.6, |i| i.w / i.h.max(1.0));
                if m.live.is_none() {
                    return (3, rows(3, a).clamp(2, 4));
                }
                // Room for the list beside the map.
                let w = if a < 0.9 { 3 } else { 4 };
                let map = (w * SLOT.0) as f32 * CELL - 2.0 * GAP - crate::live::PANEL_W;
                let h = (map / a + STRIP_H + 2.0 * GAP) / (SLOT.1 as f32 * CELL);
                (w, (h.round() as i32).clamp(3, 5))
            }
            Kind::Note(_) => (1, 1),
        }
    }

    fn note_size(&mut self, n: &Note) -> (i32, i32) {
        let ctx = self.ctx.clone();
        let w = n.text.split('\n').map(|l| self.measure.width(&ctx, Face::Head, n.size, l)).fold(0.0, f32::max);
        let lines = n.text.split('\n').count().max(1);
        let c = |v: f32| (v / CELL).ceil() as i32;
        (c(w + 2.0 * PAD + 2.0 * GAP + 4.0).clamp(2, 60), c(lines as f32 * n.size * 1.25 + 2.0 * GAP + 4.0).max(1))
    }

    fn rects_without(&self, ids: &[u64]) -> Vec<GRect> {
        self.board().items.iter().filter(|i| !ids.contains(&i.id)).map(|i| i.r).collect()
    }

    /// Adds the elements of a page that are not on the board yet.
    pub fn add_page(&mut self, p: wiki::Page, board: usize, near: [f64; 2]) {
        if board >= self.st.boards.len() {
            return;
        }
        let have: HashSet<String> = self.st.boards[board].items.iter().filter(|i| i.page == p.title).map(|i| i.key.clone()).collect();
        let new: Vec<wiki::Elem> = p.elems.into_iter().filter(|e| !have.contains(&e.key)).collect();
        let here = board == self.st.active;
        if new.is_empty() {
            if have.is_empty() {
                self.say(format!("“{}” has no content", p.title));
            } else if here {
                self.show_page(&p.title);
            }
            return;
        }
        let sizes: Vec<(i32, i32)> = new.iter().map(|e| self.slots(&e.kind, &p.title)).collect();
        let rects = block(&sizes);
        let all = rects.iter().copied().reduce(|a, b| a.union(&b)).unwrap_or(GRect::new(0, 0, 1, 1));
        // One free cell on every side keeps pages apart.
        let ring = GRect::new(-1, -1, all.w + 2, all.h + 2);
        let c = CELL as f64;
        let want = ((near[0] / c) as f32 - all.w as f32 * 0.5, (near[1] / c) as f32 - all.h as f32 * 0.5);
        let obstacles: Vec<GRect> = self.st.boards[board].items.iter().map(|i| i.r).collect();
        let (mut dx, mut dy) = place::nearest_free(&[ring], &obstacles, want);
        let far = |x: i32, y: i32| (x as f32 - want.0).hypot(y as f32 - want.1);
        if far(dx, dy) > 1.0 {
            // Moved aside: then flush with the upper or left edge of a page.
            let mut pages: HashMap<&str, GRect> = HashMap::new();
            for i in self.st.boards[board].items.iter().filter(|i| !i.page.is_empty()) {
                pages.entry(&i.page).and_modify(|r| *r = r.union(&i.r)).or_insert(i.r);
            }
            let beside = pages.values().flat_map(|b| [(b.x + b.w + 1, b.y), (b.x - all.w - 1, b.y), (b.x, b.y + b.h + 1), (b.x, b.y - all.h - 1)]);
            let free = beside.filter(|&(x, y)| obstacles.iter().all(|o| !ring.at(x, y).hits(o)));
            if let Some(p) = free.min_by(|a, b| far(a.0, a.1).total_cmp(&far(b.0, b.1)).then(a.cmp(b))) {
                if far(p.0, p.1) <= far(dx, dy) + 14.0 {
                    (dx, dy) = p;
                }
            }
        }
        if here {
            self.remember();
        }
        for (e, r) in new.into_iter().zip(rects) {
            let id = self.st.id();
            self.st.boards[board].items.push(Item { id, r: r.at(dx, dy), page: p.title.clone(), key: e.key, kind: e.kind, scroll: 0.0 });
        }
        self.touch();
        if here {
            let r = all.at(dx, dy);
            if !self.canvas.contains_rect(self.view().cells(&r)) {
                self.look_at(&r, false);
            }
            self.flash = Some((p.title, Instant::now()));
        }
    }

    /// Adds a single element at a cell, or in the middle of the view.
    pub fn add_item(&mut self, kind: Kind, at: Option<(i32, i32)>) -> u64 {
        self.remember();
        let (w, h) = self.size_for(&kind, "");
        let c = CELL as f64;
        let cam = self.board().cam;
        let want = at.map(|(x, y)| (x as f32, y as f32)).unwrap_or(((cam[0] / c) as f32 - w as f32 * 0.5, (cam[1] / c) as f32 - h as f32 * 0.5));
        let (x, y) = place::nearest_free(&[GRect::new(0, 0, w, h)], &self.rects_without(&[]), want);
        let id = self.st.id();
        self.board_mut().items.push(Item { id, r: GRect::new(x, y, w, h), page: String::new(), key: String::new(), kind, scroll: 0.0 });
        self.sel = HashSet::from([id]);
        id
    }

    pub fn remove(&mut self, ids: &HashSet<u64>) {
        if ids.is_empty() {
            return;
        }
        self.remember();
        self.board_mut().items.retain(|i| !ids.contains(&i.id));
        self.sel.retain(|i| !ids.contains(i));
        self.laid.retain(|i, _| !ids.contains(i));
        self.hover = Hit::Empty;
    }

    /// All elements that came from the same page as `id`.
    pub fn page_ids(&self, id: u64) -> HashSet<u64> {
        let b = self.board();
        match b.item(id) {
            Some(i) if !i.page.is_empty() => b.items.iter().filter(|o| o.page == i.page).map(|o| o.id).collect(),
            _ => HashSet::from([id]),
        }
    }

    /// Elements an action on `id` applies to: the selection, if it belongs to it.
    pub fn group(&self, id: u64) -> HashSet<u64> {
        if self.sel.contains(&id) {
            self.sel.clone()
        } else {
            HashSet::from([id])
        }
    }

    pub fn fit_size(&mut self, id: u64) {
        let Some(i) = self.board().item(id).cloned() else { return };
        let (w, h) = self.size_for(&i.kind, &i.page);
        self.remember();
        let (x, y) = place::nearest_free(&[GRect::new(0, 0, w, h)], &self.rects_without(&[id]), (i.r.x as f32, i.r.y as f32));
        if let Some(i) = self.board_mut().item_mut(id) {
            i.r = GRect::new(x, y, w, h);
            i.scroll = 0.0;
            if let Kind::Note(n) = &mut i.kind {
                n.auto = true;
            }
        }
    }

    /// Gives elements the uniform size and closes the gaps between them. Every
    /// page is one block, and what lies on a coloured area stays there: texts
    /// make room, and if that is not enough, the area grows.
    /// Several selected elements become one block of their own.
    pub fn tidy(&mut self, ids: Option<&HashSet<u64>>) {
        let mut b = self.board().clone();
        let places = |b: &Board| b.items.iter().map(|i| i.r).collect::<Vec<_>>();
        let old = places(&b);
        // Until nothing changes any more; then doing it again changes nothing.
        for _ in 0..8 {
            let before = places(&b);
            self.tidy_board(&mut b, ids);
            if places(&b) == before {
                break;
            }
        }
        if places(&b) == old {
            return;
        }
        self.remember();
        for (i, o) in b.items.iter_mut().zip(old).filter(|(i, o)| i.r != *o) {
            i.scroll = 0.0;
            let d = Vec2::new((o.x - i.r.x) as f32, (o.y - i.r.y) as f32) * CELL;
            self.slide.insert(i.id, (d, Instant::now()));
        }
        let to = self.board_mut();
        (to.items, to.cells) = (b.items, b.cells);
        self.ctx.request_repaint();
    }

    fn tidy_board(&mut self, b: &mut Board, ids: Option<&HashSet<u64>>) {
        struct Set {
            zone: Option<usize>,
            page: String,
            items: Vec<usize>,
            at: (i32, i32),
        }
        let mut zones: Vec<HashSet<(i32, i32)>> = vec![];
        let mut sets: Vec<Set> = vec![];
        let mut rest: Vec<GRect> = vec![];
        // Texts on coloured areas; they may be moved.
        let mut labels: Vec<(usize, usize)> = vec![];
        for (k, i) in b.items.iter().enumerate() {
            let note = matches!(i.kind, Kind::Note(_));
            let c = (i.r.x + i.r.w / 2, i.r.y + i.r.h / 2);
            if ids.is_some_and(|s| !s.contains(&i.id)) || (note && (ids.is_some() || !b.cells.contains_key(&c))) {
                rest.push(i.r);
                continue;
            }
            let zone = b.cells.contains_key(&c).then(|| {
                zones.iter().position(|z| z.contains(&c)).unwrap_or_else(|| {
                    zones.push(place::zone(&b.cells, c));
                    zones.len() - 1
                })
            });
            if let (true, Some(z)) = (note, zone) {
                labels.push((k, z));
                continue;
            }
            let known = sets.iter_mut().find(|s| ids.is_some() || (s.zone == zone && s.page == i.page && !i.page.is_empty()));
            match known {
                Some(s) => {
                    s.items.push(k);
                    s.at = (s.at.0.min(i.r.x), s.at.1.min(i.r.y));
                    if s.zone != zone {
                        s.zone = None;
                    }
                }
                None => sets.push(Set { zone, page: i.page.clone(), items: vec![k], at: (i.r.x, i.r.y) }),
            }
        }
        sets.sort_by_key(|s| (s.at.1, s.at.0));
        // The same with one free cell around blocks that are in place already.
        let mut apart = rest.clone();
        let mut grown: Vec<Vec<GRect>> = vec![vec![]; zones.len()];
        for Set { zone, items, at, .. } in sets {
            // Whole slots are kept: somebody may have wanted that size.
            let mut list: Vec<(usize, GRect)> = vec![];
            for k in items {
                let i = &b.items[k];
                let whole = i.r.w % SLOT.0 == 0 && i.r.h % SLOT.1 == 0;
                let (w, h) = if whole { (i.r.w / SLOT.0, i.r.h / SLOT.1) } else { self.slots(&i.kind, &i.page) };
                list.push((k, GRect::new((i.r.x - at.0) / SLOT.0, (i.r.y - at.1) / SLOT.1, w, h)));
            }
            let sort = |l: &mut Vec<(usize, GRect)>, b: &Board, first: bool| l.sort_by_key(|(k, r)| if first { (b.items[*k].r.y, b.items[*k].r.x) } else { (r.y, r.x) });
            sort(&mut list, b, true);
            let whole = |v: &[GRect]| slots_to_cells(&v.iter().copied().reduce(|a, b| a.union(&b)).unwrap_or(GRect::new(0, 0, 1, 1)));
            let texts: Vec<GRect> = labels.iter().map(|l| b.items[l.0].r).collect();
            let clear = |r: GRect| rest.iter().chain(&texts).all(|o| !r.hits(o));
            let around: Vec<GRect> = apart.iter().chain(&texts).copied().collect();
            // First without touching texts, then with those of this area
            // stepping aside, and at last without regard to the area.
            let mut rooms: Vec<Option<place::Room>> = vec![None];
            if let Some(z) = zone {
                let fixed: Vec<GRect> = apart.iter().copied().chain(labels.iter().filter(|l| l.1 != z).map(|l| b.items[l.0].r)).collect();
                rooms.extend([place::Room::new(&zones[z], &fixed), place::Room::new(&zones[z], &around)]);
                rooms.dedup_by_key(|r| r.is_none());
            }
            let mut room = rooms.pop().flatten();

            // What is in order already only gives way to something better.
            let now: Vec<GRect> = list.iter().map(|l| l.1).collect();
            let in_order = list.iter().all(|(k, r)| b.items[*k].r == slots_to_cells(r).at(at.0, at.1)) && list.iter().all(|(k, _)| clear(b.items[*k].r));
            let (mut good, mut to) = if in_order { (place::score(&now), at) } else { (f64::INFINITY, at) };
            loop {
                let mut best: Option<(f64, (i32, i32), Vec<GRect>)> = None;
                for (score, v) in place::packs(&list.iter().map(|l| (l.1.w, l.1.h)).collect::<Vec<_>>()) {
                    let all = whole(&v);
                    let to = match &room {
                        Some(room) => match room.nearest(all.w, all.h, at) {
                            Some(to) => to,
                            None => continue,
                        },
                        None if clear(all.at(at.0, at.1)) => at,
                        None => place::nearest_free(&[all], &around, (at.0 as f32, at.1 as f32)),
                    };
                    let way = ((to.0 - at.0) as f64).hypot((to.1 - at.1) as f64);
                    let cost = score + 0.15 * way;
                    if best.as_ref().is_none_or(|b| cost < b.0) {
                        best = Some((cost, to, v));
                    }
                }
                match best {
                    Some((cost, p, v)) if cost < good - 1e-6 => {
                        (good, to) = (cost, p);
                        list.iter_mut().zip(v).for_each(|(l, r)| l.1 = r);
                        sort(&mut list, b, false);
                    }
                    None if room.is_some() && good.is_infinite() => room = rooms.pop().flatten(),
                    _ => break,
                }
            }
            let mut all: Option<GRect> = None;
            for (k, r) in &list {
                let r = slots_to_cells(r).at(to.0, to.1);
                b.items[*k].r = r;
                rest.push(r);
                all = Some(all.map_or(r, |a| a.union(&r)));
                if let Some(z) = zone {
                    grown[z].push(r);
                }
            }
            for &(k, z) in &labels {
                let r = b.items[k].r;
                if rest.iter().any(|o| o.hits(&r)) {
                    let others: Vec<GRect> = rest.iter().copied().chain(labels.iter().filter(|l| l.0 != k).map(|l| b.items[l.0].r)).collect();
                    let to = place::Room::new(&zones[z], &others).and_then(|room| room.nearest(r.w, r.h, (r.x, r.y)));
                    let to = to.unwrap_or_else(|| place::nearest_free(&[GRect::new(0, 0, r.w, r.h)], &others, (r.x as f32, r.y as f32)));
                    b.items[k].r = GRect::new(to.0, to.1, r.w, r.h);
                    grown[z].push(b.items[k].r);
                }
            }
            if let Some(r) = all {
                let gap = (list.len() > 1) as i32;
                apart.push(GRect::new(r.x - gap, r.y - gap, r.w + 2 * gap, r.h + 2 * gap));
            }
        }
        for (z, on) in zones.iter().zip(grown) {
            let Some(c) = z.iter().next().and_then(|c| b.cells.get(c)).copied() else { continue };
            let out = |r: &GRect| (r.y..r.y + r.h).any(|y| (r.x..r.x + r.w).any(|x| !z.contains(&(x, y))));
            if !on.iter().any(out) {
                continue;
            }
            on.iter().for_each(|r| set_cells(b, r, c));
            // A rectangle stays a rectangle, as far as nothing else is there.
            let was = z.iter().map(|c| GRect::new(c.0, c.1, 1, 1)).reduce(|a, b| a.union(&b)).unwrap_or(on[0]);
            let new = on.iter().fold(was, |a, r| a.union(r));
            if z.len() as i64 != was.w as i64 * was.h as i64 || new.w as i64 * new.h as i64 > 100_000 {
                continue;
            }
            let foreign: Vec<GRect> = b.items.iter().map(|i| i.r).filter(|r| r.hits(&new) && !on.contains(r) && !r.hits(&was)).collect();
            for y in new.y..new.y + new.h {
                for x in new.x..new.x + new.w {
                    if foreign.iter().all(|f| !f.hits(&GRect::new(x, y, 1, 1))) {
                        b.cells.entry((x, y)).or_insert(c);
                    }
                }
            }
        }
    }

    /// Changes the size; a neighbour stops the growth only in its direction.
    /// With `slots` the result is always a whole number of slots.
    pub fn resize(&mut self, id: u64, w: i32, h: i32, slots: bool) {
        let Some(r) = self.board().item(id).map(|i| i.r) else { return };
        let others = self.rects_without(&[id]);
        let ok = |w: i32, h: i32| others.iter().all(|o| !GRect::new(r.x, r.y, w, h).hits(o));
        let mut n = (r.w, r.h);
        while n.0 != w && ok(n.0 + (w - n.0).signum(), n.1.min(h)) {
            n.0 += (w - n.0).signum();
        }
        while n.1 != h && ok(n.0, n.1 + (h - n.1).signum()) {
            n.1 += (h - n.1).signum();
        }
        if slots {
            // Stopped halfway by a neighbour: back to the last whole slot.
            let whole = |n: i32, want: i32, old: i32, s: i32| if n < want { (n / s * s).max(n.min(old)) } else { n };
            n = (whole(n.0, w, r.w, SLOT.0), whole(n.1, h, r.h, SLOT.1));
        }
        if n == (r.w, r.h) || !ok(n.0, n.1) {
            return;
        }
        if let Some(i) = self.board_mut().item_mut(id) {
            (i.r.w, i.r.h) = n;
            if let Kind::Note(n) = &mut i.kind {
                n.auto = false;
            }
        }
        self.scroll(id, 0.0);
        self.touch();
    }

    /// Where dragged elements would come to rest: exactly there if it is free,
    /// else the nearest free place, preferably within the same coloured area.
    pub fn landing(&self, ids: &[u64], off: (f32, f32), under: (i32, i32)) -> (i32, i32) {
        let b = self.board();
        let group: Vec<GRect> = b.items.iter().filter(|i| ids.contains(&i.id)).map(|i| i.r).collect();
        let rest = self.rects_without(ids);
        let at = (off.0.round() as i32, off.1.round() as i32);
        let blocked = group.iter().any(|g| rest.iter().any(|o| g.at(at.0, at.1).hits(o)));
        let free = |x: i32, y: i32| group.iter().all(|g| rest.iter().all(|o| !g.at(x, y).hits(o)));
        if blocked && b.cells.contains_key(&under) {
            let zone = place::zone(&b.cells, under);
            if let Some(p) = place::nearest_in_zone(&group, &rest, &zone, off) {
                let inside = |x: i32, y: i32| {
                    group.iter().all(|g| {
                        let g = g.at(x, y);
                        (g.y..g.y + g.h).all(|b| (g.x..g.x + g.w).all(|a| zone.contains(&(a, b))))
                    })
                };
                return place::line_up(&group, &rest, p, |x, y| free(x, y) && inside(x, y));
            }
        }
        place::line_up(&group, &rest, place::nearest_free(&group, &rest, off), free)
    }

    // ---- colours ---------------------------------------------------------

    /// Colours a rectangle of cells with the current colour, or clears it.
    pub fn paint(&mut self, a: (i32, i32), b: (i32, i32), erase: bool) {
        self.remember();
        let c = if erase { 0 } else { self.st.brush };
        let r = GRect::new(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs() + 1, (a.1 - b.1).abs() + 1);
        set_cells(self.board_mut(), &r, c);
    }

    /// Colours the cells under elements, including the gaps between them.
    pub fn color_under(&mut self, ids: &HashSet<u64>, c: u8) {
        self.remember();
        let b = self.board_mut();
        let rects: Vec<GRect> = b.items.iter().filter(|i| ids.contains(&i.id)).map(|i| i.r).collect();
        rects.iter().for_each(|r| set_cells(b, r, c));
    }

    // ---- maps ------------------------------------------------------------

    fn map_sel(&self, pop: &Pop) -> MapSel {
        let sel = match pop {
            Pop::TileMap(id) | Pop::TileVer(id) => self.board().item(*id).and_then(|i| match &i.kind {
                Kind::Map(m) => Some(m.clone()),
                _ => None,
            }),
            Pop::WinMap(id) | Pop::WinVer(id) => self.st.map_wins.iter().find(|w| w.id == *id).map(|w| w.sel.clone()),
            _ => None,
        };
        sel.unwrap_or_default()
    }

    /// Map that the version list of a popup belongs to.
    pub fn map_of(&self, pop: &Pop) -> String {
        self.map_sel(pop).map
    }

    /// A map or a version of it was picked in one of the lists.
    pub fn choose_map(&mut self, pop: &Pop, map: Option<String>, ver: Option<MapVer>) {
        let mut sel = self.map_sel(pop);
        if let Some(map) = map.filter(|m| *m != sel.map) {
            // New maps are interactive, later the kind stays as it was chosen.
            let live = (sel.map.is_empty() || sel.live.is_some()).then(Default::default);
            sel = MapSel { map, ver: if live.is_some() { LIVE.into() } else { String::new() }, img: None, live };
        }
        self.need_vers(&sel.map);
        match ver {
            Some(v) if v.label == LIVE => {
                (sel.ver, sel.img) = (v.label, None);
                sel.live.get_or_insert_with(Default::default);
            }
            Some(v) => (sel.ver, sel.img, sel.live) = (v.label, Some(v.img), None),
            None => {}
        }
        // What is known already gives a new element the right shape at once.
        if sel.live.is_some() {
            self.need_live(&sel.map);
            sel.img = self.live_map(&sel).map(|m| m.base.clone());
        } else if let Some(v) = sel.img.is_none().then(|| first_ver(&self.vers, &sel.map)).flatten() {
            (sel.ver, sel.img) = (v.label, Some(v.img));
        }
        match pop {
            Pop::TileMap(id) | Pop::TileVer(id) => {
                self.remember();
                if let Some(i) = self.board_mut().item_mut(*id) {
                    i.kind = Kind::Map(sel);
                }
            }
            Pop::WinMap(id) | Pop::WinVer(id) => {
                if let Some(w) = self.st.map_wins.iter_mut().find(|w| w.id == *id) {
                    (w.sel, w.cam, w.zoom) = (sel, [0.5, 0.5], 1.0);
                }
            }
            Pop::MapPick { own: true } => self.map_window(sel),
            Pop::MapPick { own: false } => {
                let known = sel.img.is_some();
                let id = self.add_item(Kind::Map(sel), None);
                if !known {
                    self.shapeless.insert(id);
                }
                if let Some(r) = self.board().item(id).map(|i| i.r) {
                    if !self.canvas.contains_rect(self.view().cells(&r)) {
                        self.look_at(&r, false);
                    }
                }
            }
            _ => {}
        }
        self.touch();
    }

    pub fn map_window(&mut self, sel: MapSel) {
        let id = self.st.id();
        self.st.map_wins.push(MapWin { id, sel, cam: [0.5, 0.5], zoom: 1.0, win: None, on_top: false });
        self.settle.insert(id, 0);
        self.touch();
    }

    // ---- notes -----------------------------------------------------------

    pub fn new_note(&mut self, at: (i32, i32)) {
        let n = Note { text: String::new(), size: self.st.note_size, color: self.st.note_color, frame: self.st.note_frame, auto: true };
        let id = self.add_item(Kind::Note(n), Some(at));
        self.edit = Some(Edit { id, text: String::new(), focus: true, new: true });
    }

    pub fn finish_edit(&mut self) {
        let Some(e) = self.edit.take() else { return };
        let Some(Kind::Note(old)) = self.board().item(e.id).map(|i| i.kind.clone()) else { return };
        self.touch();
        if e.text.trim().is_empty() {
            if e.new {
                // Nothing was written: as if it had never been there.
                self.board_mut().items.retain(|i| i.id != e.id);
                self.sel.remove(&e.id);
                self.undo.pop();
            } else {
                self.remove(&HashSet::from([e.id]));
            }
            return;
        }
        if old.text != e.text {
            if !e.new {
                self.remember();
            }
            if let Some(Item { kind: Kind::Note(n), .. }) = self.board_mut().item_mut(e.id) {
                n.text = e.text;
            }
        }
        self.fit_note(e.id);
    }

    /// Adjusts a note to its text, moving it only if there is no room.
    pub fn fit_note(&mut self, id: u64) {
        let Some(Item { kind: Kind::Note(n), r, .. }) = self.board().item(id).cloned() else { return };
        if !n.auto {
            return;
        }
        let (w, h) = self.note_size(&n);
        let (x, y) = place::nearest_free(&[GRect::new(0, 0, w, h)], &self.rects_without(&[id]), (r.x as f32, r.y as f32));
        if let Some(i) = self.board_mut().item_mut(id) {
            i.r = GRect::new(x, y, w, h);
        }
    }
}

/// Arranges elements of the given sizes in slots; the result is in cells.
fn block(sizes: &[(i32, i32)]) -> Vec<GRect> {
    place::pack(sizes).iter().map(slots_to_cells).collect()
}

fn slots_to_cells(r: &GRect) -> GRect {
    GRect::new(r.x * SLOT.0, r.y * SLOT.1, r.w * SLOT.0, r.h * SLOT.1)
}

fn set_cells(b: &mut Board, r: &GRect, c: u8) {
    for y in r.y..r.y + r.h {
        for x in r.x..r.x + r.w {
            if c == 0 {
                b.cells.remove(&(x, y));
            } else {
                b.cells.insert((x, y), c);
            }
        }
    }
}

fn first_ver(vers: &HashMap<String, Vers>, map: &str) -> Option<MapVer> {
    match vers.get(map) {
        Some(Vers::Ready(v)) => v.first().cloned(),
        _ => None,
    }
}

/// Room for text in an element `w` cells wide.
pub fn content_w(w: i32) -> f32 {
    w as f32 * CELL - 2.0 * GAP - 2.0 * PAD
}

fn image_rows(w: i32, aspect: f32) -> i32 {
    let iw = w as f32 * CELL - 2.0 * GAP;
    (((iw / aspect.max(0.05)) + STRIP_H + 2.0 * GAP) / CELL).round().clamp(2.0, 80.0) as i32
}

/// Middle of a cell rectangle in world units.
pub fn mid(r: &GRect) -> [f64; 2] {
    let c = CELL as f64;
    [(r.x as f64 + r.w as f64 * 0.5) * c, (r.y as f64 + r.h as f64 * 0.5) * c]
}
