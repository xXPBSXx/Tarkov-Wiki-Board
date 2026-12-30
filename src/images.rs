//! Pictures: loaded in the background, in the resolution the zoom level needs.

use crate::net::Net;
use egui::{Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Widths that are requested from the wiki; 0 is the original.
const LEVELS: [u32; 4] = [360, 1000, 2400, 0];
const TILE: usize = 2048;
const MAX_SIDE: u32 = 12_000;
const GPU_BUDGET: usize = 900 * 1024 * 1024;
const UPLOAD_PER_FRAME: usize = 48 * 1024 * 1024;
const WORKERS: usize = 5;

struct Tile {
    /// Part of the picture this tile covers, 0..1.
    part: Rect,
    /// The same part inside the texture, without the shared border.
    uv: Rect,
    tex: TextureHandle,
}

struct Tex {
    size: [usize; 2],
    tiles: Vec<Tile>,
    bytes: usize,
    used: u64,
}

#[derive(Default)]
enum Slot {
    #[default]
    Empty,
    Loading,
    Ready(Tex),
}

#[derive(Default)]
struct Entry {
    slots: [Slot; 4],
    /// Level that already is the original; higher ones would add nothing.
    full_at: Option<usize>,
    fail: Option<(Instant, u32, String)>,
}

struct Raw {
    size: [usize; 2],
    tiles: VecDeque<(Rect, Rect, ColorImage)>,
}

struct Done {
    url: String,
    level: usize,
    res: Result<Raw, String>,
}

type Queue = Arc<(Mutex<VecDeque<(String, usize)>>, Condvar)>;

pub struct Images {
    queue: Queue,
    rx: Receiver<Done>,
    map: HashMap<String, Entry>,
    /// Decoded, but not completely handed to the graphics card yet.
    uploads: VecDeque<(String, usize, Raw, Vec<Tile>)>,
    bytes: usize,
    frame: u64,
}

pub enum Shown {
    Yes,
    Loading,
    Failed(String),
}

impl Images {
    pub fn new(net: Arc<Net>, ctx: &egui::Context) -> Self {
        let queue: Queue = Default::default();
        let (tx, rx) = channel();
        for _ in 0..WORKERS {
            let (q, tx, net, ctx) = (queue.clone(), tx.clone(), net.clone(), ctx.clone());
            std::thread::spawn(move || work(q, tx, net, ctx));
        }
        Self { queue, rx, map: HashMap::new(), uploads: VecDeque::new(), bytes: 0, frame: 0 }
    }

    /// Call once per frame before anything is drawn.
    pub fn begin(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        while let Ok(d) = self.rx.try_recv() {
            match d.res {
                Ok(raw) => self.uploads.push_back((d.url, d.level, raw, vec![])),
                Err(why) => {
                    let e = self.map.entry(d.url).or_default();
                    e.slots[d.level] = Slot::Empty;
                    let n = e.fail.as_ref().map_or(0, |f| f.1) + 1;
                    let wait = Duration::from_secs(10 * (1 << n.min(6)) as u64);
                    e.fail = Some((Instant::now() + wait, n, why));
                }
            }
        }
        let mut left = UPLOAD_PER_FRAME as isize;
        while left > 0 {
            let Some((url, level, raw, tiles)) = self.uploads.front_mut() else { break };
            if let Some((part, uv, img)) = raw.tiles.pop_front() {
                left -= (img.pixels.len() * 4) as isize;
                tiles.push(Tile { part, uv, tex: ctx.load_texture("wiki", img, TextureOptions::LINEAR) });
                continue;
            }
            let bytes = tiles.iter().map(|t| t.tex.size()[0] * t.tex.size()[1] * 4).sum();
            let e = self.map.entry(url.clone()).or_default();
            if LEVELS[*level] == 0 || (raw.size[0] as u32) < LEVELS[*level] {
                e.full_at = Some(e.full_at.map_or(*level, |f| f.min(*level)));
            }
            e.fail = None;
            e.slots[*level] = Slot::Ready(Tex { size: raw.size, tiles: std::mem::take(tiles), bytes, used: self.frame });
            self.bytes += bytes;
            self.uploads.pop_front();
        }
        if !self.uploads.is_empty() {
            ctx.request_repaint();
        }
        if self.bytes > GPU_BUDGET {
            self.evict();
        }
    }

    fn evict(&mut self) {
        let mut old: Vec<(u64, String, usize)> = vec![];
        for (u, e) in &self.map {
            for (i, s) in e.slots.iter().enumerate() {
                if let Slot::Ready(t) = s {
                    if t.used + 2 < self.frame {
                        old.push((t.used, u.clone(), i));
                    }
                }
            }
        }
        old.sort();
        for (_, u, i) in old {
            if self.bytes <= GPU_BUDGET * 3 / 4 {
                break;
            }
            if let Some(e) = self.map.get_mut(&u) {
                if let Slot::Ready(t) = std::mem::take(&mut e.slots[i]) {
                    self.bytes -= t.bytes;
                }
            }
        }
    }

    /// Everything that failed may be tried again at once.
    pub fn retry(&mut self) {
        self.map.values_mut().for_each(|e| e.fail = None);
    }

    pub fn busy(&self) -> usize {
        self.map.values().flat_map(|e| &e.slots).filter(|s| matches!(s, Slot::Loading)).count()
    }

    /// Size of the original, as far as it is known.
    pub fn size(&self, url: &str) -> Option<Vec2> {
        let e = self.map.get(url)?;
        e.slots.iter().rev().find_map(|s| match s {
            Slot::Ready(t) => Some(Vec2::new(t.size[0] as f32, t.size[1] as f32)),
            _ => None,
        })
    }

    /// Draws the picture into `r` and requests a sharper version if needed.
    pub fn draw(&mut self, p: &egui::Painter, r: Rect, url: &str) -> Shown {
        let need = r.width() * p.pixels_per_point() * 0.8;
        let mut want = LEVELS.iter().position(|l| *l == 0 || *l as f32 >= need).unwrap_or(LEVELS.len() - 1);
        if !self.map.contains_key(url) {
            self.map.insert(url.to_owned(), Entry::default());
        }
        let Some(e) = self.map.get_mut(url) else { return Shown::Loading };
        if let Some(f) = e.full_at {
            want = want.min(f);
        }
        let may = e.fail.as_ref().is_none_or(|f| f.0 <= Instant::now());
        if matches!(e.slots[want], Slot::Empty) && may {
            e.slots[want] = Slot::Loading;
            if let Ok(mut q) = self.queue.0.lock() {
                q.push_back((url.to_owned(), want));
                self.queue.1.notify_one();
            }
        }
        // Best picture at hand: the wanted one, else a sharper, else a coarser one.
        let order = (want..4).chain((0..want).rev());
        let best = order.into_iter().find(|i| matches!(e.slots[*i], Slot::Ready(_)));
        let Some(Slot::Ready(t)) = best.map(|i| &mut e.slots[i]) else {
            return match &e.fail {
                Some((_, _, why)) => Shown::Failed(why.clone()),
                None => Shown::Loading,
            };
        };
        t.used = self.frame;
        let clip = p.clip_rect();
        for tile in &t.tiles {
            let part = Rect::from_min_max(r.min + tile.part.min.to_vec2() * r.size(), r.min + tile.part.max.to_vec2() * r.size());
            if part.intersects(clip) {
                p.image(tile.tex.id(), part, tile.uv, Color32::WHITE);
            }
        }
        Shown::Yes
    }
}

fn work(q: Queue, tx: Sender<Done>, net: Arc<Net>, ctx: egui::Context) {
    loop {
        let (url, level) = {
            let Ok(mut l) = q.0.lock() else { return };
            loop {
                // What was asked for last is what is being looked at.
                if let Some(j) = l.pop_back() {
                    break j;
                }
                l = match q.1.wait(l) {
                    Ok(l) => l,
                    Err(_) => return,
                };
            }
        };
        let addr = crate::wiki::scaled(&url, LEVELS[level]);
        let res = net.image(&addr).and_then(|d| {
            decode(&d).inspect_err(|_| {
                // A broken copy must not stay around.
                let _ = std::fs::remove_file(net.image_file(&addr));
            })
        });
        if tx.send(Done { url, level, res }).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

fn decode(data: &[u8]) -> Result<Raw, String> {
    let mut rd = image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format().map_err(|e| e.to_string())?;
    let mut lim = image::Limits::default();
    lim.max_alloc = Some(1536 * 1024 * 1024);
    rd.limits(lim);
    let mut img = rd.decode().map_err(|e| format!("unreadable picture: {e}"))?;
    if img.width().max(img.height()) > MAX_SIDE {
        img = img.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Triangle);
    }
    let img = img.into_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    if w == 0 || h == 0 {
        return Err("empty picture".into());
    }
    let px = img.as_raw();
    let mut tiles = VecDeque::new();
    for y0 in (0..h).step_by(TILE) {
        for x0 in (0..w).step_by(TILE) {
            let (x1, y1) = ((x0 + TILE).min(w), (y0 + TILE).min(h));
            // One extra pixel on every side keeps the seams invisible.
            let (bx0, by0, bx1, by1) = (x0.saturating_sub(1), y0.saturating_sub(1), (x1 + 1).min(w), (y1 + 1).min(h));
            let (tw, th) = (bx1 - bx0, by1 - by0);
            let mut buf = Vec::with_capacity(tw * th * 4);
            for y in by0..by1 {
                buf.extend_from_slice(&px[(y * w + bx0) * 4..(y * w + bx1) * 4]);
            }
            let f = |x: usize, y: usize, w: usize, h: usize| Pos2::new(x as f32 / w as f32, y as f32 / h as f32);
            tiles.push_back((
                Rect::from_min_max(f(x0, y0, w, h), f(x1, y1, w, h)),
                Rect::from_min_max(f(x0 - bx0, y0 - by0, tw, th), f(x1 - bx0, y1 - by0, tw, th)),
                ColorImage::from_rgba_unmultiplied([tw, th], &buf),
            ));
        }
    }
    Ok(Raw { size: [w, h], tiles })
}
