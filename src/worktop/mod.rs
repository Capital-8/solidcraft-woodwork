//! Worktop over the selected cabinets: one piece per straight run, joined in the corners
//! (butt or mitre), with optional dog holes and a cut-out in the first piece.
//!
//! Numeric, not parametric: the cabinets are measured where they stand (`inspect.measure`'s
//! world boxes) and each piece is a box, or a sketch outline extruded for a mitred piece, at
//! world coordinates in a component of its own that stays on the origin. `lib.rs` makes that
//! component, and replaces it when Worktop runs again with the same name.

use crate::kit::{check, Kit};
use crate::select::{self, owner, Plan};
use crate::Commands;
use serde_json::{json, Value};

const TOLERANCE: f64 = 0.5; // mm
const DOG: f64 = 20.0; // dog hole diameter, mm
const GRID: f64 = 96.0; // between dog holes, mm: the MFT pattern
const EDGE: f64 = 60.0; // least from a dog hole to the piece's edge, mm
const CLEAR: f64 = 50.0; // least from a joint to a cut-out or a tool's opening, mm

// ponytail: the tool's shelf is a fixed 18 mm board on 18 x 40 battens, not fields.
const BOARD: f64 = 18.0; // the tool shelf's thickness, mm
const BATTEN: [f64; 2] = [18.0, 40.0]; // a batten under it: thick against the side, high

type V = [f64; 2];

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// How far a plan box reaches along a direction: lowest and highest.
fn span(b: Plan, d: V) -> (f64, f64) {
    let (a, c) = (dot([b[0], b[1]], d), dot([b[2], b[3]], d));
    (a.min(c), a.max(c))
}

/// The part of `w` within `depth` of its edge in the direction `back`.
fn strip(w: Plan, back: V, depth: f64) -> Plan {
    let mut s = w;
    match back {
        [x, _] if x > 0.5 => s[0] = w[2] - depth,
        [x, _] if x < -0.5 => s[2] = w[0] + depth,
        [_, y] if y > 0.5 => s[1] = w[3] - depth,
        _ => s[3] = w[1] + depth,
    }
    s
}

/// Rounded to a millionth of a mm, so 600 does not come out as 599.9999999999999.
fn round(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

/// A length in mm for the app, rounded. A zero is a zero, not a minus zero.
fn mm(v: f64) -> String {
    let v = round(v);
    crate::kit::mm(if v == 0.0 { 0.0 } else { v })
}

/// A plan box of a cabinet, or of one leg of a corner cabinet, and the way its front faces.
struct Foot {
    cabinet: String,
    plan: Plan,
    front: V,
}

/// A cabinet's feet and the height of its top. A box cabinet has one, its sides and back seen
/// from above. A corner cabinet (its two sides stand square to each other) has a leg ending in
/// each side, the whole length of the cabinet that way and as deep, from its wall, as that
/// side is long, facing the way the other side faces out.
fn feet(measure: &Value, name: &str) -> Result<(Vec<Foot>, f64), String> {
    let c = select::named(measure, name)?;
    let mut whole = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for body in measure["bodies"].as_array().into_iter().flatten() {
        let part = body["name"].as_str().unwrap_or_default();
        let Some(part) = part.strip_prefix(name).and_then(|p| p.strip_prefix(' ')) else {
            continue;
        };
        if !["Side L", "Side R", "Back", "Back return"].contains(&part) {
            continue;
        }
        let at = |end: &str, i: usize| body["bbox"][end][i].as_f64().unwrap_or(f64::NAN);
        // A side turned off a quarter turn no longer fills its box.
        let size: f64 = (0..3).map(|i| at("max", i) - at("min", i)).product();
        check(
            !part.starts_with("Side") || body["volume_mm3"].as_f64().is_none_or(|v| v > 0.8 * size),
            &format!("`{name}` is turned off a quarter turn: a worktop needs cabinets square to the axes"),
        )?;
        whole = [
            whole[0].min(at("min", 0)),
            whole[1].min(at("min", 1)),
            whole[2].max(at("max", 0)),
            whole[3].max(at("max", 1)),
        ];
    }
    let out = |side: &str| {
        let d = c.toward(side).0;
        [d[0], d[1]]
    };
    let (l, r) = (out("left"), out("right"));
    let feet = match dot(l, r) == 0.0 {
        true => vec![(c.sides[0], r), (c.sides[1], l)]
            .into_iter()
            .map(|(side, front)| {
                let (lo, hi) = span(side, front);
                let back = front.map(|v| -v);
                (strip(whole, back, hi - lo), front)
            })
            .collect(),
        false => vec![(whole, [r[1], -r[0]])],
    };
    let feet = feet.into_iter();
    let feet = feet.map(|(plan, front)| Foot {
        cabinet: name.to_string(),
        plan,
        front,
    });
    Ok((feet.collect(), c.max[2]))
}

/// A straight run of cabinets facing the same way: the way its right is seen from the front,
/// where its wall is and how deep it is to the worktop's front edge (along -front), and where
/// its cabinets start and end along it.
struct Run {
    front: V,
    right: V,
    wall: f64,
    depth: f64,
    ends: [f64; 2],
    first: String,
}

impl Run {
    fn back(&self) -> V {
        self.front.map(|v| -v)
    }

    /// Where `other`'s wall and its front edge are, along this run.
    fn across(&self, other: &Run) -> (f64, f64) {
        let s = dot(other.back(), self.right);
        (other.wall * s, (other.wall - other.depth) * s)
    }
}

/// One piece of the worktop: its run's directions, wall and depth, and where it ends along the
/// run at the back and at the front edge, left and right. A mitred end is not square.
#[derive(Clone)]
pub struct Piece {
    right: V,
    back: V,
    wall: f64,
    depth: f64,
    left: (f64, f64),
    right_end: (f64, f64),
}

impl Piece {
    fn square(&self) -> bool {
        (self.left.0 - self.left.1).abs() < 1e-6
            && (self.right_end.0 - self.right_end.1).abs() < 1e-6
    }

    /// Its left end, at the back or the front edge, whichever is further left.
    fn start(&self) -> f64 {
        self.left.0.min(self.left.1)
    }

    /// Its length along the run, what it is bought at.
    pub fn length(&self) -> f64 {
        self.right_end.0.max(self.right_end.1) - self.start()
    }

    /// A point in the world from one on the piece: `x` from its left end, `y` from its front
    /// edge towards the wall.
    fn world(&self, x: f64, y: f64) -> V {
        let (u, w) = (self.start() + x, self.wall - self.depth + y);
        [
            round(u * self.right[0] + w * self.back[0]),
            round(u * self.right[1] + w * self.back[1]),
        ]
    }

    /// Its outline in the world: back left, back right, front right, front left.
    fn outline(&self) -> Vec<V> {
        let s = self.start();
        [
            (self.left.0, self.depth),
            (self.right_end.0, self.depth),
            (self.right_end.1, 0.0),
            (self.left.1, 0.0),
        ]
        .map(|(u, y)| self.world(u - s, y))
        .to_vec()
    }

    /// Its outline in the world, every length with its unit: the rule is that every length sent
    /// to the app carries its unit (#323).
    fn outline_with_units(&self) -> Vec<Value> {
        self.outline()
            .iter()
            .map(|p| json!([mm(p[0]), mm(p[1])]))
            .collect()
    }

    /// Whether a point on the piece (as `world` takes it) is on it, its edge included.
    fn holds(&self, x: f64, y: f64) -> bool {
        let t = y / self.depth; // 0 at the front edge, 1 at the wall
        let u = self.start() + x;
        let lo = self.left.1 + (self.left.0 - self.left.1) * t;
        let hi = self.right_end.1 + (self.right_end.0 - self.right_end.1) * t;
        (-1e-6..=self.depth + 1e-6).contains(&y) && u >= lo - 1e-6 && u <= hi + 1e-6
    }

    /// Whether a rectangle on the piece, x0, y0, x1, y1, lies on it.
    fn fits(&self, r: [f64; 4]) -> bool {
        [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])]
            .iter()
            .all(|&(x, y)| self.holds(x, y))
    }

    /// The square part, where the piece is whole from the front edge to the wall: x0, x1.
    fn whole(&self) -> (f64, f64) {
        let s = self.start();
        (
            self.left.0.max(self.left.1) - s,
            self.right_end.0.min(self.right_end.1) - s,
        )
    }

    /// A rectangle on the piece in the world: corner and size along X and Y.
    fn world_box(&self, r: [f64; 4]) -> (V, V) {
        let (a, b) = (self.world(r[0], r[1]), self.world(r[2], r[3]));
        let lo = [a[0].min(b[0]), a[1].min(b[1])];
        (
            lo,
            [round(a[0].max(b[0]) - lo[0]), round(a[1].max(b[1]) - lo[1])],
        )
    }
}

/// A side wing's legs: their side, and how far in from the wing's edges, in mm.
const LEG: f64 = 40.0;
const LEG_IN: f64 = 30.0;

/// A bolt hole for the tool's feet in its shelf, in mm: an M6 bolt with play.
const BOLT_D: f64 = 8.0;

