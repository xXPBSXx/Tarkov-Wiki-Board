//! Finding room on the grid.

use crate::model::{GRect, SLOT};
use std::collections::{HashMap, HashSet, VecDeque};

/// Nearest offset to `want` at which none of `group` touches an obstacle.
///
/// The best position always lies either at the wanted spot or flush with the
/// edge of an obstacle, so only those coordinates have to be tried.
pub fn nearest_free(group: &[GRect], obstacles: &[GRect], want: (f32, f32)) -> (i32, i32) {
    let start = (want.0.round() as i32, want.1.round() as i32);
    let free = |dx: i32, dy: i32| group.iter().all(|g| {
        let g = g.at(dx, dy);
        obstacles.iter().all(|o| !g.hits(o))
    });
    if free(start.0, start.1) {
        return start;
    }
    let mut xs: HashSet<i32> = HashSet::from([start.0]);
    let mut ys: HashSet<i32> = HashSet::from([start.1]);
    for g in group {
        for o in obstacles {
            xs.extend([o.x - g.w - g.x, o.x + o.w - g.x]);
            ys.extend([o.y - g.h - g.y, o.y + o.h - g.y]);
        }
    }
    let order = |set: HashSet<i32>, w: f32| {
        let mut v: Vec<(f32, i32)> = set.into_iter().map(|c| ((c as f32 - w).powi(2), c)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        v
    };
    let (xs, ys) = (order(xs, want.0), order(ys, want.1));
    let mut best = (f32::INFINITY, start);
    for &(dx2, x) in &xs {
        if dx2 >= best.0 {
            break;
        }
        for &(dy2, y) in &ys {
            if dx2 + dy2 >= best.0 {
                break;
            }
            if free(x, y) {
                best = (dx2 + dy2, (x, y));
                break;
            }
        }
    }
    best.1
}

/// All cells of the coloured area that contains `at`.
pub fn zone(cells: &HashMap<(i32, i32), u8>, at: (i32, i32)) -> HashSet<(i32, i32)> {
    let mut out = HashSet::new();
    let Some(&c) = cells.get(&at) else { return out };
    let mut todo = VecDeque::from([at]);
    while let Some(p) = todo.pop_front() {
        if cells.get(&p) == Some(&c) && out.insert(p) {
            todo.extend([(p.0 + 1, p.1), (p.0 - 1, p.1), (p.0, p.1 + 1), (p.0, p.1 - 1)]);
        }
    }
    out
}

/// Like [`nearest_free`], but the whole group must stay inside `zone`.
pub fn nearest_in_zone(group: &[GRect], obstacles: &[GRect], zone: &HashSet<(i32, i32)>, want: (f32, f32)) -> Option<(i32, i32)> {
    let first = group.first()?;
    let area: i64 = group.iter().map(|g| g.w as i64 * g.h as i64).sum();
    if zone.len() > 40_000 || area > zone.len() as i64 {
        return None;
    }
    let near: Vec<&GRect> = obstacles.iter().collect();
    let mut cand: Vec<(f32, i32, i32)> = zone
        .iter()
        .map(|&(x, y)| {
            let (dx, dy) = (x - first.x, y - first.y);
            ((dx as f32 - want.0).powi(2) + (dy as f32 - want.1).powi(2), dx, dy)
        })
        .collect();
    cand.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    cand.into_iter()
        .find(|&(_, dx, dy)| {
            group.iter().all(|g| {
                let g = g.at(dx, dy);
                near.iter().all(|o| !g.hits(o)) && (g.y..g.y + g.h).all(|y| (g.x..g.x + g.w).all(|x| zone.contains(&(x, y))))
            })
        })
        .map(|(_, dx, dy)| (dx, dy))
}

/// Lines the elements up with the neighbours they touch: `at`, or up to two
/// cells beside it, so that edges run through instead of being slightly off.
pub fn line_up(group: &[GRect], obstacles: &[GRect], at: (i32, i32), free: impl Fn(i32, i32) -> bool) -> (i32, i32) {
    let (mut dx, mut dy): (Option<i32>, Option<i32>) = (None, None);
    let less = |best: &mut Option<i32>, d: i32| {
        if best.is_none_or(|b| d.abs() < b.abs()) {
            *best = Some(d);
        }
    };
    for g in group.iter().map(|g| g.at(at.0, at.1)) {
        for o in obstacles {
            let (gx, gy, ox, oy) = (g.x + g.w, g.y + g.h, o.x + o.w, o.y + o.h);
            if (gx == o.x || ox == g.x) && g.y < oy && o.y < gy {
                less(&mut dy, o.y - g.y);
                less(&mut dy, oy - gy);
            }
            if (gy == o.y || oy == g.y) && g.x < ox && o.x < gx {
                less(&mut dx, o.x - g.x);
                less(&mut dx, ox - gx);
            }
        }
    }
    // Touching on both sides of a corner, everything is in place already.
    let to = match (dx, dy) {
        (Some(d), None) if d.abs() <= 2 => (at.0 + d, at.1),
        (None, Some(d)) if d.abs() <= 2 => (at.0, at.1 + d),
        _ => at,
    };
    if to != at && free(to.0, to.1) {
        to
    } else {
        at
    }
}

/// How good a block of elements (in slots) is; less is better. Little is
/// wasted, and the shape fits a screen.
pub fn score(v: &[GRect]) -> f64 {
    let (w, h) = v.iter().fold((1, 1), |m, r| (m.0.max(r.x + r.w), m.1.max(r.y + r.h)));
    let shape = (w as f64 * SLOT.0 as f64 / (h as f64 * SLOT.1 as f64) / 1.7).ln().abs();
    (w * h) as f64 * (1.0 + 0.5 * shape)
}

/// Ways to put elements of the given sizes (in slots) into one block, each
/// with its score. Later elements fill holes that earlier ones have left.
pub fn packs(sizes: &[(i32, i32)]) -> Vec<(f64, Vec<GRect>)> {
    let widest = sizes.iter().map(|s| s.0).max().unwrap_or(1);
    let area: i32 = sizes.iter().map(|s| s.0 * s.1).sum();
    let most = (((area as f64).sqrt() * 2.0).ceil() as i32 + 1).max(widest);
    // Large ones first leaves fewer holes. The first element, which tells what
    // the page is, stays in its corner, and a small gain does not count.
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    if let Some(o) = order.get_mut(1..) {
        o.sort_by_key(|&k| (-sizes[k].1, -sizes[k].0));
    }
    let sorted: Vec<(i32, i32)> = order.iter().map(|&k| sizes[k]).collect();
    let mut out = vec![];
    for w in widest..=most {
        let plain = pack_into(sizes, w);
        let mut dense = plain.clone();
        for (&k, r) in order.iter().zip(pack_into(&sorted, w)) {
            dense[k] = r;
        }
        out.push((score(&plain), plain));
        out.push((score(&dense) * 1.07, dense));
    }
    out
}

/// The best of [`packs`].
pub fn pack(sizes: &[(i32, i32)]) -> Vec<GRect> {
    packs(sizes).into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map(|p| p.1).unwrap_or_default()
}

/// Free room within a coloured area, for quick questions about rectangles.
pub struct Room {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    /// Number of free cells above and to the left of every corner.
    sum: Vec<i32>,
}

impl Room {
    pub fn new(zone: &HashSet<(i32, i32)>, obstacles: &[GRect]) -> Option<Self> {
        let r = zone.iter().map(|c| GRect::new(c.0, c.1, 1, 1)).reduce(|a, b| a.union(&b))?;
        if r.w as i64 * r.h as i64 > 4_000_000 {
            return None;
        }
        let near: Vec<&GRect> = obstacles.iter().filter(|o| o.hits(&r)).collect();
        let row = r.w as usize + 1;
        let mut sum = vec![0; row * (r.h as usize + 1)];
        for y in 0..r.h {
            for x in 0..r.w {
                let c = (r.x + x, r.y + y);
                let cell = GRect::new(c.0, c.1, 1, 1);
                let free = zone.contains(&c) && near.iter().all(|o| !o.hits(&cell));
                let i = (y as usize + 1) * row + x as usize + 1;
                sum[i] = free as i32 + sum[i - 1] + sum[i - row] - sum[i - row - 1];
            }
        }
        Some(Self { x: r.x, y: r.y, w: r.w, h: r.h, sum })
    }

    /// Nearest place to `want` at which a rectangle of this size is free.
    pub fn nearest(&self, w: i32, h: i32, want: (i32, i32)) -> Option<(i32, i32)> {
        let row = self.w as usize + 1;
        let at = |x: i32, y: i32| self.sum[y as usize * row + x as usize];
        let spots = (0..=self.h - h).flat_map(|y| (0..=self.w - w).map(move |x| (x, y)));
        spots
            .filter(|&(x, y)| at(x + w, y + h) - at(x, y + h) - at(x + w, y) + at(x, y) == w * h)
            .map(|(x, y)| (x + self.x, y + self.y))
            .min_by_key(|&(x, y)| ((x - want.0).pow(2) + (y - want.1).pow(2), y, x))
    }
}

fn pack_into(sizes: &[(i32, i32)], width: i32) -> Vec<GRect> {
    let mut used: HashSet<(i32, i32)> = HashSet::new();
    let mut out = vec![];
    for &(w, h) in sizes {
        let cells = |x: i32, y: i32| (y..y + h).flat_map(move |b| (x..x + w).map(move |a| (a, b)));
        let spot = (0..).flat_map(|y| (0..=width - w).map(move |x| (x, y))).find(|&(x, y)| cells(x, y).all(|c| !used.contains(&c)));
        let (x, y) = spot.unwrap_or((0, 0));
        used.extend(cells(x, y));
        out.push(GRect::new(x, y, w, h));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_spot_is_kept() {
        assert_eq!(nearest_free(&[GRect::new(0, 0, 2, 2)], &[GRect::new(10, 10, 3, 3)], (4.2, 3.9)), (4, 4));
    }

    #[test]
    fn matches_exhaustive_search() {
        // A fixed pseudo-random sequence keeps failures reproducible.
        let mut s = 12345u64;
        let mut rnd = |n: i32| {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((s >> 33) % n as u64) as i32
        };
        for _ in 0..300 {
            let obs: Vec<GRect> = (0..12).map(|_| GRect::new(rnd(24) - 12, rnd(24) - 12, 1 + rnd(6), 1 + rnd(6))).collect();
            let group: Vec<GRect> = (0..1 + rnd(3)).map(|i| GRect::new(i * 5, rnd(3), 1 + rnd(4), 1 + rnd(4))).collect();
            let want = (rnd(200) as f32 / 10.0 - 10.0, rnd(200) as f32 / 10.0 - 10.0);
            let got = nearest_free(&group, &obs, want);
            let d = |p: (i32, i32)| (p.0 as f32 - want.0).powi(2) + (p.1 as f32 - want.1).powi(2);
            let ok = |x: i32, y: i32| group.iter().all(|g| obs.iter().all(|o| !g.at(x, y).hits(o)));
            assert!(ok(got.0, got.1));
            let start = (want.0.round() as i32, want.1.round() as i32);
            if !ok(start.0, start.1) {
                let best = (-50..50).flat_map(|x| (-50..50).map(move |y| (x, y))).filter(|p| ok(p.0, p.1)).map(d).fold(f32::INFINITY, f32::min);
                assert!((d(got) - best).abs() < 1e-3, "{got:?} {} {best}", d(got));
            }
        }
    }

    #[test]
    fn stays_in_zone() {
        let cells: HashMap<_, _> = (0..10).flat_map(|x| (0..4).map(move |y| ((x, y), 1u8))).collect();
        let z = zone(&cells, (1, 1));
        assert_eq!(z.len(), 40);
        let item = [GRect::new(0, 0, 3, 3)];
        // Outside would be closer, but inside there is still room.
        let p = nearest_in_zone(&item, &[GRect::new(0, 0, 6, 4)], &z, (0.0, 0.0));
        assert_eq!(p, Some((6, 0)));
        assert_eq!(nearest_in_zone(&item, &[GRect::new(0, 0, 8, 4)], &z, (0.0, 0.0)), None);
    }

    #[test]
    fn packing_never_overlaps() {
        let sizes: Vec<(i32, i32)> = (0..40).map(|i| (1 + i * 7 % 4, 1 + i * 5 % 3)).collect();
        let r = pack(&sizes);
        for i in 0..r.len() {
            assert_eq!((r[i].w, r[i].h), sizes[i]);
            for j in 0..i {
                assert!(!r[i].hits(&r[j]));
            }
        }
    }

    #[test]
    fn room_in_a_zone() {
        let z: HashSet<(i32, i32)> = (-5..15).flat_map(|x| (3..13).map(move |y| (x, y))).collect();
        let room = Room::new(&z, &[GRect::new(-5, 3, 6, 2)]).unwrap();
        assert_eq!(room.nearest(8, 5, (-5, 3)), Some((-5, 5)));
        assert_eq!(room.nearest(8, 9, (-5, 3)), Some((1, 3)));
        assert_eq!(room.nearest(20, 10, (-5, 3)), None);
    }

    #[test]
    fn holes_are_filled() {
        // The single slot at the end fits beside the wide one at the start.
        let r = pack_into(&[(3, 1), (2, 2), (2, 2), (1, 1)], 4);
        assert_eq!(r[3], GRect::new(3, 0, 1, 1));
    }

    #[test]
    fn lines_up_with_neighbours() {
        let tile = [GRect::new(0, 0, 8, 5)];
        let o = [GRect::new(8, 0, 8, 5)];
        let free = |x: i32, y: i32| !tile[0].at(x, y).hits(&o[0]);
        // Beside the neighbour, one row too low.
        assert_eq!(line_up(&tile, &o, (0, 1), free), (0, 0));
        // Below it, two columns too far to the right.
        assert_eq!(line_up(&tile, &o, (10, 5), free), (8, 5));
        // Three cells are on purpose, and so is a gap.
        assert_eq!(line_up(&tile, &o, (0, 3), free), (0, 3));
        assert_eq!(line_up(&tile, &o, (-1, 1), free), (-1, 1));
    }
}
