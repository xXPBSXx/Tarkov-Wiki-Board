//! Operates the board like a person would: with mouse and keyboard events.

use egui::{pos2, vec2, Event, Key, Modifiers, PointerButton, Pos2, Vec2};
use egui_kittest::Harness;
use std::collections::HashSet;
use std::path::PathBuf;
use twb::app::App;
use twb::input::Mode;
use twb::model::*;
use twb::net::Net;
use twb::wiki;

const SIZE: Vec2 = vec2(1400.0, 900.0);

fn data(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("twb-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let net = Net::new(&d, true);
    for (file, title) in [
        ("Passion_for_Ergonomics", "Passion for Ergonomics"),
        ("Gunsmith_-_M4A1", "Gunsmith - M4A1"),
        ("Mechanic", "Mechanic"),
        ("Customs", "Customs"),
        ("Streets_of_Tarkov", "Streets of Tarkov"),
        ("Terminal", "Terminal"),
        ("Quests", "Quests"),
        ("Ballistics", "Ballistics"),
        ("Map_of_Tarkov", "Map of Tarkov"),
    ] {
        net.store_page(title, &std::fs::read(format!("{}/tests/pages/{file}.json", env!("CARGO_MANIFEST_DIR"))).unwrap());
    }
    // The interactive map of Customs with its icons and some pictures.
    let file = |n: &str| std::fs::read(format!("{}/tests/pages/{n}.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
    net.store_page("Map:Customs", &file("Map_Customs"));
    net.store_page("Map files:Customs 0", &file("Map_Customs.files"));
    net.store_page("Map pictures:Customs 0", &file("Map_Customs.pictures"));
    // Pictures: coloured test cards in the place of the real ones.
    let img = image::RgbaImage::from_fn(300, 169, |x, y| image::Rgba([40 + (x / 3) as u8, 60 + (y / 2) as u8, 90, 255]));
    let mut png = std::io::Cursor::new(vec![]);
    img.write_to(&mut png, image::ImageFormat::Png).unwrap();
    for i in ["files", "pictures"].iter().flat_map(|n| twb::imap::parse_files(&file(&format!("Map_Customs.{n}"))).into_values()) {
        for l in [360, 1000, 2400, 0] {
            std::fs::write(net.image_file(&wiki::scaled(&i.url, l)), png.get_ref()).unwrap();
        }
    }
    for title in ["Passion for Ergonomics", "Customs", "Streets of Tarkov", "Gunsmith - M4A1"] {
        let p = wiki::parse_page(&net.cached_page(title).unwrap()).unwrap();
        for e in &p.elems {
            let mut urls = vec![];
            collect(&e.kind, &mut urls);
            for u in urls {
                for l in [360, 1000, 2400, 0] {
                    std::fs::write(net.image_file(&wiki::scaled(&u, l)), png.get_ref()).unwrap();
                }
            }
        }
    }
    d
}

fn collect(k: &Kind, out: &mut Vec<String>) {
    fn blocks(b: &[Block], out: &mut Vec<String>) {
        for b in b {
            match b {
                Block::Para(p) => p.spans.iter().for_each(|s| {
                    if let Span::Img { img, .. } = s {
                        out.push(img.url.clone())
                    }
                }),
                Block::Table { rows, .. } => rows.iter().flatten().for_each(|c| blocks(&c.blocks, out)),
            }
        }
    }
    match k {
        Kind::Image { img, .. } => out.push(img.url.clone()),
        Kind::Doc(d) => blocks(&d.blocks, out),
        _ => {}
    }
}

type H = Harness<'static, App>;

fn start(dir: &PathBuf) -> H {
    start_with(dir, true)
}

fn start_with(dir: &PathBuf, offline: bool) -> H {
    let app = App::new(&egui::Context::default(), dir.clone(), offline, false);
    // The program was created before the test window: connect the two first.
    let mut linked = false;
    let frame = move |ui: &mut egui::Ui, app: &mut App| {
        if std::mem::replace(&mut linked, true) {
            app.frame(ui);
        } else {
            twb::look::setup(ui.ctx());
            app.ctx = ui.ctx().clone();
        }
    };
    let mut h = Harness::builder().with_size(SIZE).build_ui_state(frame, app);
    h.run_steps(3);
    h
}

fn wait(h: &mut H, what: &str, ok: impl Fn(&App) -> bool) {
    for _ in 0..400 {
        h.run_steps(1);
        if ok(h.state()) {
            h.run_steps(30);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("timed out: {what}");
}

fn open(h: &mut H, title: &str) {
    h.state_mut().open_page(title, None);
    let t = title.to_owned();
    wait(h, title, move |a| a.board().items.iter().any(|i| i.page == t));
}

fn ev(h: &mut H, e: Event) {
    h.input_mut().events.push(e);
    h.run_steps(1);
}
fn go(h: &mut H, p: Pos2) {
    ev(h, Event::PointerMoved(p));
}
fn button(h: &mut H, p: Pos2, b: PointerButton, down: bool, m: Modifiers) {
    ev(h, Event::PointerButton { pos: p, button: b, pressed: down, modifiers: m });
}
fn click(h: &mut H, p: Pos2) {
    go(h, p);
    button(h, p, PointerButton::Primary, true, Modifiers::NONE);
    button(h, p, PointerButton::Primary, false, Modifiers::NONE);
    h.run_steps(2);
}
fn drag(h: &mut H, a: Pos2, b: Pos2) {
    go(h, a);
    button(h, a, PointerButton::Primary, true, Modifiers::NONE);
    for i in 1..=6 {
        go(h, a + (b - a) * i as f32 / 6.0);
    }
    button(h, b, PointerButton::Primary, false, Modifiers::NONE);
    h.run_steps(20);
}
fn key(h: &mut H, k: Key, m: Modifiers) {
    ev(h, Event::ModifiersChanged(m));
    ev(h, Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: m });
    ev(h, Event::Key { key: k, physical_key: None, pressed: false, repeat: false, modifiers: m });
    ev(h, Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(1);
}
fn wheel(h: &mut H, n: f32) {
    ev(h, Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, n), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE });
    h.run_steps(60);
}

fn no_overlap(a: &App) {
    for b in &a.st.boards {
        for (i, x) in b.items.iter().enumerate() {
            for y in &b.items[..i] {
                assert!(!x.r.hits(&y.r), "{} and {} overlap", x.key, y.key);
            }
        }
    }
}
/// Every element but texts of one's own has the uniform size.
fn whole_slots(a: &App) {
    for i in a.board().items.iter().filter(|i| !matches!(i.kind, Kind::Note(_))) {
        assert_eq!((i.r.w % SLOT.0, i.r.h % SLOT.1), (0, 0), "{} {:?}", i.key, i.r);
    }
}
fn rects(a: &App) -> Vec<GRect> {
    a.board().items.iter().map(|i| i.r).collect()
}
fn find(h: &H, key: &str) -> Item {
    h.state().board().items.iter().find(|i| i.key == key).unwrap_or_else(|| panic!("no {key}")).clone()
}
/// A point on the title strip of an element.
fn grip(h: &H, i: &Item) -> Pos2 {
    let v = h.state().view();
    v.cells(&i.r).min + vec2(20.0, 12.0) * v.z as f32
}
/// Pictures of the board, if `TWB_SHOTS` names a folder. Needs
/// `--test-threads 1`: several graphics devices at once in one process crash.
fn shot(h: &mut H, name: &str) {
    let Some(dir) = std::env::var_os("TWB_SHOTS") else { return };
    h.run_steps(6);
    h.render().unwrap().save(PathBuf::from(dir).join(format!("{name}.png"))).unwrap();
}
fn bye(h: H, d: &PathBuf) {
    drop(h);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn pages_and_dragging() {
    let d = data("drag");
    let mut h = start(&d);
    shot(&mut h, "01-empty");
    open(&mut h, "Passion for Ergonomics");
    no_overlap(h.state());
    assert_eq!(h.state().board().items.len(), 12);
    std::thread::sleep(std::time::Duration::from_millis(400));
    shot(&mut h, "02-page");
    whole_slots(h.state());

    // Dropped on another element: ends next to it, never on top.
    let (a, b) = (find(&h, "text:Objectives"), find(&h, "table:Guide"));
    let from = grip(&h, &a);
    let to = h.state().view().cells(&b.r).center();
    go(&mut h, from);
    button(&mut h, from, PointerButton::Primary, true, Modifiers::NONE);
    for i in 1..=6 {
        go(&mut h, from + (to - from) * i as f32 / 6.0);
    }
    shot(&mut h, "03-dragging");
    button(&mut h, to, PointerButton::Primary, false, Modifiers::NONE);
    h.run_steps(20);
    let a2 = find(&h, "text:Objectives");
    assert_ne!(a.r, a2.r);
    assert_eq!((a.r.w, a.r.h), (a2.r.w, a2.r.h));
    no_overlap(h.state());

    // Dropped on free ground: stays exactly there.
    let v = h.state().view();
    let low = h.state().board().items.iter().filter(|i| i.key != a.key).map(|i| i.r.y + i.r.h).max().unwrap();
    let want = GRect { x: a2.r.x, y: low, ..a2.r };
    let from = grip(&h, &a2);
    let to = from + vec2(0.0, (want.y - a2.r.y) as f32 * CELL * v.z as f32);
    assert!(h.state().canvas.shrink(50.0).contains(to), "{to:?}");
    drag(&mut h, from, to);
    assert_eq!(find(&h, "text:Objectives").r, want);
    key(&mut h, Key::Z, Modifiers::COMMAND);
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_eq!(find(&h, "text:Objectives").r, a.r, "undo");

    // A second page never lands on the first one; opening again adds nothing.
    open(&mut h, "Gunsmith - M4A1");
    no_overlap(h.state());
    shot(&mut h, "04-two-pages");
    let n = h.state().board().items.len();
    h.state_mut().open_page("Gunsmith - M4A1", None);
    wait(&mut h, "again", |a| a.reqs.is_empty());
    assert_eq!(h.state().board().items.len(), n);

    // Remove one element with its cross, then bring it back.
    let i = h.state().board().items.iter().find(|i| i.key == "text:Dialogue" && i.page == "Gunsmith - M4A1").unwrap().clone();
    let v = h.state().view();
    let r = v.cells(&i.r);
    click(&mut h, pos2(r.max.x - 10.0 * v.z as f32, r.min.y + 10.0 * v.z as f32));
    assert_eq!(h.state().board().items.len(), n - 1);
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_eq!(h.state().board().items.len(), n);
    bye(h, &d);
}

#[test]
fn camera() {
    let d = data("camera");
    let mut h = start(&d);
    open(&mut h, "Passion for Ergonomics");
    // Zoom keeps the point under the mouse.
    let p = pos2(500.0, 300.0);
    go(&mut h, p);
    let (w, z) = (h.state().view().world(p), h.state().board().zoom);
    wheel(&mut h, 4.0);
    let v = h.state().view();
    assert!((v.z / z - 2.0).abs() < 0.01, "{} {}", v.z, z);
    let w2 = v.world(p);
    assert!((w[0] - w2[0]).abs() < 0.5 && (w[1] - w2[1]).abs() < 0.5, "{w:?} {w2:?}");
    wheel(&mut h, -8.0);
    assert!((h.state().board().zoom / z - 0.5).abs() < 0.01);

    // WASD.
    for (k, dir) in [(Key::W, [0.0, -1.0]), (Key::A, [-1.0, 0.0]), (Key::S, [0.0, 1.0]), (Key::D, [1.0, 0.0])] {
        let c = h.state().board().cam;
        ev(&mut h, Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
        h.run_steps(15);
        ev(&mut h, Event::Key { key: k, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
        h.run_steps(30);
        let c2 = h.state().board().cam;
        let m = [c2[0] - c[0], c2[1] - c[1]];
        assert!(m[0] * dir[0] + m[1] * dir[1] > 50.0, "{k:?}: {m:?}");
        assert!((m[0] * dir[1]).abs() + (m[1] * dir[0]).abs() < 1.0);
    }

    // While an element is held in the outer 5 %, the camera follows; in the
    // middle it does not.
    h.state_mut().look_at_all();
    h.run_steps(40);
    let i = find(&h, "text:Objectives");
    let g = grip(&h, &i);
    go(&mut h, g);
    button(&mut h, g, PointerButton::Primary, true, Modifiers::NONE);
    go(&mut h, pos2(700.0, 450.0));
    h.run_steps(10);
    let c = h.state().board().cam;
    h.run_steps(20);
    assert_eq!(c, h.state().board().cam);
    let edge = pos2(SIZE.x * 0.98, 450.0);
    go(&mut h, edge);
    h.run_steps(30);
    let c2 = h.state().board().cam;
    assert!(c2[0] > c[0] + 100.0 && (c2[1] - c[1]).abs() < 1.0, "{c:?} {c2:?}");
    button(&mut h, edge, PointerButton::Primary, false, Modifiers::NONE);
    h.run_steps(30);
    // The element came along and lies under the pointer.
    let r = h.state().view().cells(&find(&h, "text:Objectives").r);
    assert!(r.expand(60.0).contains(edge), "{r:?}");
    let c3 = h.state().board().cam;
    h.run_steps(20);
    assert_eq!(c3, h.state().board().cam, "stands still after letting go");
    no_overlap(h.state());
    bye(h, &d);
}

#[test]
fn colours_and_text() {
    let d = data("colour");
    let mut h = start(&d);
    open(&mut h, "Passion for Ergonomics");
    // Colour an area through the button and by dragging.
    h.state_mut().mode = Mode::Paint;
    h.state_mut().st.brush = 6;
    let r = h.state().board().items.iter().map(|i| i.r).reduce(|a, b| a.union(&b)).unwrap();
    let v = h.state().view();
    let a = v.cells(&GRect::new(r.x - 1, r.y - 1, 1, 1)).center();
    let b = v.cells(&GRect::new(r.x + r.w, r.y + r.h, 1, 1)).center();
    if h.state().canvas.contains(a) && h.state().canvas.contains(b) {
        drag(&mut h, a, b);
        assert_eq!(h.state().board().cells.len() as i32, (r.w + 2) * (r.h + 2));
    } else {
        h.state_mut().paint((r.x - 1, r.y - 1), (r.x + r.w, r.y + r.h), false);
    }
    h.state_mut().mode = Mode::Move;

    // Text: click, type, finish.
    h.state_mut().mode = Mode::Text;
    let at = h.state().view().cells(&GRect::new(r.x + 1, r.y - 2, 1, 1)).center();
    click(&mut h, at);
    h.run_steps(3);
    assert!(h.state().edit.is_some());
    ev(&mut h, Event::Text("Run 1 – wasd here".into()));
    h.run_steps(3);
    shot(&mut h, "05-colour-and-typing");
    let c = h.state().board().cam;
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(c, h.state().board().cam, "typing must not move the camera");
    let n = h.state().board().items.iter().find_map(|i| if let Kind::Note(n) = &i.kind { Some((n.clone(), i.r)) } else { None }).unwrap();
    assert_eq!(n.0.text, "Run 1 – wasd here");
    assert!(n.1.w > 3);
    no_overlap(h.state());

    // A text left empty disappears again.
    let count = h.state().board().items.len();
    h.state_mut().mode = Mode::Text;
    click(&mut h, pos2(60.0, 850.0));
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(h.state().board().items.len(), count);

    // Menu of an element: colour below it, remove the whole page.
    let i = find(&h, "text:Rewards");
    let p = grip(&h, &i);
    go(&mut h, p);
    button(&mut h, p, PointerButton::Secondary, true, Modifiers::NONE);
    button(&mut h, p, PointerButton::Secondary, false, Modifiers::NONE);
    h.run_steps(3);
    assert!(h.state().pop.is_some());
    shot(&mut h, "06-menu");
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert!(h.state().pop.is_none());
    let ids = h.state().page_ids(i.id);
    assert_eq!(ids.len(), 12);
    h.state_mut().remove(&ids);
    h.run_steps(2);
    assert_eq!(h.state().board().items.len(), 1);
    bye(h, &d);
}

#[test]
fn colour_zone_is_preferred() {
    let d = data("zone");
    let mut h = start(&d);
    let s = h.state_mut();
    let note = |t: &str| Kind::Note(Note { text: t.into(), size: 14.0, color: [200; 3], frame: true, auto: false });
    let a = s.add_item(note("a"), Some((0, 0)));
    let b = s.add_item(note("b"), Some((20, 0)));
    s.board_mut().item_mut(a).unwrap().r = GRect::new(0, 0, 4, 2);
    s.board_mut().item_mut(b).unwrap().r = GRect::new(20, 0, 2, 2);
    s.paint((0, 0), (7, 1), false);
    // Dropped on "a": outside, above it, would be nearer than the free spot in
    // the coloured area.
    let to = s.landing(&[b], (-20.0, 0.2), (0, 0));
    let r = GRect::new(20, 0, 2, 2).at(to.0, to.1);
    assert_eq!(r, GRect::new(4, 0, 2, 2));
    bye(h, &d);
}

#[test]
fn uniform_sizes_and_tidying() {
    let d = data("tidy");
    let mut h = start(&d);
    for p in ["Passion for Ergonomics", "Gunsmith - M4A1", "Customs"] {
        open(&mut h, p);
        // Elements of a page lie on common lines.
        let r: Vec<GRect> = h.state().board().items.iter().filter(|i| i.page == p).map(|i| i.r).collect();
        assert!(r.iter().all(|q| (q.x - r[0].x) % SLOT.0 == 0 && (q.y - r[0].y) % SLOT.1 == 0));
        let all = r.iter().copied().reduce(|a, b| a.union(&b)).unwrap();
        let used: i32 = r.iter().map(|q| q.w * q.h).sum();
        println!("{p}: {} x {} cells, {} % used", all.w, all.h, used * 100 / (all.w * all.h));
        assert!(used * 100 / (all.w * all.h) > 60);
    }
    whole_slots(h.state());
    no_overlap(h.state());
    for i in h.state().board().items.clone() {
        let (seen, all) = h.state_mut().reach(&i);
        if all > 0.0 {
            println!("{:>2} x {:<2} {:>5.0} of {seen:<5.0} {} / {}{}", i.r.w / SLOT.0, i.r.h / SLOT.1, all, i.page, i.key, if all > seen + 1.0 { "   SCROLLS" } else { "" });
        }
    }
    h.state_mut().look_at_all();
    h.run_steps(60);
    std::thread::sleep(std::time::Duration::from_millis(400));
    shot(&mut h, "17-three-pages");

    // Sizes as they were before, with gaps in between.
    let n = h.state().board().items.len() as i32;
    for (k, i) in h.state_mut().board_mut().items.iter_mut().enumerate() {
        let k = k as i32;
        i.r = GRect::new(k % 6 * 30, k / 6 * 30, 5 + k * 7 % 20, 2 + k * 5 % 17);
    }
    assert!(n > 20);
    let messy = rects(h.state());
    let p = control(&h, "Tidy up: same sizes, no gaps");
    click(&mut h, p);
    h.run_steps(30);
    whole_slots(h.state());
    no_overlap(h.state());
    let tidy = rects(h.state());
    assert_ne!(messy, tidy);
    h.state_mut().tidy(None);
    assert_eq!(rects(h.state()), tidy, "once more changes nothing");
    h.state_mut().look_at_all();
    h.run_steps(60);
    shot(&mut h, "18-tidied");
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_eq!(rects(h.state()), messy, "undo");

    // What lies on one colour stays together and keeps its colour, and a text
    // of one's own stays where it is.
    let a = find(&h, "text:Objectives").id;
    let b = h.state().board().items.iter().find(|i| i.page == "Customs").unwrap().id;
    let s = h.state_mut();
    s.board_mut().item_mut(a).unwrap().r = GRect::new(300, 300, 12, 3);
    s.board_mut().item_mut(b).unwrap().r = GRect::new(300, 304, 9, 11);
    s.paint((299, 299), (313, 316), false);
    let note = s.add_item(Kind::Note(Note { text: "Run".into(), size: 22.0, color: [200; 3], frame: false, auto: true }), Some((300, 297)));
    let nr = s.board().item(note).unwrap().r;
    s.sel.clear();
    s.tidy(None);
    let (ra, rb) = (s.board().item(a).unwrap().r, s.board().item(b).unwrap().r);
    assert_eq!((ra.x, ra.y), (300, 300));
    for r in [ra, rb] {
        assert!((r.y..r.y + r.h).all(|y| (r.x..r.x + r.w).all(|x| s.board().cells.contains_key(&(x, y)))));
    }
    assert_eq!(s.board().item(note).unwrap().r, nr);
    no_overlap(s);

    // A text on the coloured area steps aside, but stays on it.
    let label = s.add_item(Kind::Note(Note { text: "Tool set".into(), size: 14.0, color: [200; 3], frame: false, auto: false }), Some((330, 300)));
    s.board_mut().item_mut(a).unwrap().r = GRect::new(330, 300, 9, 3);
    s.board_mut().item_mut(label).unwrap().r = GRect::new(330, 303, 4, 1);
    s.paint((330, 300), (339, 305), false);
    s.sel.clear();
    s.tidy(None);
    let (ra, rl) = (s.board().item(a).unwrap().r, s.board().item(label).unwrap().r);
    assert_eq!((ra, rl.w, rl.h), (GRect::new(330, 300, 8, 5), 4, 1));
    assert_eq!(rl.y, 305);
    assert_eq!(s.board().cells.keys().filter(|c| c.0 >= 330).count(), 60);
    // Too little room: the area grows and stays a rectangle.
    s.paint((330, 300), (339, 305), true);
    s.board_mut().item_mut(a).unwrap().r = GRect::new(330, 300, 5, 3);
    s.board_mut().item_mut(label).unwrap().r = GRect::new(330, 303, 4, 1);
    s.paint((330, 300), (335, 303), false);
    s.tidy(None);
    no_overlap(s);
    let on: Vec<(i32, i32)> = s.board().cells.keys().copied().filter(|c| c.0 >= 320).collect();
    let all = on.iter().map(|c| GRect::new(c.0, c.1, 1, 1)).reduce(|a, b| a.union(&b)).unwrap();
    assert_eq!(on.len() as i32, all.w * all.h);
    for id in [a, label] {
        assert_eq!(s.board().item(id).unwrap().r.union(&all), all);
    }

    // Only the selection.
    let before = rects(s);
    let ids = HashSet::from([a, note, s.board().items[5].id]);
    s.tidy(Some(&ids));
    let after = rects(s);
    let same = before.iter().zip(&after).filter(|(x, y)| x == y).count();
    assert!(same >= after.len() - 2 && same < after.len());
    no_overlap(s);
    bye(h, &d);
}

#[test]
fn maps() {
    let d = data("maps");
    let mut h = start(&d);
    use twb::app::Pop;
    h.get_by_label_text("Open a map");
    h.state_mut().choose_map(&Pop::MapPick { own: false }, Some("Customs".into()), None);
    wait(&mut h, "map", |a| a.board().items.iter().any(|i| matches!(&i.kind, Kind::Map(m) if m.img.is_some())));
    let id = h.state().board().items[0].id;
    let sel = |h: &H| match &h.state().board().items[0].kind {
        Kind::Map(m) => m.clone(),
        _ => panic!(),
    };
    assert_eq!((sel(&h).map.as_str(), sel(&h).ver.as_str()), ("Customs", "Interactive"));
    whole_slots(h.state());
    assert_eq!(h.state().board().items[0].r.w, 4 * SLOT.0);
    // The list of versions changes it to a plain picture and back.
    let v = h.state().view();
    let r = v.cells(&h.state().board().items[0].r);
    click(&mut h, r.min + vec2(220.0, 14.0) * v.z as f32);
    let p = control(&h, "3D Map");
    click(&mut h, p);
    assert!(sel(&h).ver == "3D Map" && sel(&h).live.is_none() && sel(&h).img.is_some());
    shot(&mut h, "07-map");
    // The list in the title strip changes the map.
    let v = h.state().view();
    let r = v.cells(&h.state().board().items[0].r);
    click(&mut h, r.min + vec2(40.0, 14.0) * v.z as f32);
    assert!(matches!(h.state().pop.as_ref().map(|p| p.what.clone()), Some(Pop::TileMap(i)) if i == id));
    shot(&mut h, "08-map-list");
    h.state_mut().pop = None;
    h.state_mut().choose_map(&Pop::TileMap(id), Some("Streets of Tarkov".into()), None);
    wait(&mut h, "map change", |a| matches!(&a.board().items[0].kind, Kind::Map(m) if m.map == "Streets of Tarkov" && m.img.is_some()));
    assert!(sel(&h).live.is_none(), "a plain picture stays one");
    // Own window.
    h.state_mut().choose_map(&Pop::MapPick { own: true }, Some("Customs".into()), None);
    wait(&mut h, "map window", |a| a.st.map_wins.first().is_some_and(|w| w.sel.img.is_some()));
    bye(h, &d);
}

#[test]
fn everything_comes_back() {
    let d = data("save");
    let mut h = start(&d);
    open(&mut h, "Passion for Ergonomics");
    open(&mut h, "Quests");
    let s = h.state_mut();
    s.paint((-3, -3), (4, 2), false);
    s.st.brush = 3;
    s.paint((5, -3), (9, 2), false);
    s.new_board();
    s.add_item(Kind::Note(Note { text: "Zweite Fläche".into(), size: 36.0, color: [1, 2, 3], frame: true, auto: true }), Some((7, -9)));
    s.choose_map(&twb::app::Pop::MapPick { own: true }, Some("Customs".into()), None);
    s.board_mut().cam = [1234.5, -77.25];
    s.board_mut().zoom = 0.5;
    s.zoom_to = 0.5;
    h.run_steps(3);
    wait(&mut h, "map window", |a| a.st.map_wins[0].sel.img.is_some());
    h.state_mut().st.map_wins[0].cam = [0.25, 0.75];
    h.state_mut().st.map_wins[0].zoom = 3.5;
    h.state_mut().persist(true);
    let before = serde_json::to_value(&h.state().st).unwrap();
    drop(h);
    let mut h = start(&d);
    h.run_steps(5);
    let after = serde_json::to_value(&h.state().st).unwrap();
    differences("", &before, &after);
    assert!(before == after, "state differs after a restart");
    bye(h, &d);
}

fn differences(at: &str, a: &serde_json::Value, b: &serde_json::Value) {
    use serde_json::Value::*;
    match (a, b) {
        (Object(x), Object(y)) => x.iter().for_each(|(k, v)| differences(&format!("{at}/{k}"), v, y.get(k).unwrap_or(&Null))),
        (Array(x), Array(y)) if x.len() == y.len() => x.iter().zip(y).enumerate().for_each(|(i, (v, w))| differences(&format!("{at}/{i}"), v, w)),
        _ if a != b => println!("{at}: {a} -> {b}"),
        _ => {}
    }
}

#[test]
fn damaged_file() {
    let d = data("broken");
    std::fs::write(d.join("state.json"), b"{ not json").unwrap();
    let h = start(&d);
    assert_eq!(h.state().st.boards.len(), 1);
    assert!(d.join("state.unreadable.json").exists());
    bye(h, &d);
}

#[test]
fn many_pages_stay_fast() {
    let d = data("speed");
    let mut h = start(&d);
    for p in ["Quests", "Ballistics", "Customs", "Mechanic", "Terminal", "Streets of Tarkov", "Gunsmith - M4A1", "Passion for Ergonomics"] {
        let t = std::time::Instant::now();
        open(&mut h, p);
        println!("{p}: {} ms with 31 frames", t.elapsed().as_millis());
    }
    no_overlap(h.state());
    let ids: HashSet<u64> = h.state().board().items.iter().map(|i| i.id).collect();
    println!("{} elements", ids.len());
    h.state_mut().look_at_all();
    h.run_steps(40);
    shot(&mut h, "09-overview");
    for z in [0.05, 0.12, 0.35, 0.7, 1.0] {
        h.state_mut().zoom_to = z;
        h.state_mut().board_mut().zoom = z;
        h.run_steps(5);
        let t = std::time::Instant::now();
        h.run_steps(20);
        println!("zoom {z}: {:.1} ms per frame", t.elapsed().as_secs_f32() * 50.0);
    }
    shot(&mut h, "10-close");
    bye(h, &d);
}

trait ByLabel {
    fn get_by_label_text(&self, t: &str);
}
impl ByLabel for H {
    /// Fails if no control with this label is there.
    fn get_by_label_text(&self, t: &str) {
        use egui_kittest::kittest::Queryable;
        let _ = self.get_by_label(t);
    }
}

/// Middle of the control with this label.
fn control(h: &H, t: &str) -> Pos2 {
    use egui_kittest::kittest::Queryable;
    h.get_by_label(t).rect().center()
}

#[test]
fn buttons_links_and_tabs() {
    let d = data("click");
    let mut h = start(&d);

    // Maps: button, where, which map.
    let p = control(&h, "Open a map");
    click(&mut h, p);
    shot(&mut h, "11-map-where");
    let p = control(&h, "On the grid");
    click(&mut h, p);
    shot(&mut h, "12-map-pick");
    // All maps are visible without scrolling.
    assert!(control(&h, "Icebreaker").y - control(&h, "Ground Zero").y > 12.0 * 20.0);
    let p = control(&h, "Customs");
    click(&mut h, p);
    wait(&mut h, "map", |a| a.board().items.iter().any(|i| matches!(&i.kind, Kind::Map(m) if m.img.is_some() && m.map == "Customs")));
    assert!(h.state().pop.is_none());
    let p = control(&h, "Open a map");
    click(&mut h, p);
    let p = control(&h, "In its own window");
    click(&mut h, p);
    let p = control(&h, "Customs");
    click(&mut h, p);
    wait(&mut h, "map window", |a| a.st.map_wins.first().is_some_and(|w| w.sel.img.is_some()));
    assert_eq!(h.state().board().items.len(), 1);

    // In the test it lies inside the main window; its cross removes it.
    {
        use egui_kittest::kittest::Queryable;
        let p = h.get_all_by_label("Close").map(|n| n.rect().center()).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
        click(&mut h, p);
    }
    assert!(h.state().st.map_wins.is_empty());

    // A click on a link opens that page as a new block.
    open(&mut h, "Passion for Ergonomics");
    let v = h.state().view();
    let r = v.cells(&find(&h, "text:Objectives").r);
    let mut at = None;
    for y in 0..(r.height() / 3.0) as i32 {
        for x in 0..(r.width() / 4.0) as i32 {
            let p = r.min + vec2(x as f32 * 4.0, y as f32 * 3.0);
            if matches!(h.state_mut().hit(&v, p), twb::input::Hit::Link(_, t) if &*t == "wiki:Customs") {
                at = Some(p);
            }
        }
    }
    let n = h.state().board().items.len();
    click(&mut h, at.expect("no link to Customs"));
    wait(&mut h, "linked page", |a| a.board().items.iter().any(|i| i.page == "Customs"));
    assert!(h.state().board().items.len() > n + 5);
    no_overlap(h.state());

    // Dragging that starts on a link moves the element and opens nothing.
    let i = find(&h, "text:Objectives");
    h.state_mut().look_at(&i.r, false);
    h.run_steps(60);

    // Size: the lower right corner, never over a neighbour.
    let i = find(&h, "text:Guide");
    h.state_mut().look_at(&i.r, true);
    h.run_steps(60);
    let v = h.state().view();
    let inset = Vec2::splat(3.0 * v.z as f32 + 4.0);
    let c = v.cells(&i.r).max - inset;
    // With Shift in single cells, otherwise in whole slots.
    ev(&mut h, Event::ModifiersChanged(Modifiers::SHIFT));
    drag(&mut h, c, c + vec2(-3.0 * CELL * v.z as f32, 0.0));
    ev(&mut h, Event::ModifiersChanged(Modifiers::NONE));
    assert_eq!(find(&h, "text:Guide").r.w, i.r.w - 3);
    let c = h.state().view().cells(&find(&h, "text:Guide").r).max - inset;
    drag(&mut h, c, c + vec2(2.0 * CELL * v.z as f32, 0.0));
    assert_eq!(find(&h, "text:Guide").r, i.r);
    let c = h.state().view().cells(&i.r).max - inset;
    drag(&mut h, c, c + vec2(0.0, 6.0 * CELL * v.z as f32));
    whole_slots(h.state());
    no_overlap(h.state());

    // A second board with its own content.
    let p = control(&h, "New board");
    click(&mut h, p);
    assert_eq!((h.state().st.boards.len(), h.state().st.active), (2, 1));
    assert!(h.state().board().items.is_empty());
    let p = control(&h, "Board 1");
    click(&mut h, p);
    assert_eq!(h.state().st.active, 0);

    // Colour button.
    let p = control(&h, "Colour the grid");
    click(&mut h, p);
    assert!(h.state().mode == Mode::Paint);
    shot(&mut h, "13-paint");
    bye(h, &d);
}

/// Needs the network: `cargo test --test board -- --ignored`.
#[test]
#[ignore]
fn live_search() {
    let d = data("live");
    let _ = std::fs::remove_dir_all(d.join("cache"));
    let mut h = start_with(&d, false);
    let p = pos2(SIZE.x / 2.0, 23.0);
    click(&mut h, p);
    ev(&mut h, Event::Text("passion for erg".into()));
    wait(&mut h, "hits", |a| !a.search.hits.is_empty());
    println!("{:?}", h.state().search.hits);
    shot(&mut h, "14-search");
    // The list is as high as its entries need.
    let last = h.state().search.hits.last().unwrap().clone();
    assert!(control(&h, &last).y > 40.0 + 20.0 * h.state().search.hits.len() as f32);
    // More text and Enter at once.
    ev(&mut h, Event::Text("o".into()));
    key(&mut h, Key::Enter, Modifiers::NONE);
    wait(&mut h, "page", |a| a.board().items.len() == 12);
    assert!(h.state().search.text.is_empty());
    // Words that are no beginning of a title.
    click(&mut h, p);
    ev(&mut h, Event::Text("ergonomics passion".into()));
    wait(&mut h, "full text hits", |a| !a.search.hits.is_empty());
    println!("{:?}", h.state().search.hits);
    bye(h, &d);
}

#[test]
fn closed_check_can_be_resumed() {
    use std::sync::atomic::Ordering::Relaxed;
    let d = data("paused");
    let mut h = start(&d);
    h.state().net.browser.paused.store(true, Relaxed);
    h.run_steps(3);
    shot(&mut h, "16-paused");
    click(&mut h, pos2(120.0, 868.0));
    assert!(!h.state().net.browser.paused.load(Relaxed));
    bye(h, &d);
}

#[test]
fn interactive_map() {
    use twb::app::Pop;
    use twb::input::Hit;
    use twb::live::Part;
    let d = data("live-map");
    let mut h = start(&d);
    h.state_mut().choose_map(&Pop::MapPick { own: false }, Some("Customs".into()), None);
    h.state_mut().look_at_all();
    h.run_steps(40);
    let id = h.state().board().items[0].id;
    let sel = |h: &H| match &h.state().board().items.iter().find(|i| i.id == id).unwrap().kind {
        Kind::Map(m) => m.clone(),
        _ => panic!(),
    };
    let live = |h: &H| *sel(h).live.unwrap();
    let im = h.state().live_map(&sel(&h)).unwrap();
    assert_eq!((im.cats.len(), im.marks.len(), im.groups[0].name.as_str()), (31, 566, "Extractions"));
    // Position from the lower left corner of the wiki to ours.
    let m = im.marks.iter().find(|m| m.id == "2").unwrap();
    assert!((m.at.x - 2713.0 / 4097.0).abs() < 1e-4 && (m.at.y - (1.0 - 586.5 / 2142.0)).abs() < 1e-4);

    // Finds a place on screen where `want` can be clicked.
    let place = |h: &mut H, want: Part| -> Pos2 {
        let v = h.state().view();
        let i = h.state().board().item(id).unwrap().clone();
        let r = v.cells(&i.r).intersect(h.state().canvas);
        for y in 0..(r.height() / 3.0) as i32 {
            for x in 0..(r.width() / 5.0) as i32 {
                let p = r.min + vec2(x as f32 * 5.0 + 2.0, y as f32 * 3.0 + 1.0);
                if h.state_mut().hit(&v, p) == Hit::Live(id, want.clone()) {
                    return p;
                }
            }
        }
        panic!("{want:?} is nowhere");
    };
    std::thread::sleep(std::time::Duration::from_millis(500));
    shot(&mut h, "20-live-map");

    // The wiki shows the exits and PMC spawns first; one click hides one.
    assert!(im.shows(&live(&h), 0) && !im.shows(&live(&h), 4));
    let p = place(&mut h, Part::Cat(0));
    click(&mut h, p);
    assert!(!im.shows(&live(&h), 0));
    let p = place(&mut h, Part::GroupEye(0));
    click(&mut h, p);
    assert!((0..3).all(|c| im.shows(&live(&h), c)));
    assert_eq!(live(&h).eyes.len(), 0, "back to the wiki's choice");
    let p = place(&mut h, Part::All);
    click(&mut h, p);
    assert!((0..31).all(|c| im.shows(&live(&h), c)));
    shot(&mut h, "21-live-all");
    let p = place(&mut h, Part::Nothing);
    click(&mut h, p);
    assert!((0..31).all(|c| !im.shows(&live(&h), c)));

    // The markers of a category, folded groups, and the wheel over the list.
    let p = place(&mut h, Part::Group(0));
    click(&mut h, p);
    assert!(live(&h).folded.contains("Extractions"));
    let cat = im.groups[1].cats[0];
    let p = place(&mut h, Part::Fold(cat));
    click(&mut h, p);
    let z = h.state().board().zoom;
    go(&mut h, p);
    wheel(&mut h, -3.0);
    assert_eq!(h.state().board().zoom, z);
    assert!(live(&h).scroll > 60.0);
    wheel(&mut h, 9.0);
    assert_eq!(live(&h).scroll, 0.0);
    // An entry shows its marker and opens the card.
    let mark = im.cats[cat].marks[2];
    let p = place(&mut h, Part::Entry(mark));
    click(&mut h, p);
    assert!(im.shows(&live(&h), cat));
    assert_eq!(live(&h).mark.as_ref(), Some(&im.marks[mark].id));
    shot(&mut h, "22-live-entry");

    // Search: type, then click a hit; its card has a picture and links.
    let p = place(&mut h, Part::Find);
    click(&mut h, p);
    h.run_steps(3);
    let cam = h.state().board().cam;
    ev(&mut h, Event::Text("dorm room 206".into()));
    h.run_steps(3);
    assert_eq!((live(&h).find.as_str(), h.state().board().cam), ("dorm room 206", cam));
    shot(&mut h, "23-live-search");
    let hit = im.marks.iter().position(|m| m.hay.contains("dorm") && m.hay.contains("room") && m.hay.contains("206")).unwrap();
    let p = place(&mut h, Part::Entry(hit));
    click(&mut h, p);
    assert!(h.state().finding.is_none());
    assert_eq!(live(&h).mark.as_ref(), Some(&im.marks[hit].id));
    // A click on a link in the card opens the page.
    let link = twb::imap::describe(&im.marks[hit].text, &Default::default(), None).blocks.iter().find_map(|b| match b {
        Block::Para(p) => p.spans.iter().find_map(|s| if let Span::Text { link: Some(l), .. } = s { Some(l.clone()) } else { None }),
        _ => None,
    });
    let p = place(&mut h, Part::CardLink(link.expect("a key is linked")));
    click(&mut h, p);
    // (Which is not among the pages of this test.)
    wait(&mut h, "answer", |a| a.reqs.is_empty() && a.toast.as_ref().is_some_and(|t| t.0.contains("206 key")));

    // A marker with a picture.
    let pic = (0..im.marks.len()).find(|&m| im.files_of(m).first().is_some_and(|f| im.pics[..50].contains(f))).unwrap();
    h.state_mut().board_mut().items.iter_mut().for_each(|i| {
        if let Kind::Map(MapSel { live: Some(l), .. }) = &mut i.kind {
            l.find.clear();
            l.eyes.insert(im.cats[im.marks[pic].cat].id.clone(), true);
            l.mark = Some(im.marks[pic].id.clone());
        }
    });
    wait(&mut h, "picture", |a| a.files.values().any(|f| f.is_some()));
    std::thread::sleep(std::time::Duration::from_millis(300));
    h.run_steps(10);
    shot(&mut h, "24-live-card");
    let p = place(&mut h, Part::CardPic);
    click(&mut h, p);
    assert!(live(&h).big);
    shot(&mut h, "25-live-card-big");
    let p = place(&mut h, Part::CardClose);
    click(&mut h, p);
    assert_eq!(live(&h).mark, None);

    // Dragging on the map moves the element; undo keeps the settings.
    let r = h.state().board().item(id).unwrap().r;
    let p = place(&mut h, Part::Map);
    drag(&mut h, p, p + vec2(0.0, 120.0));
    assert_ne!(h.state().board().item(id).unwrap().r, r);
    let set = live(&h);
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_eq!((h.state().board().item(id).unwrap().r, live(&h)), (r, set));

    // List away and back, then everything as the wiki has it.
    let p = place(&mut h, Part::Knob);
    click(&mut h, p);
    assert!(!live(&h).panel);
    shot(&mut h, "26-live-no-list");
    let p = place(&mut h, Part::Knob);
    click(&mut h, p);
    // All of it is there again after a restart.
    h.state_mut().persist(true);
    let set = live(&h);
    drop(h);
    let mut h = start(&d);
    assert_eq!(live(&h), set);
    let p = place(&mut h, Part::Reset);
    click(&mut h, p);
    assert_eq!(live(&h), Live::default());

    // In a window of its own (here inside the main window).
    h.state_mut().choose_map(&Pop::MapPick { own: true }, Some("Customs".into()), None);
    h.run_steps(10);
    std::thread::sleep(std::time::Duration::from_millis(300));
    shot(&mut h, "27-live-window");
    let win = |h: &H| h.state().st.map_wins[0].clone();
    let set = |h: &H| *win(h).sel.live.unwrap();
    use egui_kittest::kittest::Queryable;
    let bar = h.get_all_by_label("Interactive").next().unwrap().rect();
    let o = pos2(bar.min.x - 170.0, bar.max.y + 1.0);
    // Second line of the list: exits for PMCs.
    click(&mut h, o + vec2(100.0, 60.0 + 21.0 * 1.5));
    assert_eq!(set(&h).eyes.get("1"), Some(&false));
    // The wheel scrolls over the list and zooms over the map.
    wheel(&mut h, -2.0);
    assert!(set(&h).scroll > 40.0 && win(&h).zoom == 1.0);
    wheel(&mut h, 4.0);
    let m = o + vec2(600.0, 300.0);
    go(&mut h, m);
    wheel(&mut h, 8.0);
    assert!((win(&h).zoom - 4.0).abs() < 1e-6, "{}", win(&h).zoom);
    // Dragging the map moves it, dragging on the list does not.
    let cam = win(&h).cam;
    drag(&mut h, m, m + vec2(80.0, 40.0));
    assert!(win(&h).cam[0] < cam[0] && win(&h).cam[1] < cam[1]);
    let cam = win(&h).cam;
    drag(&mut h, o + vec2(100.0, 200.0), o + vec2(100.0, 260.0));
    assert_eq!(win(&h).cam, cam);
    // Search, and to the marker that was found.
    click(&mut h, o + vec2(100.0, 19.0));
    h.run_steps(3);
    ev(&mut h, Event::Text("dorm room 206".into()));
    h.run_steps(3);
    assert_eq!((set(&h).find.as_str(), win(&h).cam), ("dorm room 206", cam));
    click(&mut h, o + vec2(100.0, 60.0 + 21.0 * 1.5));
    let at = im.marks[hit].at;
    assert_eq!(win(&h).cam, [at.x as f64, at.y as f64]);
    assert_eq!(set(&h).mark.as_ref(), Some(&im.marks[hit].id));
    shot(&mut h, "28-live-window-found");
    bye(h, &d);
}