/// The selected cabinets' worktop pieces, longest first, and the height of its underside.
pub fn plan(
    measure: &Value,
    cabinets: &[String],
    joint: &str,
    overhangs: [f64; 4],
) -> Result<(Vec<Piece>, f64), String> {
    let [front_overhang, left_overhang, right_overhang, back_overhang] = overhangs;
    check(
        !cabinets.is_empty(),
        "select the cabinets for the worktop first",
    )?;
    let mut all: Vec<Foot> = vec![];
    let mut top: Option<(f64, &str)> = None;
    for name in cabinets {
        let (feet, height) = feet(measure, name)?;
        if let Some((first, one)) = top {
            check(
                (height - first).abs() <= TOLERANCE,
                &format!("`{name}` is not as high as `{one}`: the worktop needs every cabinet's top at the same height, or choose Layout: Island or bench"),
            )?;
        }
        top = top.or(Some((height, name)));
        all.extend(feet);
    }
    // The feet by the way they face: a run each.
    let mut runs: Vec<Run> = vec![];
    let mut fronts: Vec<V> = vec![];
    for foot in &all {
        if !fronts.contains(&foot.front) {
            fronts.push(foot.front);
        }
    }
    for front in fronts {
        let feet: Vec<&Foot> = all.iter().filter(|f| f.front == front).collect();
        let (right, back) = ([-front[1], front[0]], front.map(|v| -v));
        let wall = (feet.iter().map(|f| span(f.plan, back).1)).fold(f64::NEG_INFINITY, f64::max);
        let carcass = (feet.iter().map(|f| span(f.plan, back).0)).fold(f64::INFINITY, f64::min);
        let behind = feet.iter().find(|f| span(f.plan, back).1 == wall);
        for foot in &feet {
            check(
                wall - span(foot.plan, back).1 <= TOLERANCE,
                &format!(
                    "`{}` and `{}` face the same way but do not stand against the same wall: make one worktop per run, with different names",
                    behind.map(|f| f.cabinet.as_str()).unwrap_or_default(),
                    foot.cabinet
                ),
            )?;
        }
        let lo = (feet.iter().map(|f| span(f.plan, right).0)).fold(f64::INFINITY, f64::min);
        let hi = (feet.iter().map(|f| span(f.plan, right).1)).fold(f64::NEG_INFINITY, f64::max);
        // A back overhang moves the run's back edge past its wall (a free-standing bench).
        runs.push(Run {
            front,
            right,
            wall: wall + back_overhang,
            depth: wall - carcass + front_overhang + back_overhang,
            ends: [lo, hi],
            first: feet[0].cabinet.clone(),
        });
    }
    // Two runs facing each other are two worktops, unless a run across joins them (a U).
    for a in &runs {
        for b in &runs {
            let joined = runs.iter().any(|c| dot(c.front, a.front) == 0.0);
            check(
                dot(a.front, b.front) != -1.0 || joined,
                &format!(
                    "`{}` and `{}` face opposite ways: make one worktop per run, with different names, or choose Layout: Island or bench",
                    a.first, b.first
                ),
            )?;
        }
    }
    // Longest first: it passes through a butt joint, and is piece 1.
    runs.sort_by(|a, b| (b.ends[1] - b.ends[0]).total_cmp(&(a.ends[1] - a.ends[0])));
    // Each end: where it stops at the wall and at the front edge. A free end overhangs.
    let mut cuts: Vec<[(f64, f64); 2]> = (runs.iter())
        .map(|r| {
            let (l, r) = (r.ends[0] - left_overhang, r.ends[1] + right_overhang);
            [(l, l), (r, r)]
        })
        .collect();
    let mut turned = vec![[false; 2]; runs.len()];
    // Which end of run `a` turns into run `b`: the one nearest `b`'s wall, which must be at or
    // beyond it, with `b` facing back along `a`.
    let meet = |a: &Run, b: &Run| -> Result<usize, String> {
        let (wall, _) = a.across(b);
        let end = match (wall - a.ends[0]).abs() <= (wall - a.ends[1]).abs() {
            true => 0,
            false => 1,
        };
        let facing = dot(b.front, a.right);
        let ok = match end {
            0 => facing > 0.0 && wall <= a.ends[0] + TOLERANCE,
            _ => facing < 0.0 && wall >= a.ends[1] - TOLERANCE,
        };
        check(
            ok,
            &format!(
                "the runs of `{}` and `{}` do not meet in a corner: make one worktop per run, with different names, or choose Layout: Island or bench",
                a.first, b.first
            ),
        )?;
        Ok(end)
    };
    for i in 0..runs.len() {
        for j in i + 1..runs.len() {
            if dot(runs[i].front, runs[j].front) != 0.0 {
                continue;
            }
            let (a, b) = (&runs[i], &runs[j]);
            let (ea, eb) = (meet(a, b)?, meet(b, a)?);
            check(
                !turned[i][ea] && !turned[j][eb],
                &format!("`{}` turns two corners at one end", a.first),
            )?;
            (turned[i][ea], turned[j][eb]) = (true, true);
            let ((wall_b, front_b), (wall_a, front_a)) = (a.across(b), b.across(a));
            match joint {
                // Both to the walls, cut from the inner corner to the outer one.
                "mitre" => {
                    cuts[i][ea] = (wall_b, front_b);
                    cuts[j][eb] = (wall_a, front_a);
                }
                // The longer through to the other's wall, the other against its front edge.
                _ => {
                    cuts[i][ea] = (wall_b, wall_b);
                    cuts[j][eb] = (front_a, front_a);
                }
            }
        }
    }
    let pieces: Vec<Piece> = (runs.iter().zip(cuts))
        .map(|(run, [left, right_end])| Piece {
            right: run.right,
            back: run.back(),
            wall: run.wall,
            depth: run.depth,
            left,
            right_end,
        })
        .collect();
    for (piece, run) in pieces.iter().zip(&runs) {
        check(
            piece.right_end.0 - piece.left.0 > TOLERANCE
                && piece.right_end.1 - piece.left.1 > TOLERANCE,
            &format!("the worktop over `{}` has no length left", run.first),
        )?;
    }
    Ok((pieces, top.map(|t| t.0).unwrap_or_default()))
}

/// An island or bench top: the whole of it as one piece, the height of its underside, the
/// cabinets lower than that, the share of it no cabinet stands on, and the cabinets' edges on
/// it (along it from its left end, across it from its front edge), where a joint is carried.
pub struct Island {
    pub piece: Piece,
    pub top: f64,
    pub lower: Vec<String>,
    pub uncovered: f64,
    pub edges: [Vec<f64>; 2],
}

/// An island or bench (#295): one piece over the rectangle round all the selected cabinets
/// (as Mobile base frames them), whichever way each faces, its front the way the first one
/// faces, at the highest cabinet's top.
pub fn island(measure: &Value, cabinets: &[String], overhangs: [f64; 4]) -> Result<Island, String> {
    let [front_overhang, left_overhang, right_overhang, back_overhang] = overhangs;
    check(
        !cabinets.is_empty(),
        "select the cabinets for the worktop first",
    )?;
    let mut all: Vec<(Vec<Foot>, f64)> = vec![];
    for name in cabinets {
        all.push(feet(measure, name)?);
    }
    let front = all[0].0[0].front;
    let (right, back) = ([-front[1], front[0]], front.map(|v| -v));
    let (mut along, mut across) = (
        (f64::INFINITY, f64::NEG_INFINITY),
        (f64::INFINITY, f64::NEG_INFINITY),
    );
    let (mut covered, mut boxes) = (0.0, vec![]);
    for (feet, _) in &all {
        let mut own = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for foot in feet {
            let p = foot.plan;
            own = [
                own[0].min(p[0]),
                own[1].min(p[1]),
                own[2].max(p[2]),
                own[3].max(p[3]),
            ];
        }
        let (r, b) = (span(own, right), span(own, back));
        along = (along.0.min(r.0), along.1.max(r.1));
        across = (across.0.min(b.0), across.1.max(b.1));
        // its feet's area: a corner cabinet's two legs overlap in the corner
        let area = |p: Plan| (p[2] - p[0]).max(0.0) * (p[3] - p[1]).max(0.0);
        covered += feet.iter().map(|f| area(f.plan)).sum::<f64>();
        if let [a, b] = feet.as_slice() {
            let (a, b) = (a.plan, b.plan);
            covered -= area([
                a[0].max(b[0]),
                a[1].max(b[1]),
                a[2].min(b[2]),
                a[3].min(b[3]),
            ]);
        }
        boxes.push((r, b));
    }
    let area = (along.1 - along.0) * (across.1 - across.0);
    check(
        covered >= area / 2.0,
        "the picked cabinets cover less than half of the rectangle round them: pick only the cabinets under one top",
    )?;
    let top = all.iter().map(|a| a.1).fold(f64::NEG_INFINITY, f64::max);
    let lower = (cabinets.iter().zip(&all))
        .filter(|(_, a)| top - a.1 > TOLERANCE)
        .map(|(name, _)| name.clone())
        .collect();
    let (l, r) = (along.0 - left_overhang, along.1 + right_overhang);
    let piece = Piece {
        right,
        back,
        wall: across.1 + back_overhang,
        depth: across.1 - across.0 + front_overhang + back_overhang,
        left: (l, l),
        right_end: (r, r),
    };
    let (x0, y0) = (l, across.0 - front_overhang);
    let mut edges = [vec![], vec![]];
    for (r, b) in boxes {
        edges[0].extend([r.0 - x0, r.1 - x0]);
        edges[1].extend([b.0 - y0, b.1 - y0]);
    }
    Ok(Island {
        piece,
        top,
        lower,
        uncovered: round((1.0 - covered / area).max(0.0)),
        edges,
    })
}

/// Where to joint a length from `lo` to `hi` into pieces at most `max` long: from `lo`, the
/// furthest of `candidates` (cabinet edges, which carry the joint) from half `max` to `max` on and
/// outside every `forbidden` stretch; with none, at `lo + max`, pulled back out of a forbidden
/// stretch.
pub fn joints(
    lo: f64,
    hi: f64,
    max: f64,
    candidates: &[f64],
    forbidden: &[(f64, f64)],
) -> Result<Vec<f64>, String> {
    let blocked = |c: f64| forbidden.iter().find(|f| c > f.0 + 1e-6 && c < f.1 - 1e-6);
    let mut cuts = vec![];
    let mut at = lo;
    while hi - at > max + 1e-6 {
        // ponytail: an edge nearer than half the stock (a carcass front just past the front
        // overhang) would leave a strip; the stock's reach is taken then, so a top jointed round
        // an opening can end in a narrow last piece.
        let edge = (candidates.iter().copied())
            .filter(|&c| c >= at + max / 2.0 && c <= at + max + 1e-6 && blocked(c).is_none())
            .fold(f64::NAN, f64::max);
        let mut next = if edge.is_nan() { at + max } else { edge };
        while let Some(f) = blocked(next) {
            next = f.0;
        }
        check(
            next > at + TOLERANCE,
            "the cut-out or the tool's opening lies where the top must be jointed: move it, or use a bigger sheet or stock",
        )?;
        cuts.push(round(next));
        at = next;
    }
    Ok(cuts)
}

