//! Everything that is stored: boards, elements, their content, and the window layout.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

/// Edge length of one grid cell in world units.
pub const CELL: f32 = 40.0;
/// Slot size in cells: elements are always a whole number of slots wide and
/// high, so that they fit next to each other without gaps. One slot holds
/// exactly one picture of the wiki (16:9) with its title.
pub const SLOT: (i32, i32) = (8, 5);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImgRef {
    /// Address of the original, unscaled image.
    pub url: String,
    /// Size the wiki shows it at.
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Style {
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub strike: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub small: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Span {
    Text { t: String, s: Style, link: Option<Arc<str>> },
    Img { img: ImgRef, link: Option<Arc<str>> },
    Br,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Para {
    pub spans: Vec<Span>,
    #[serde(default)]
    pub indent: u8,
    #[serde(default)]
    pub bullet: Option<String>,
    /// 0 = normal text, otherwise a heading.
    #[serde(default)]
    pub head: u8,
    #[serde(default)]
    pub quote: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    pub blocks: Vec<Block>,
    pub cs: u16,
    pub rs: u16,
    pub head: bool,
    pub center: bool,
    #[serde(default)]
    pub bg: Option<[u8; 3]>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Block {
    Para(Para),
    Table {
        rows: Vec<Vec<Cell>>,
        /// Label/value list without cell borders (infoboxes).
        #[serde(default)]
        plain: bool,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Doc {
    pub title: String,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapVer {
    pub label: String,
    pub img: ImgRef,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub text: String,
    pub size: f32,
    pub color: [u8; 3],
    pub frame: bool,
    /// The element follows the size of its text until it is resized by hand.
    pub auto: bool,
}

/// What a map element or map window shows. The picture is kept so that it is
/// there again after a restart, even without a connection.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MapSel {
    pub map: String,
    pub ver: String,
    pub img: Option<ImgRef>,
    /// Settings of the interactive map; without them it is a plain picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live: Option<Box<Live>>,
}

/// What somebody has set in an interactive map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Live {
    /// Categories that differ from the wiki's own choice.
    pub eyes: BTreeMap<String, bool>,
    /// Groups whose categories are folded away.
    pub folded: BTreeSet<String>,
    /// Categories whose markers are listed.
    pub open: BTreeSet<String>,
    pub panel: bool,
    pub scroll: f32,
    pub find: String,
    /// Marker whose card is open, and whether its picture is large.
    pub mark: Option<String>,
    pub big: bool,
}

impl Default for Live {
    fn default() -> Self {
        Self { eyes: BTreeMap::new(), folded: BTreeSet::new(), open: BTreeSet::new(), panel: true, scroll: 0.0, find: String::new(), mark: None, big: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Doc(Arc<Doc>),
    Image { img: ImgRef, title: String, caption: String },
    Note(Note),
    Map(MapSel),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl GRect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn hits(&self, o: &GRect) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
    pub fn at(&self, dx: i32, dy: i32) -> Self {
        Self { x: self.x + dx, y: self.y + dy, ..*self }
    }
    pub fn union(&self, o: &GRect) -> Self {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Self { x, y, w: (self.x + self.w).max(o.x + o.w) - x, h: (self.y + self.h).max(o.y + o.h) - y }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: u64,
    pub r: GRect,
    /// Wiki page the element comes from; empty for notes and maps.
    pub page: String,
    /// Identifies the element within its page.
    pub key: String,
    pub kind: Kind,
    #[serde(default)]
    pub scroll: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Board {
    pub name: String,
    pub items: Vec<Item>,
    #[serde(with = "cells_io")]
    pub cells: HashMap<(i32, i32), u8>,
    /// World position in the middle of the window.
    pub cam: [f64; 2],
    pub zoom: f64,
}

impl Board {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), items: vec![], cells: HashMap::new(), cam: [0.0, 0.0], zoom: 1.0 }
    }
    pub fn item(&self, id: u64) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }
    pub fn item_mut(&mut self, id: u64) -> Option<&mut Item> {
        self.items.iter_mut().find(|i| i.id == id)
    }
}

/// Coloured cells are written as horizontal runs `[x, y, length, colour]`.
mod cells_io {
    use super::*;
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer>(m: &HashMap<(i32, i32), u8>, s: S) -> Result<S::Ok, S::Error> {
        super::runs(m).serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<HashMap<(i32, i32), u8>, D::Error> {
        let runs = Vec::<[i32; 4]>::deserialize(d)?;
        Ok(runs.into_iter().flat_map(|[x, y, n, c]| (0..n).map(move |i| ((x + i, y), c as u8))).collect())
    }
}

pub fn runs(m: &HashMap<(i32, i32), u8>) -> Vec<[i32; 4]> {
    let mut v: Vec<_> = m.iter().map(|(&(x, y), &c)| (y, x, c)).collect();
    v.sort_unstable();
    let mut out: Vec<[i32; 4]> = vec![];
    for (y, x, c) in v {
        match out.last_mut() {
            Some(r) if r[1] == y && r[0] + r[2] == x && r[3] == c as i32 => r[2] += 1,
            _ => out.push([x, y, 1, c as i32]),
        }
    }
    out
}

/// Position in physical pixels, exactly as Windows reports it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WinRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub max: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapWin {
    pub id: u64,
    pub sel: MapSel,
    pub cam: [f64; 2],
    /// 1 = the picture fits into the window.
    pub zoom: f64,
    pub win: Option<WinRect>,
    #[serde(default)]
    pub on_top: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub version: u32,
    pub boards: Vec<Board>,
    pub active: usize,
    pub next_id: u64,
    pub win: Option<WinRect>,
    pub on_top: bool,
    pub brush: u8,
    pub note_size: f32,
    pub note_color: [u8; 3],
    pub note_frame: bool,
    pub map_wins: Vec<MapWin>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            version: 1,
            boards: vec![Board::new("Board 1")],
            active: 0,
            next_id: 1,
            win: None,
            on_top: false,
            brush: 1,
            note_size: 22.0,
            note_color: [216, 213, 198],
            note_frame: false,
            map_wins: vec![],
        }
    }
}

impl State {
    pub fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }
    /// Makes a loaded state safe to use, whatever is in the file.
    pub fn repair(&mut self) {
        if self.boards.is_empty() {
            self.boards.push(Board::new("Board 1"));
        }
        self.active = self.active.min(self.boards.len() - 1);
        let top = self.boards.iter().flat_map(|b| b.items.iter().map(|i| i.id)).chain(self.map_wins.iter().map(|m| m.id)).max();
        self.next_id = self.next_id.max(top.unwrap_or(0) + 1);
        for b in &mut self.boards {
            if !b.zoom.is_finite() || b.zoom <= 0.0 {
                b.zoom = 1.0;
            }
            if !b.cam.iter().all(|c| c.is_finite()) {
                b.cam = [0.0, 0.0];
            }
            for i in &mut b.items {
                i.r.w = i.r.w.max(1);
                i.r.h = i.r.h.max(1);
            }
        }
    }
}