/// `whole` cut into pieces that fit `max` (along its length, across its depth), the joints on
/// the cabinets' `edges` where they can be and clear of `forbidden` rectangles on it (plus
/// `CLEAR`): front to back, then left to right.
// ponytail: the strips run along the piece's length, its front the first cabinet's; a top deeper
// than it is long is cut the short way.
pub fn split(
    whole: &Piece,
    edges: &[Vec<f64>; 2],
    max: [f64; 2],
    forbidden: &[[f64; 4]],
) -> Result<Vec<Piece>, String> {
    let stretches = |i: usize| -> Vec<(f64, f64)> {
        (forbidden.iter())
            .map(|r| (r[i] - CLEAR, r[i + 2] + CLEAR))
            .collect()
    };
    let bounds = |end: f64, cuts: Vec<f64>| -> Vec<(f64, f64)> {
        let all: Vec<f64> = [vec![0.0], cuts, vec![end]].concat();
        all.windows(2).map(|w| (w[0], w[1])).collect()
    };
    let xs = bounds(
        whole.length(),
        joints(0.0, whole.length(), max[0], &edges[0], &stretches(0))?,
    );
    let ys = bounds(
        whole.depth,
        joints(0.0, whole.depth, max[1], &edges[1], &stretches(1))?,
    );
    let (s, front) = (whole.start(), whole.wall - whole.depth);
    let mut pieces = vec![];
    for &(y0, y1) in &ys {
        for &(x0, x1) in &xs {
            pieces.push(Piece {
                wall: front + y1,
                depth: y1 - y0,
                left: (s + x0, s + x0),
                right_end: (s + x1, s + x1),
                ..whole.clone()
            });
        }
    }
    Ok(pieces)
}

/// The cabinet under a tool's opening and where its shelf goes.
struct Under {
    name: String,
    /// The tool shelf's rectangle on the piece, as `fits` takes it.
    shelf: [f64; 4],
    /// The top of its `Bottom` (its lowest point without one), and of the cabinet.
    floor: f64,
    top: f64,
    /// Whether the cabinet's sides stand across the piece's length (it faces the piece's end).
    across: bool,
}

/// The cabinet under a tool's opening on `piece` (a rectangle on it, as `fits` takes it): the
/// one of `cabinets` whose two sides, each square to the way it faces, stand either side of the
/// opening with its middle within their depth; the shelf between the sides' inner faces, from
/// the back's front face to the sides' front edge. Each cabinet by its own facing (#295), so
/// one back to back with the first, or turned across an island's end, is found too.
fn under(
    measure: &Value,
    cabinets: &[String],
    piece: &Piece,
    opening: [f64; 4],
) -> Result<Under, String> {
    let (s, y0) = (piece.start(), piece.wall - piece.depth);
    let (at, size) = piece.world_box(opening);
    let hole = [at[0], at[1], at[0] + size[0], at[1] + size[1]];
    let bbox = |name: String| {
        let all = measure["bodies"].as_array().into_iter().flatten();
        all.into_iter()
            .find(|b| b["name"] == name.as_str())
            .cloned()
    };
    for name in cabinets {
        let c = select::named(measure, name)?;
        let r = c.toward("right").0;
        let right: V = [r[0], r[1]];
        let back: V = [-right[1], right[0]];
        let (u0, u1) = span(hole, right);
        let (h0, h1) = span(hole, back);
        let middle = (h0 + h1) / 2.0;
        let [l, r] = c.sides.map(|side| (span(side, right), span(side, back)));
        let square = |(a, w): ((f64, f64), (f64, f64))| a.1 - a.0 < w.1 - w.0;
        let (left, right_side) = match l.0 .0 <= r.0 .0 {
            true => (l, r),
            false => (r, l),
        };
        let front = left.1 .0.max(right_side.1 .0);
        let behind = left.1 .1.min(right_side.1 .1);
        let fits = square(l) && square(r) && left.0 .1 <= u0 + 1e-6 && u1 <= right_side.0 .0 + 1e-6;
        if !fits || !(front..=behind).contains(&middle) {
            continue;
        }
        // A grooved back stands between the sides, an overlaid one behind them.
        let behind = match c.back == Plan::default() {
            true => behind,
            false => span(c.back, back).0.min(behind),
        };
        check(
            h1 <= behind + 1e-6,
            "the tool's opening reaches over the cabinet's back",
        )?;
        let floor = match bbox(format!("{name} Bottom")) {
            Some(b) => b["bbox"]["max"][2].as_f64().unwrap_or(c.min[2]),
            None => c.min[2],
        };
        // the shelf from the cabinet's axes back onto the piece
        let corners = [(left.0 .1, front), (right_side.0 .0, behind)]
            .map(|(a, b)| [a * right[0] + b * back[0], a * right[1] + b * back[1]]);
        let plan = [
            corners[0][0].min(corners[1][0]),
            corners[0][1].min(corners[1][1]),
            corners[0][0].max(corners[1][0]),
            corners[0][1].max(corners[1][1]),
        ];
        let (x, y) = (span(plan, piece.right), span(plan, piece.back));
        return Ok(Under {
            name: name.clone(),
            shelf: [x.0 - s, y.0 - y0, x.1 - s, y.1 - y0].map(round),
            floor,
            top: c.max[2],
            across: dot(right, piece.right).abs() < 0.5,
        });
    }
    Err("the tool's opening must lie between the sides of one cabinet".into())
}

/// The boards of `cabinet` that `space` (a world box: min, max) passes through and that may
/// be cut (`cuttable`: the top or the rails, which get the tool's opening too). Any
/// other body of the cabinet in it (a shelf, a divider, a door) is refused; its sides and back
/// may touch it.
fn crossing(
    measure: &Value,
    cabinet: &str,
    space: [[f64; 3]; 2],
    cuttable: &[&str],
) -> Result<Vec<String>, String> {
    let mut cut = vec![];
    for body in measure["bodies"].as_array().into_iter().flatten() {
        let name = body["name"].as_str().unwrap_or_default();
        if select::owner(measure, name) != Some(cabinet) {
            continue;
        }
        let at = |end: &str, i: usize| body["bbox"][end][i].as_f64().unwrap_or(f64::NAN);
        let inside = (0..3).all(|i| {
            at("min", i) < space[1][i] - TOLERANCE && at("max", i) > space[0][i] + TOLERANCE
        });
        let part = &name[cabinet.len() + 1..];
        if !inside || ["Side L", "Side R", "Back"].contains(&part) {
            continue;
        }
        check(
            cuttable.contains(&part),
            &format!("`{name}` is in the tool's way: make the cabinet without it"),
        )?;
        cut.push(name.to_string());
    }
    Ok(cut)
}

/// A world box (min, max) in the cabinet's own frame, where `placed` (`edit::placement`'s
/// matrix: three rows of a turn and a shift) puts it: corner and size, as `solid.box` takes
/// them. The cabinet's parent is taken to stand on the origin, as the worktop's does.
pub fn local(world: [[f64; 3]; 2], placed: &Value) -> ([f64; 3], [f64; 3]) {
    let m = |r: usize, c: usize| placed[r][c].as_f64().unwrap_or(0.0);
    // the turn is square, so its inverse is its transpose
    let back = |p: [f64; 3]| {
        let d = [p[0] - m(0, 3), p[1] - m(1, 3), p[2] - m(2, 3)];
        [0, 1, 2].map(|c| round((0..3).map(|r| m(r, c) * d[r]).sum()))
    };
    let (a, b) = (back(world[0]), back(world[1]));
    let lo = [0, 1, 2].map(|i| a[i].min(b[i]));
    (lo, [0, 1, 2].map(|i| round(a[i].max(b[i]) - lo[i])))
}

/// How many dog holes fit between `lo` and `hi`, their centres at least `margin` in, on the
/// grid and centred, and where the first one's centre is. None when not even one fits.
fn grid(lo: f64, hi: f64, margin: f64) -> Option<(usize, f64)> {
    let room = hi - lo - 2.0 * margin;
    if room < -1e-9 {
        return None;
    }
    let n = (room / GRID + 1e-9).floor() as usize + 1;
    Some((n, (lo + hi) / 2.0 - (n - 1) as f64 * GRID / 2.0))
}

/// The body name of piece `n` (from 0) of `count`: the name alone for one piece, else numbered.
fn body(name: &str, n: usize, count: usize) -> String {
    match count {
        1 => name.to_string(),
        _ => format!("{name} {}", n + 1),
    }
}

/// Whether `body` is a piece of the worktop `name`: the name, or the name and a number; or
/// one of its tool's parts.
pub fn piece_of(body: &str, name: &str) -> bool {
    let rest = body.strip_prefix(name);
    rest.is_some_and(|r| {
        r.is_empty()
            || [
                " Tool shelf",
                " Tool batten L",
                " Tool batten R",
                " Wing",
                " Wing Leg 1",
                " Wing Leg 2",
            ]
            .contains(&r)
            || r.strip_prefix(' ')
                .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
            || box_part(r, ' ')
    })
}

/// The file (`worktop/<prefix>.json`) holding the values a worktop was made with, for the
/// dialog hook to fill the dialog when a piece of it is picked.
pub fn file(name: &str) -> String {
    format!("worktop/{}.json", crate::kit::prefix(name))
}

/// Which of the worktops whose files are `files` the body `body` is a piece of (`piece_of`, by
/// the names' prefixes): the longest name first. None for any other body.
pub fn file_owner<'a>(body: &str, files: &[&'a str]) -> Option<&'a str> {
    let body = crate::kit::prefix(body);
    (files.iter())
        .filter(|f| {
            let name = f
                .strip_prefix("worktop/")
                .and_then(|f| f.strip_suffix(".json"));
            name.and_then(|w| body.strip_prefix(w)).is_some_and(|r| {
                r.is_empty()
                    || [
                        "_Tool_shelf",
                        "_Tool_batten_L",
                        "_Tool_batten_R",
                        "_Wing",
                        "_Wing_Leg_1",
                        "_Wing_Leg_2",
                    ]
                    .contains(&r)
                    || (r.strip_prefix('_'))
                        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                    || box_part(r, '_')
            })
        })
        .max_by_key(|f| f.len())
        .copied()
}

/// What a worktop's file keeps of its `params`: the dialog's fields (not the pick, or the `_`
/// values the run adds).
pub fn kept(params: &Value) -> Value {
    let mut kept = params.clone();
    if let Some(all) = kept.as_object_mut() {
        // the material, thickness and stock are the dialog's since #397
        all.retain(|k, _| !k.starts_with('_') && k != "selection");
    }
    kept
}

/// The boards of a worktop with a material of their own (#397): `measure` (`inspect.measure` of
/// its bodies) grouped by material, but the worktop's own (`made_of`, what it remembers), and
/// one not ours.
pub fn own_materials(measure: &Value, made_of: &str) -> Vec<(String, Vec<String>)> {
    let ours = |look: &str| crate::material::BOARDS.iter().any(|m| m.0 == look);
    let mut by: Vec<(String, Vec<String>)> = Vec::new();
    for b in measure["bodies"].as_array().into_iter().flatten() {
        let (Some(name), Some(look)) = (b["name"].as_str(), b["material"].as_str()) else {
            continue;
        };
        if look == made_of || !ours(look) {
            continue;
        }
        match by.iter_mut().find(|g| g.0 == look) {
            Some(g) => g.1.push(name.to_string()),
            None => by.push((look.to_string(), vec![name.to_string()])),
        }
    }
    by
}

/// The stock length and depth a worktop's saved values `kept` give, in mm (#397): none for one
/// saved before they were its dialog's.
pub fn stock(kept: &Value) -> Option<[f64; 2]> {
    let scale = if kept["units"] == "in" { 25.4 } else { 1.0 };
    let size = |key: &str| kept[key].as_f64().map(|v| round(v * scale));
    Some([size("stock_length")?, size("stock_depth")?])
}

/// The Worktop dialog's values for an existing worktop, from its file `kept`: each field's
/// default, and a hint on Name that it is that worktop being edited.
pub fn fields(kept: &Value) -> Value {
    let mut reply = json!({});
    for (key, value) in kept.as_object().into_iter().flatten() {
        reply[key] = json!({ "default": value });
    }
    let name = kept["name"].as_str().unwrap_or("Worktop");
    reply["name"]["hint"] = json!(format!("Editing {name}"));
    reply
}

/// The components of which `body` may be a piece, the longest name first: of "Worktop" and
/// "Worktop 2", the body "Worktop 2" is the second's own before it is the first's piece 2.
pub fn owners<'a>(body: &str, components: &[&'a str]) -> Vec<&'a str> {
    let mut found: Vec<&str> = (components.iter().copied())
        .filter(|c| piece_of(body, c))
        .collect();
    found.sort_by_key(|c| std::cmp::Reverse(c.len()));
    found
}

/// The most commands a worktop's run may send, as a cabinet's (`cabinet::build`): the run
/// itself takes the rest of the app's 256.
const LIMIT: usize = 230;
/// Openings (#380): none, front, back, sides, both (front and back), fs (front and sides), bs
/// (back and sides), all; the cabinet's `_openings` spells the last two out.
const OPENINGS: [&str; 8] = ["none", "front", "back", "sides", "both", "fs", "bs", "all"];
/// The least Opening margin, so a slot leaves every board it goes through whole round it.
const MARGIN: f64 = 5.0;

/// The boards round a tool's opening through a torsion box (#380).
const LININGS: [&str; 4] = ["front", "back", "L", "R"];

/// A torsion box's ribs one way (#380): the first one's centre from the frame board's outside
/// face, the pitch, and how many. From the frame board's centre inward, `spacing` apart, up to
/// half a pitch before the far frame board's centre. With dog holes, their rows' first centre
/// `holes`: the pitch a whole number of hole spacings and every rib midway between two rows,
/// so each hole is in an open cell.
fn ribs(len: f64, t: f64, spacing: f64, holes: Option<f64>) -> (f64, f64, u32) {
    let pitch = match holes {
        Some(_) => (spacing / GRID).round().max(1.0) * GRID,
        None => spacing,
    };
    let mut first = t / 2.0 + pitch;
    if let Some(h) = holes {
        let mid = h + GRID / 2.0;
        first = mid + ((first - mid) / GRID).round() * GRID;
    }
    let last = len - t / 2.0 - pitch / 2.0;
    let n = match first > last + 1e-9 {
        true => 0,
        false => ((last - first) / pitch + 1e-9).floor() as u32 + 1,
    };
    (round(first), round(pitch), n)
}

/// Whether two rectangles x0, y0, x1, y1 overlap.
fn overlaps(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] < b[2] - 1e-6 && b[0] < a[2] - 1e-6 && a[1] < b[3] - 1e-6 && b[1] < a[3] - 1e-6
}

/// Whether the rectangle `outer` holds `inner`.
fn contains(outer: [f64; 4], inner: [f64; 4]) -> bool {
    inner[0] >= outer[0] - 1e-6
        && inner[1] >= outer[1] - 1e-6
        && inner[2] <= outer[2] + 1e-6
        && inner[3] <= outer[3] + 1e-6
}

/// A point on the whole top (as `Piece::world` takes it) in the frame of the torsion box of the
/// piece at `on` there: centred on it, X along it, Y towards the wall.
fn in_box(on: [f64; 4], at: [f64; 2]) -> [f64; 2] {
    [
        round(at[0] - (on[0] + on[2]) / 2.0),
        round(at[1] - (on[1] + on[3]) / 2.0),
    ]
}

/// The centres of a torsion box's ribs along a piece `len` long making `n` compartments: evenly
/// spaced from the side's centre to the other side's; with dog holes from `holes` on the grid,
/// each moved to the nearest line midway between two rows, so each hole is in an open cell.
/// Refused when a cell is under three boards or two ribs share a gap.
fn along(len: f64, t: f64, n: u32, holes: Option<f64>) -> Result<Vec<f64>, String> {
    let pitch = (len - t) / n as f64;
    let mut at: Vec<f64> = (1..n).map(|k| t / 2.0 + pitch * k as f64).collect();
    if let Some(h) = holes {
        let mid = h + GRID / 2.0;
        for x in &mut at {
            *x = mid + ((*x - mid) / GRID).round() * GRID;
        }
    }
    check(
        at.windows(2).all(|w| w[1] - w[0] > 1e-6),
        &format!(
            "Compartments: two ribs would share a gap between dog holes; choose fewer than {n}"
        ),
    )?;
    let edges: Vec<f64> = [
        vec![t],
        at.iter().flat_map(|x| [x - t / 2.0, x + t / 2.0]).collect(),
        vec![len - t],
    ]
    .concat();
    check(
        edges.chunks(2).all(|c| c[1] - c[0] >= 3.0 * t - 1e-6),
        &format!(
            "Compartments: a cell would be under {}; choose fewer than {n}",
            mm(3.0 * t)
        ),
    )?;
    Ok(at.into_iter().map(round).collect())
}

/// A torsion box's ribs: the centres along (`along`), and across the first, the pitch and how
/// many (`ribs`).
#[derive(Clone)]
struct Layout {
    along: Vec<f64>,
    across: (f64, f64, u32),
}

/// A torsion box (#380): each piece a cabinet (`cabinet::build`) `height` high of boards `t`
/// thick (Panel thickness): its top and bottom the skins over the sides, a front board and a
/// frame back, the ribs front to back its dividers and the ribs across its cross dividers.
struct Torsion {
    t: f64,
    height: f64,
    /// how many compartments along; absent, a remembered Rib spacing along gives them per piece
    compartments: Option<u32>,
    spacing_along: f64,
    across: f64,
    openings: String,
    /// the slots' gap from the dividers and the inside top and bottom (`opening_margin`)
    margin: f64,
    /// the sheet the cut list lays out, less its trim (`_sheet`)
    sheet: [f64; 2],
    /// Woodwork settings as a new cabinet takes them, in mm (`_cabinet`, from `lib.rs`), and
    /// the design's parameters (`_params`), which a box made again keeps (`Kit`'s `_existing`)
    cabinet: Value,
    params: Value,
    /// how far a rib reaches into the board it ends at: the inside's dado depth, else 0
    dado: f64,
    /// the worktop's name's length, which a piece's box's cabinet adds to
    name_len: usize,
}

impl Torsion {
    fn read(kit: &Kit, p: &Value) -> Result<Torsion, String> {
        let material = p["material"].as_str().unwrap_or("Oak");
        check(
            crate::material::SHEETS.contains(&material),
            "a torsion box is made of sheet: choose Birch plywood, MDF or White melamine as Material",
        )?;
        let cabinet = p["_cabinet"].clone();
        let t = cabinet["thickness"].as_f64().unwrap_or(18.0);
        let height = round(kit.size(p, "box_height", 120.0)?);
        let least = 2.0 * t + 40.0;
        check(
            height >= least - 1e-6,
            &format!("Box height: at least {} for {} boards", mm(least), mm(t)),
        )?;
        let compartments = match p.get("compartments") {
            None | Some(Value::Null) => None,
            Some(v) => {
                let n = v.as_f64().filter(|n| *n >= 1.0 && n.fract() == 0.0);
                Some(n.ok_or("compartments must be a whole number, 1 or more")? as u32)
            }
        };
        // a top made with Rib spacing along (before Compartments): its count from it
        let spacing_along = round(kit.size(p, "rib_spacing_x", 384.0)?);
        let across = round(kit.size(p, "rib_spacing_y", 384.0)?);
        check(
            across >= 3.0 * t - 1e-6 && spacing_along >= 3.0 * t - 1e-6,
            &format!("Rib spacing across: at least {}", mm(3.0 * t)),
        )?;
        let margin = round(kit.size(p, "opening_margin", 20.0)?);
        let openings = p["openings"].as_str().unwrap_or("none");
        check(
            OPENINGS.contains(&openings),
            &format!("openings must be one of {}", OPENINGS.join(", ")),
        )?;
        check(
            p["wing"].as_str().is_none_or(|w| w == "none"),
            "a torsion box takes no side wing yet: choose Side wing None, or Solid",
        )?;
        check(
            cabinet["joints"] != "finger",
            "a torsion box takes no finger joints yet, where three boards meet in its frame's corners: choose another Joinery in Woodwork settings, or Solid",
        )?;
        let sheet = |i: usize| p["_sheet"][i].as_f64().unwrap_or([2420.0, 1200.0][i]);
        Ok(Torsion {
            t,
            height,
            compartments,
            spacing_along,
            across,
            openings: openings.to_string(),
            margin,
            sheet: [sheet(0), sheet(1)],
            dado: match cabinet["joints_inner"] == "dado" {
                true => cabinet["dado_depth"].as_f64().unwrap_or(6.0),
                false => 0.0,
            },
            cabinet,
            params: p["_params"].clone(),
            name_len: kit.name.len(),
        })
    }

    /// How many compartments the piece `len` long has: the field, else from a remembered Rib
    /// spacing along.
    fn count(&self, len: f64) -> u32 {
        let from = ((len - self.t) / self.spacing_along).round().max(1.0) as u32;
        self.compartments.unwrap_or(from)
    }

    /// The cabinet of the piece named `body`, with `n` compartments and the ribs across
    /// `across` apart (dog-hole rows from `rows`, along and across, on the piece): its
    /// commands, its boards and its ribs.
    fn cabinet(
        &self,
        piece: &Piece,
        body: &str,
        rows: Option<[f64; 2]>,
        (n, across): (u32, f64),
    ) -> Result<(Commands, Vec<String>, Layout), String> {
        let (l, d, t, [w, h]) = (piece.length(), piece.depth, self.t, self.sheet);
        check(
            (l <= w + 1e-6 && d <= h + 1e-6) || (l <= h + 1e-6 && d <= w + 1e-6),
            &format!(
                "a torsion box skin can't be bigger than the sheet ({} x {} mm) yet: make the top smaller, or Solid",
                round(w),
                round(h)
            ),
        )?;
        // the cabinet's most dividers (`cabinet::input`): more would be past a run anyway
        check(n <= 41, "too many parts for one run")?;
        let layout = Layout {
            along: along(l, t, n, rows.map(|r| r[0]))?,
            across: ribs(d, t, across, rows.map(|r| r[1])),
        };
        let (fy, py, ny) = layout.across;
        // the slots, at least 20 mm each way
        if self.openings != "none" {
            check(
                self.margin >= MARGIN - 1e-6,
                "Opening margin: at least 5 mm, or a slot would cut its boards through to their edges",
            )?;
            let high = self.height - 2.0 * t - 2.0 * self.margin;
            check(
                high >= 20.0 - 1e-6,
                "Opening margin: the slots would be under 20 mm high; make it smaller or Box height higher",
            )?;
            // each cell between ribs: the compartments along, the rows across
            let cells = |len: f64, at: &[f64]| {
                let edges = [
                    vec![t],
                    at.iter().flat_map(|x| [x - t / 2.0, x + t / 2.0]).collect(),
                    vec![len - t],
                ]
                .concat();
                edges
                    .chunks(2)
                    .all(|c| c[1] - c[0] - 2.0 * self.margin >= 20.0 - 1e-6)
            };
            let (fy, py, ny) = layout.across;
            let rows: Vec<f64> = (0..ny).map(|j| fy + py * j as f64).collect();
            let along = self.openings != "sides";
            let across = ["sides", "fs", "bs", "all"].contains(&self.openings.as_str());
            check(
                !along || cells(l, &layout.along),
                "Opening margin: the slots would be under 20 mm long; make it smaller or Compartments fewer",
            )?;
            check(
                !across || cells(d, &rows),
                "Opening margin: the side slots would be under 20 mm long; make it smaller or Rib spacing across wider",
            )?;
        }
        let name = format!("{body} box");
        let extra = name.len() - self.name_len;
        check(
            name.len() <= 40,
            &format!(
                "name: at most {} characters for a torsion box (its cabinet `{name}` adds `{}`)",
                40 - extra,
                &name[self.name_len..]
            ),
        )?;
        let prefix = format!("{}_", crate::kit::prefix(&name));
        let existing: serde_json::Map<String, Value> = (self.params.as_array().into_iter())
            .flatten()
            .filter_map(|q| {
                let key = q["name"].as_str()?.strip_prefix(&prefix)?;
                Some((key.to_string(), q["value"].clone()))
            })
            .collect();
        let mut c = self.cabinet.clone();
        let fields = json!({
            "name": name, "units": "mm", "width": round(l), "height": self.height,
            "depth": round(d), "dividers": n - 1, "doors": 0, "drawers": 0, "shelves": 0,
            "plinth": 0, "top": "full", "wall_mount": "none", "shelf_pins": false,
            "back": "frame", "back_thickness": t, "labels": false, "double_dividers": false,
            "_front": true, "_skins": true,
            "_openings": match self.openings.as_str() {
                "fs" => "front_sides",
                "bs" => "back_sides",
                other => other,
            },
            "_divider_at": layout.along, "_cross": [fy, py, ny], "_existing": existing,
            "_opening_margin": self.margin,
        });
        for (key, value) in fields.as_object().into_iter().flatten() {
            c[key] = value.clone();
        }
        let (commands, summary) = crate::cabinet::build(&c)?;
        let bodies = (summary["bodies"].as_array().into_iter().flatten())
            .filter_map(|b| b.as_str().map(String::from))
            .collect();
        Ok((commands, bodies, layout))
    }

    /// Too many commands for one run: the fewest changes, a compartment fewer and the ribs across
    /// a step wider at a time (a hole spacing with dog holes), whose boxes take at most
    /// `budget`, as the refusal.
    fn too_many(
        &self,
        pieces: &[Piece],
        names: &[String],
        rows: &[Option<[f64; 2]>],
        budget: usize,
    ) -> String {
        let step = if rows.iter().any(Option::is_some) {
            GRID
        } else {
            16.0
        };
        for k in 1..=100u32 {
            let across = self.across + step * k as f64;
            let count = |piece: &Piece| self.count(piece.length()).saturating_sub(k).max(1);
            let cost: Option<usize> = (pieces.iter().zip(names).enumerate())
                .map(|(i, (piece, body))| {
                    let at = rows.get(i).copied().flatten();
                    let built = self.cabinet(piece, body, at, (count(piece), across)).ok()?;
                    Some(built.0.len() + 3)
                })
                .sum();
            if cost.is_some_and(|c| c <= budget) {
                return format!(
                    "too many ribs for one run: Compartments {} and Rib spacing across {} fit",
                    count(&pieces[0]),
                    mm(across)
                );
            }
        }
        "too many ribs for one run: make the top smaller, or Solid".into()
    }

    /// The tool's opening through the box `body` of the piece at `on` (#380): its skins cut,
    /// the ribs cut a board round it, and a board on each side of it between the skins
    /// (`<body> Tool lining front`, ...), in the box's frame. Its linings' names.
    fn tool(
        &self,
        body: &str,
        on: [f64; 4],
        opening: [f64; 4],
        layout: Layout,
        kit: &Kit,
    ) -> Result<Vec<String>, String> {
        let (t, high) = (self.t, self.height);
        let (l, d) = (on[2] - on[0], on[3] - on[1]);
        // on the piece, from its front left corner
        let o = [
            opening[0] - on[0],
            opening[1] - on[1],
            opening[2] - on[0],
            opening[3] - on[1],
        ];
        let outer = [o[0] - t, o[1] - t, o[2] + t, o[3] + t];
        check(
            contains([t, t, l - t, d - t], outer),
            "the tool's opening must be a board clear of the torsion box's frame",
        )?;
        let at = |r: [f64; 4]| in_box([0.0, 0.0, l, d], [r[0], r[1]]);
        let cut = |what: &str, r: [f64; 4], z: f64, height: f64, targets: Vec<String>| {
            let lo = at(r);
            kit.push((
                "solid.box",
                json!({
                    "length": mm(r[2] - r[0]), "width": mm(r[3] - r[1]), "height": mm(height),
                    "corner": [mm(lo[0]), mm(lo[1]), mm(z)], "operation": "cut",
                    "targets": targets, "name": format!("{body} {what}"),
                }),
            ));
        };
        let skins = vec![format!("{body} Top"), format!("{body} Bottom")];
        cut("tool opening", o, 0.0, high, skins);
        // the ribs it crosses: dividers k at their centres, cross dividers j at fy + j py in
        // each compartment
        let (fy, py, ny) = layout.across;
        let nx = layout.along.len() as u32;
        let centre = |k: u32| layout.along[k as usize - 1];
        let mut ribs = Vec::new();
        for k in 1..=nx {
            if overlaps(outer, [centre(k) - t / 2.0, t, centre(k) + t / 2.0, d - t]) {
                ribs.push(format!("{body} Divider {k}"));
            }
        }
        for cell in 0..=nx {
            // a cross divider in dados reaches into the side or divider at each end
            let x0 = if cell == 0 { t } else { centre(cell) + t / 2.0 } - self.dado;
            let x1 = if cell == nx {
                l - t
            } else {
                centre(cell + 1) - t / 2.0
            } + self.dado;
            for j in 0..ny {
                let y = fy + py * j as f64;
                if overlaps(outer, [x0, y - t / 2.0, x1, y + t / 2.0]) {
                    ribs.push(format!("{body} Cross divider {}.{}", cell + 1, j + 1));
                }
            }
        }
        if !ribs.is_empty() {
            // the whole height: a rib in dados reaches into the skins
            cut("tool opening ribs", outer, 0.0, high, ribs);
        }
        let linings = [
            [outer[0], outer[1], outer[2], o[1]],
            [outer[0], o[3], outer[2], outer[3]],
            [outer[0], o[1], o[0], o[3]],
            [o[2], o[1], outer[2], o[3]],
        ];
        let mut names = Vec::new();
        for (side, r) in LININGS.iter().zip(linings) {
            let lining = format!("{body} Tool lining {side}");
            let lo = at(r);
            kit.push((
                "solid.box",
                json!({
                    "length": mm(r[2] - r[0]), "width": mm(r[3] - r[1]), "height": mm(high - 2.0 * t),
                    "corner": [mm(lo[0]), mm(lo[1]), mm(t)], "operation": "new",
                    "name": lining, "body_name": lining,
                }),
            ));
            names.push(lining);
        }
        Ok(names)
    }
}

/// Whether `rest`, what follows a worktop's name, is a board of a piece's torsion box (#380),
/// the cabinet `<piece> box`: ` box Top`, ` 2 box Side L`, ` box Divider 3`, ` box Cross
/// divider 2.1`, ` box Tool lining front`, ... `sep` is the space between words: `_` in a name
/// made a prefix (`kit::prefix`).
fn box_part(rest: &str, sep: char) -> bool {
    let word = |w: &str| w.replace(' ', &sep.to_string());
    let dot = if sep == ' ' { '.' } else { '_' };
    let digits = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    let part = |p: &str| {
        ["Top", "Bottom", "Side L", "Side R", "Front", "Back"]
            .iter()
            .any(|w| p == word(w))
            || p.strip_prefix(&word("Divider ")).is_some_and(digits)
            || (p.strip_prefix(&word("Cross divider ")))
                .and_then(|n| n.split_once(dot))
                .is_some_and(|(a, b)| digits(a) && digits(b))
            || (p.strip_prefix(&word("Tool lining ")))
                .is_some_and(|s| LININGS.iter().any(|l| s == word(l)))
    };
    let Some(rest) = rest.strip_prefix(sep) else {
        return false;
    };
    // the piece's number first, when there are several
    let rest = match rest.split_once(sep) {
        Some((n, after)) if digits(n) => after,
        _ => rest,
    };
    rest.strip_prefix(&word("box ")).is_some_and(part)
}

/// Whether `body` is a board of a worktop's torsion box (#380), whatever the worktop's name:
/// it stands square, turned only by quarter turns, so the cut list measures it by its box.
pub fn box_board(body: &str) -> bool {
    body.match_indices(" box ")
        .any(|(i, _)| box_part(&body[i..], ' '))
}

/// The worktop's commands, made in its own component that stays on the origin, and its
/// summary. `cabinets` are the cabinets under it, `measure` is `inspect.measure`'s reply.
pub fn build(p: &Value, cabinets: &[String], measure: &Value) -> Result<(Commands, Value), String> {
    let mut p = p.clone();
    if p.get("name").is_none() {
        p["name"] = json!("Worktop");
    }
    let kit = Kit::new(&p)?;
    let name = kit.name.clone();
    // Body names are the data model: a cabinet must not take a piece for one of its parts.
    // (its own torsion box's boards, #380, read as a cabinet's: not another's)
    let own = |c: &&str| piece_of(&format!("{c} Side L"), &name);
    if let Some(cabinet) = owner(measure, &format!("{name} 1")).filter(|c| !own(c)) {
        return Err(format!(
            "name: `{name}` would read as a part of the cabinet `{cabinet}`; choose another"
        ));
    }
    let size = |key: &str, default: f64| -> Result<f64, String> {
        let v = kit.size(&p, key, default)?;
        check(v >= 0.0, &format!("`{key}` must not be negative"))?;
        Ok(v)
    };
    let choice = |key: &str, default: &'static str, all: &[&str]| -> Result<String, String> {
        let v = p[key].as_str().unwrap_or(default);
        check(
            all.contains(&v),
            &format!("{key} must be one of {}", all.join(", ")),
        )?;
        Ok(v.to_string())
    };
    let thickness = size("thickness", 38.0)?;
    check(thickness > 0.0, "thickness must be more than 0")?;
    // A torsion box (#380): a cabinet a piece, `box_height` high, instead of a solid top.
    let boxed = match choice("construction", "solid", &["solid", "torsion"])?.as_str() {
        "torsion" => Some(Torsion::read(&kit, &p)?),
        _ => None,
    };
    let thickness = boxed.as_ref().map_or(thickness, |b| b.height);
    let joint = choice("joint", "butt", &["butt", "mitre"])?;
    let overhangs = [
        size("front_overhang", 40.0)?,
        size("left_overhang", 0.0)?,
        size("right_overhang", 0.0)?,
        size("back_overhang", 0.0)?,
    ];
    let layout = choice("layout", "runs", &["runs", "island"])?;
    let (mut lower, mut uncovered, mut whole) = (vec![], 0.0, None);
    // An island's joints keep clear of the cut-out (its ledge too) and the tool's opening.
    let mut openings = vec![];
    if p["cutout"].as_str().is_some_and(|c| c != "none") {
        let (l, w) = (size("cutout_length", 500.0)?, size("cutout_width", 400.0)?);
        let (cx, cy) = (size("cutout_x", 600.0)?, size("cutout_y", 300.0)?);
        let ledge = match p["cutout"] == "rebated" {
            true => size("rebate_width", 10.0)?,
            false => 0.0,
        };
        let (l, w) = (l / 2.0 + ledge, w / 2.0 + ledge);
        openings.push([cx - l, cy - w, cx + l, cy + w]);
    }
    if p["tool"] == "benchtop" {
        let gap = size("tool_clearance", 3.0)?;
        let (w, d) = (
            size("tool_width", 640.0)? / 2.0 + gap,
            size("tool_depth", 540.0)? / 2.0 + gap,
        );
        let (tx, ty) = (size("tool_x", 600.0)?, size("tool_y", 300.0)?);
        openings.push([tx - w, ty - d, tx + w, ty + d]);
    }
    let (pieces, top) = match layout.as_str() {
        "island" => {
            let found = island(measure, cabinets, overhangs)?;
            (lower, uncovered) = (found.lower, found.uncovered);
            // Worktop stock is bought so deep and so long; a sheet material comes in sheets.
            let max = match crate::material::SHEETS
                .contains(&p["material"].as_str().unwrap_or("Oak"))
            {
                true => {
                    let sheet = |i: usize| p["_sheet"][i].as_f64().unwrap_or([2420.0, 1200.0][i]);
                    [sheet(0), sheet(1)]
                }
                false => [size("stock_length", 3000.0)?, size("stock_depth", 610.0)?],
            };
            check(
                max[0] > 0.0 && max[1] > 0.0,
                "the worktop stock's length and depth must be more than 0",
            )?;
            whole = Some(found.piece.clone());
            (
                split(&found.piece, &found.edges, max, &openings)?,
                found.top,
            )
        }
        _ => plan(measure, cabinets, &joint, overhangs)?,
    };
    let count = pieces.len();
    let names: Vec<String> = (0..count).map(|n| body(&name, n, count)).collect();
    for (piece, body) in pieces.iter().zip(&names).filter(|_| boxed.is_none()) {
        if piece.square() {
            let (at, size) = piece.world_box([0.0, 0.0, piece.length(), piece.depth]);
            kit.push((
                "solid.box",
                json!({
                    "length": mm(size[0]), "width": mm(size[1]), "height": mm(thickness),
                    "corner": [mm(at[0]), mm(at[1]), mm(top)], "operation": "new",
                    "name": body, "body_name": body,
                }),
            ));
            continue;
        }
        let sketch = format!("{body} outline");
        kit.push((
            "sketch.create",
            json!({"plane": {"origin": [mm(0.0), mm(0.0), mm(top)], "x_dir": [1, 0, 0], "y_dir": [0, 1, 0]},
                   "name": sketch}),
        ));
        kit.push((
            "sketch.line",
            json!({"points": piece.outline_with_units(), "closed": true}),
        ));
        kit.push(("sketch.finish", json!({})));
        kit.push((
            "solid.extrude",
            json!({
                "sketch": sketch, "distance": mm(thickness), "operation": "new",
                "name": body, "body_name": body,
            }),
        ));
    }
    // Dog holes, the cut-out, the tool and the wing go on the first piece, the longest; on an
    // island on the whole top, measured from its front left corner, through every piece.
    let island_top = whole.is_some();
    let first = whole.as_ref().unwrap_or(&pieces[0]);
    let (target, targets) = match island_top {
        true => (&name, names.clone()),
        false => (&names[0], vec![names[0].clone()]),
    };
    // the pieces dog holes go into, with where each lies on `first`
    let holed: Vec<(&String, [f64; 4])> = match island_top {
        true => (pieces.iter().zip(&names))
            .map(|(piece, body)| {
                let (x, y) = (
                    piece.start() - first.start(),
                    piece.wall - piece.depth - (first.wall - first.depth),
                );
                (body, [x, y, x + piece.length(), y + piece.depth])
            })
            .collect(),
        false => vec![(&names[0], [0.0, 0.0, first.length(), first.depth])],
    };
    let up = |v: V| json!([v[0], v[1], 0]);
    let mut holes = 0;
    let dogs = choice("dog_holes", "none", &["none", "all", "zone"])?;
    let too_small = format!("there is no room for a dog hole on `{target}` ({EDGE} mm from its edges, in the zone if given)");
    // the grid on `first`: how many along and the first's centre, the same across
    let mut grid_at = None;
    if dogs != "none" {
        let (x, y) = first.whole();
        let (area, margin) = match dogs.as_str() {
            "all" => ([x, 0.0, y, first.depth], EDGE + DOG / 2.0),
            _ => {
                let (zx, zy) = (size("zone_x", 100.0)?, size("zone_y", 100.0)?);
                let zone = [
                    zx,
                    zy,
                    zx + size("zone_length", 800.0)?,
                    zy + size("zone_width", 400.0)?,
                ];
                check(
                    first.fits(zone),
                    &format!("the dog hole zone does not fit on `{target}`"),
                )?;
                // on a torsion box, inside its frame: every hole into a cell (#380)
                let t = boxed.as_ref().map_or(0.0, |b| b.t);
                check(
                    zx >= t && zy >= t && zone[2] <= first.length() - t && zone[3] <= first.depth - t,
                    &format!("the dog hole zone must be inside the torsion box's frame, {} from the edges", mm(t)),
                )?;
                (zone, DOG / 2.0)
            }
        };
        let (nx, x0) = grid(area[0], area[2], margin).ok_or(&too_small)?;
        let (ny, y0) = grid(area[1], area[3], margin).ok_or(&too_small)?;
        grid_at = Some((nx, x0, ny, y0));
    }
    // A torsion box a piece, its ribs between the dog holes' rows; the parts are its boards.
    let mut parts = names.clone();
    let mut message = Vec::new();
    // each box's rib layout, and where each piece's dog-hole rows start (`Torsion::cabinet`)
    let (mut layouts, mut rows) = (Vec::new(), Vec::new());
    let mut box_cost = 0;
    // each box's move into place, last: what is made in a component after it moved is not
    let mut moves = Vec::new();
    if let Some(boxed) = &boxed {
        parts.clear();
        let mut built = Vec::new();
        for (i, (piece, body)) in pieces.iter().zip(&names).enumerate() {
            check(
                piece.square(),
                "a torsion box needs square ends: choose Corner joint Butt",
            )?;
            // where the dog holes' first row is on this piece, along and across
            let offset = match island_top {
                true => holed.iter().find(|h| h.0 == body).map(|h| [h.1[0], h.1[1]]),
                false => (i == 0).then_some([0.0, 0.0]),
            };
            let at = (grid_at.zip(offset)).map(|((_, x0, _, y0), [dx, dy])| [x0 - dx, y0 - dy]);
            rows.push(at);
            let asked = (boxed.count(piece.length()), boxed.across);
            let (commands, bodies, layout) = match boxed.cabinet(piece, body, at, asked) {
                Ok(b) => b,
                Err(e) if e.starts_with("too many parts") => {
                    return Err(boxed.too_many(&pieces, &names, &rows, LIMIT));
                }
                Err(e) => return Err(e),
            };
            let made = layout.across.1;
            let note = format!(
                "Rib spacing across {} rounded to {} to clear the dog holes",
                mm(boxed.across),
                mm(made)
            );
            if (boxed.across - made).abs() > 1e-6 && !message.contains(&note) {
                message.push(note);
            }
            box_cost += commands.len() + 3;
            layouts.push((body.clone(), layout));
            built.push((commands, bodies));
        }
        for ((commands, bodies), (piece, body)) in built.into_iter().zip(pieces.iter().zip(&names))
        {
            // the cabinet stands centred on its component's origin: turned and moved where
            // the solid piece would be, its top where that piece's top would be, once it is
            // made with its holes and cuts
            let mid = piece.world(piece.length() / 2.0, piece.depth / 2.0);
            let (r, b) = (piece.right, piece.back);
            let matrix = json!([
                [r[0], b[0], 0, mm(mid[0])],
                [r[1], b[1], 0, mm(mid[1])],
                [0, 0, 1, mm(top)],
            ]);
            let made = format!("{body} box");
            kit.push(("component.create", json!({"name": made, "grounded": false})));
            commands.into_iter().for_each(|c| kit.push(c));
            kit.push(("component.activate", json!({"component": name})));
            moves.push((
                "occurrence.move",
                json!({"_component": made, "matrix": matrix}),
            ));
            parts.extend(bodies);
        }
    }
    // In a torsion box, `body`'s box made active, and back to the worktop's component.
    let into_box = |body: &str| {
        kit.push((
            "component.activate",
            json!({"component": format!("{body} box")}),
        ));
    };
    let back_out = || kit.push(("component.activate", json!({"component": name})));
    if let Some((nx, x0, ny, y0)) = grid_at {
        // One grid over the whole top; each piece gets the holes clear of its joints (a
        // dog hole's margin from an edge that is not the top's), as one cylinder and a
        // pattern of it, so a big top stays within the command limit.
        let m = EDGE + DOG / 2.0;
        let (lx, ly) = (first.length(), first.depth);
        for &(body, r) in &holed {
            let inner = |v: f64, end: f64| v > 1e-6 && v < end - 1e-6;
            let range = |lo: f64, hi: f64, end: f64, start: f64, n: usize| {
                let lo = if inner(lo, end) { lo + m } else { lo };
                let hi = if inner(hi, end) { hi - m } else { hi };
                let a = ((lo - start) / GRID - 1e-9).ceil().max(0.0) as usize;
                let b = ((hi - start) / GRID + 1e-9).floor();
                let b = if b < 0.0 {
                    None
                } else {
                    Some((b as usize).min(n - 1))
                };
                b.filter(|&b| b >= a).map(|b| (a, b - a + 1))
            };
            let (Some((ix, cx)), Some((iy, cy))) =
                (range(r[0], r[2], lx, x0, nx), range(r[1], r[3], ly, y0, ny))
            else {
                continue;
            };
            let label = match holed.len() {
                1 => name.clone(),
                _ => body.clone(),
            };
            let hole = format!("{label} dog hole");
            let (x, y) = (x0 + ix as f64 * GRID, y0 + iy as f64 * GRID);
            // a torsion box's through its top skin, in its own component's frame
            let (base, height, hole_targets, dirs) = match &boxed {
                Some(b) => {
                    into_box(body);
                    let ([lx, ly], z) = (in_box(r, [x, y]), b.height - b.t);
                    let base = json!([mm(lx), mm(ly), mm(z)]);
                    (
                        base,
                        b.t,
                        vec![format!("{body} box Top")],
                        [json!([1, 0, 0]), json!([0, 1, 0])],
                    )
                }
                None => {
                    let at = first.world(x, y);
                    let base = json!([mm(at[0]), mm(at[1]), mm(top)]);
                    (
                        base,
                        thickness,
                        vec![body.clone()],
                        [up(first.right), up(first.back)],
                    )
                }
            };
            kit.push((
                "solid.cylinder",
                json!({
                    "diameter": mm(DOG), "height": mm(height), "base": base,
                    "axis": "Z", "operation": "cut", "targets": hole_targets, "name": hole,
                }),
            ));
            let rows: Vec<(&Value, usize)> = [(&dirs[0], cx), (&dirs[1], cy)]
                .into_iter()
                .filter(|row| row.1 > 1)
                .collect();
            if !rows.is_empty() {
                let mut args = json!({
                    "features": [hole], "name": format!("{label} dog holes"),
                    "dir1": rows[0].0, "count1": rows[0].1, "spacing1": mm(GRID),
                });
                if let Some(&(dir, n)) = rows.get(1) {
                    args["dir2"] = dir.clone();
                    args["count2"] = json!(n);
                    args["spacing2"] = json!(mm(GRID));
                }
                kit.push(("solid.pattern.rectangular", args));
            }
            if boxed.is_some() {
                back_out();
            }
            holes += cx * cy;
        }
        check(holes > 0, &too_small)?;
    }
    let cutout = choice("cutout", "none", &["none", "plain", "rebated"])?;
    if cutout != "none" {
        let (l, w) = (size("cutout_length", 500.0)?, size("cutout_width", 400.0)?);
        check(
            l > 0.0 && w > 0.0,
            "the cut-out's length and width must be more than 0",
        )?;
        let (cx, cy) = (size("cutout_x", 600.0)?, size("cutout_y", 300.0)?);
        let opening = [cx - l / 2.0, cy - w / 2.0, cx + l / 2.0, cy + w / 2.0];
        let mut outer = opening;
        // a torsion box's top skin only (#380), in each box it falls on
        let skin = boxed.as_ref().map_or(thickness, |b| b.t);
        let cut = |key: &str, r: [f64; 4], z: f64, height: f64| {
            if boxed.is_some() {
                for &(body, on) in holed.iter().filter(|h| overlaps(r, h.1)) {
                    into_box(body);
                    let lo = in_box(on, [r[0], r[1]]);
                    kit.push((
                        "solid.box",
                        json!({
                            "length": mm(r[2] - r[0]), "width": mm(r[3] - r[1]), "height": mm(height),
                            "corner": [mm(lo[0]), mm(lo[1]), mm(z - top)], "operation": "cut",
                            "targets": [format!("{body} box Top")], "name": format!("{name} {key}"),
                        }),
                    ));
                    back_out();
                }
                return;
            }
            let (at, size) = first.world_box(r);
            kit.push((
                "solid.box",
                json!({
                    "length": mm(size[0]), "width": mm(size[1]), "height": mm(height),
                    "corner": [mm(at[0]), mm(at[1]), mm(z)], "operation": "cut", "targets": targets,
                    "name": format!("{name} {key}"),
                }),
            ));
        };
        if cutout == "rebated" {
            let (rw, rd) = (size("rebate_width", 10.0)?, size("rebate_depth", 10.0)?);
            check(
                rw > 0.0 && rd > 0.0 && rd < skin,
                "the rebate must be wider than 0 and less deep than the worktop is thick",
            )?;
            outer = [
                opening[0] - rw,
                opening[1] - rw,
                opening[2] + rw,
                opening[3] + rw,
            ];
            cut("rebate", outer, top + thickness - rd, rd);
        }
        check(
            first.fits(outer),
            &format!("the cut-out does not fit on `{target}`"),
        )?;
        cut("cut-out", opening, top + thickness - skin, skin);
    }
    // A side wing (#172): the first piece carried on past its left or right end, as deep and
    // as thick, for long stock beside a tool, on two legs at its free end down to the floor
    // the cabinets stand on.
    // Fold-down: no legs; the wing is a sub-component hinged on the end's lower edge, down on
    // brackets that are not modelled.
    let side = choice("wing", "none", &["none", "left", "right"])?;
    let fold = choice("wing_support", "legs", &["legs", "fold"])? == "fold";
    if side != "none" {
        let long = size("wing_length", 600.0)?;
        check(
            fold || long >= LEG_IN + LEG,
            "wing length must be at least 70 mm, so both legs stand under the wing",
        )?;
        check(long > 0.0, "wing length must be more than 0")?;
        check(
            !island_top || pieces.iter().all(|piece| (piece.depth - first.depth).abs() < 1e-6),
            "a side wing needs an island top of one piece front to back: choose deeper stock or a sheet material",
        )?;
        let square = match side.as_str() {
            "left" => (first.left.0 - first.left.1).abs() < 1e-6,
            _ => (first.right_end.0 - first.right_end.1).abs() < 1e-6,
        };
        check(
            square,
            &format!("a side wing needs a square end: `{target}`'s {side} end is mitred"),
        )?;
        let (x0, x1) = match side.as_str() {
            "left" => (-long, 0.0),
            _ => (first.length(), first.length() + long),
        };
        let wing = format!("{name} Wing");
        let (at, size) = first.world_box([x0, 0.0, x1, first.depth]);
        if fold {
            kit.push(("component.create", json!({"name": wing, "grounded": false})));
        }
        kit.push((
            "solid.box",
            json!({
                "length": mm(size[0]), "width": mm(size[1]), "height": mm(thickness),
                "corner": [mm(at[0]), mm(at[1]), mm(top)], "operation": "new",
                "name": wing, "body_name": wing,
            }),
        ));
        if fold {
            // The hinge line: along the end's lower edge, pointing so that opening turns the
            // wing down (towards the wall on the right end, away from it on the left).
            // The point is a plain mm number: a joint's point is the one place the app takes
            // without a unit (the rule's exception); it is made again with the worktop.
            let (end, sign) = if side == "left" {
                (0.0, -1.0)
            } else {
                (first.length(), 1.0)
            };
            let hinge = first.world(end, 0.0);
            let axis = [first.back[0] * sign, first.back[1] * sign, 0.0].map(|v| v.round() as i32);
            let occurrence = format!("{wing}:1");
            let joint = format!("{wing} hinge");
            kit.push(("component.activate", json!({"component": name})));
            kit.push((
                "joint.as_built",
                json!({
                    "type": "revolute", "a": format!("{name}:1"), "b": occurrence, "name": joint,
                    "at": {"occurrence": occurrence, "point": [hinge[0], hinge[1], top], "z": axis},
                }),
            ));
            kit.push(("joint.limits", json!({"joint": joint, "min": 0, "max": 90})));
        } else {
            // its legs, 40 mm square, 30 mm in from the free end and the front and back edges
            let floor = (measure["bodies"].as_array().into_iter().flatten())
                .filter(|b| {
                    owner(measure, b["name"].as_str().unwrap_or(""))
                        .is_some_and(|c| cabinets.iter().any(|n| n == c))
                })
                .filter_map(|b| b["bbox"]["min"][2].as_f64())
                .fold(f64::INFINITY, f64::min);
            let floor = if floor.is_finite() { floor } else { 0.0 };
            let x = if side == "left" {
                x0 + LEG_IN
            } else {
                x1 - LEG_IN - LEG
            };
            for (n, y) in [LEG_IN, first.depth - LEG_IN - LEG].into_iter().enumerate() {
                let leg = format!("{wing} Leg {}", n + 1);
                let (at, size) = first.world_box([x, y, x + LEG, y + LEG]);
                kit.push((
                    "solid.box",
                    json!({
                        "length": mm(size[0]), "width": mm(size[1]), "height": mm(top - floor),
                        "corner": [mm(at[0]), mm(at[1]), mm(floor)], "operation": "new",
                        "name": leg, "body_name": leg,
                    }),
                ));
                parts.push(leg);
            }
        }
        parts.push(wing);
    }
    let mut tool = Value::Null;
    if choice("tool", "none", &["none", "benchtop"])? == "benchtop" {
        let (w, d, h) = (
            size("tool_width", 640.0)?,
            size("tool_depth", 540.0)?,
            size("tool_height", 300.0)?,
        );
        check(
            w > 0.0 && d > 0.0 && h > 0.0,
            "the tool's width, depth and height must be more than 0",
        )?;
        let (tx, ty, gap) = (
            size("tool_x", 600.0)?,
            size("tool_y", 300.0)?,
            size("tool_clearance", 3.0)?,
        );
        let (bx, by) = (size("bolt_x", 0.0)?, size("bolt_y", 0.0)?);
        let (w, d) = (w / 2.0 + gap, d / 2.0 + gap);
        let opening = [tx - w, ty - d, tx + w, ty + d];
        check(
            first.fits(opening),
            &format!("the tool's opening does not fit on `{target}`"),
        )?;
        let below = under(measure, cabinets, first, opening)?;
        let (cabinet, shelf, floor) = (below.name.clone(), below.shelf, below.floor);
        let surface = top + thickness;
        let shelf_top = surface - h;
        check(
            shelf_top <= top + 1e-6,
            "tool height: the tool is shorter than the worktop is thick, so the shelf would be above the worktop's underside",
        )?;
        // Under an island a lower cabinet may carry the tool on its own top (#295).
        check(
            shelf_top <= below.top + TOLERANCE,
            &format!(
                "tool height: the tool stands above `{cabinet}`'s top: make `{cabinet}` {} higher, or Tool height {}",
                mm(shelf_top - below.top),
                mm(surface - below.top)
            ),
        )?;
        let on_top = below.top < top - TOLERANCE && shelf_top >= below.top - TOLERANCE;
        // standing on the cabinet needs its top panel under it; rails leave the middle open
        let has_top = (measure["bodies"].as_array().into_iter().flatten())
            .any(|b| b["name"] == format!("{cabinet} Top").as_str());
        check(
            !on_top || has_top,
            &format!("tool height: `{cabinet}` has no top panel to stand the tool on: make it with a full top, or choose a Tool height that puts the tool on a shelf"),
        )?;
        check(
            shelf_top - BOARD - BATTEN[1] >= floor - 1e-6,
            &format!("tool height: the tool is taller than `{cabinet}` is deep inside, so the shelf would be below the cabinet's bottom"),
        )?;
        // The tool's space, from its shelf up to the worktop: the cabinet's top and rails get
        // the opening too, anything else of the cabinet there is in the way.
        let (at, size) = first.world_box(opening);
        let space = [
            [at[0], at[1], shelf_top],
            [at[0] + size[0], at[1] + size[1], top],
        ];
        let cut = crossing(
            measure,
            &cabinet,
            space,
            &["Top", "Rail front", "Rail back"],
        )?;
        // and nothing where the shelf and its battens go
        let (at, size) = first.world_box(shelf);
        let under = [
            [at[0], at[1], shelf_top - BOARD - BATTEN[1]],
            [at[0] + size[0], at[1] + size[1], shelf_top],
        ];
        if !on_top {
            crossing(measure, &cabinet, under, &[])?;
        }
        let piece = |key: &str, r: [f64; 4], z: f64, height: f64, operation: &str| {
            let (at, size) = first.world_box(r);
            let body = format!("{name} {key}");
            let mut args = json!({
                "length": mm(size[0]), "width": mm(size[1]), "height": mm(height),
                "corner": [mm(at[0]), mm(at[1]), mm(z)], "operation": operation, "name": body,
            });
            match operation {
                "cut" => args["targets"] = json!(targets),
                _ => args["body_name"] = json!(body),
            }
            kit.push(("solid.box", args));
            body
        };
        match &boxed {
            // through a torsion box, lined with boards (#380)
            Some(b) => {
                let (body, on) = (holed.iter())
                    .find(|h| contains(h.1, opening))
                    .ok_or("the tool's opening must lie on one piece")?;
                let layout = (layouts.iter())
                    .find(|l| l.0 == **body)
                    .map(|l| l.1.clone())
                    .ok_or("the tool's opening must lie on a piece with a torsion box")?;
                into_box(body);
                let linings = b.tool(&format!("{body} box"), *on, opening, layout, &kit)?;
                back_out();
                parts.extend(linings);
            }
            None => {
                piece("tool opening", opening, top, thickness, "cut");
            }
        }
        // the battens against the cabinet's sides, whichever way they stand on the piece
        let (l, r) = match below.across {
            false => (
                [shelf[0], shelf[1], shelf[0] + BATTEN[0], shelf[3]],
                [shelf[2] - BATTEN[0], shelf[1], shelf[2], shelf[3]],
            ),
            true => (
                [shelf[0], shelf[1], shelf[2], shelf[1] + BATTEN[0]],
                [shelf[0], shelf[3] - BATTEN[0], shelf[2], shelf[3]],
            ),
        };
        let low = shelf_top - BOARD - BATTEN[1];
        let bodies = match on_top {
            true => vec![],
            false => vec![
                piece("Tool shelf", shelf, shelf_top - BOARD, BOARD, "new"),
                piece("Tool batten L", l, low, BATTEN[1], "new"),
                piece("Tool batten R", r, low, BATTEN[1], "new"),
            ],
        };
        // Bolt holes for the tool's feet (#172): a rectangle of them round the tool's middle,
        // `bolt_x` apart across and `bolt_y` front to back (0 and 0: none; one 0: a pair).
        let mut centres: Vec<(f64, f64)> = Vec::new();
        if bx > 0.0 || by > 0.0 {
            for x in [tx - bx / 2.0, tx + bx / 2.0] {
                for y in [ty - by / 2.0, ty + by / 2.0] {
                    if !centres.contains(&(x, y)) {
                        centres.push((x, y));
                    }
                }
            }
        }
        check(
            !on_top || centres.is_empty(),
            &format!("bolt spacing: the tool stands on `{cabinet}`'s top, with no shelf to bolt it to: set both to 0"),
        )?;
        let r = BOLT_D / 2.0;
        for (n, &(x, y)) in centres.iter().enumerate() {
            check(
                x - r >= shelf[0] && x + r <= shelf[2] && y - r >= shelf[1] && y + r <= shelf[3],
                "bolt spacing: the tool's bolt holes would be off its shelf",
            )?;
            let at = first.world(x, y);
            kit.push((
                "solid.cylinder",
                json!({
                    "diameter": mm(BOLT_D), "height": mm(BOARD),
                    "base": [mm(at[0]), mm(at[1]), mm(shelf_top - BOARD)], "axis": "Z",
                    "operation": "cut", "targets": [&bodies[0]],
                    "name": format!("{name} Tool bolt hole {}", n + 1),
                }),
            ));
        }
        parts.extend(bodies.iter().cloned());
        tool = json!({
            "cabinet": cabinet, "shelf_z": round(shelf_top), "bodies": bodies,
            "bolt_holes": centres.len(),
            "cut": {"targets": cut, "min": space[0], "max": space[1]},
        });
    }
    let (commands, _) = kit.finish(moves, [0.0; 3]);
    if let Some(b) = &boxed {
        // the run's own commands come on top (`LIMIT`)
        let other = commands.len() - box_cost;
        if commands.len() > LIMIT {
            let budget = LIMIT.saturating_sub(other);
            return Err(b.too_many(&pieces, &names, &rows, budget));
        }
    }
    let mut summary = json!({
        "name": name,
        "bodies": parts,
        "pieces": (pieces.iter().zip(&names))
            .map(|(piece, body)| json!({"name": body, "length": round(piece.length()), "depth": round(piece.depth)}))
            .collect::<Vec<_>>(),
        "thickness": thickness,
        "joint": joint,
        "layout": layout,
        "dog_holes": holes,
        "cabinets": cabinets,
    });
    if !tool.is_null() {
        summary["tool"] = tool;
    }
    if boxed.is_some() {
        summary["construction"] = json!("torsion");
        summary["ribs"] = (layouts.iter())
            .map(|(body, l)| json!({"box": body, "along": l.along, "across": l.across}))
            .collect();
    }
    if !message.is_empty() {
        summary["message"] = json!(message.join("; "));
    }
    // An island bridges a lower cabinet and gaps: said, not refused.
    if !lower.is_empty() {
        summary["not_under_top"] = json!(lower);
    }
    if uncovered > 0.0 {
        summary["uncovered"] = json!(uncovered);
    }
    Ok((commands, summary))
}

#[cfg(test)]
mod tests;
