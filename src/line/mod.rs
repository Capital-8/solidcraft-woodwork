//! Place: Along a line (#147). A picked sketch line, model edge or wall face (its bottom edge) as
//! a level segment along X or Y, which side the cabinet's front faces, and where on it the
//! cabinet stands. Plain geometry: `lib.rs` reads the line (`sketch.inspect`, `model.edges`,
//! `model.faces`) and moves the cabinet.

use crate::kit::check;
use serde_json::Value;

/// A level line along X or Y, in world mm, and the way a cabinet's front faces from it.
#[derive(Debug, PartialEq)]
pub struct Line {
    pub a: [f64; 3],
    pub b: [f64; 3],
    /// Unit, level, square to the line: away from the wall (a body's face), or for a sketch
    /// line toward the middle of the sketch's other points.
    pub front: [f64; 2],
    /// A sketch line's driving length dimension: its parameter's name.
    pub dimension: Option<String>,
}

fn point(v: &Value) -> Option<[f64; 3]> {
    let p = v.as_array()?;
    Some([
        p.first()?.as_f64()?,
        p.get(1)?.as_f64()?,
        p.get(2)?.as_f64()?,
    ])
}

/// Level and along X or Y (quarter turns only: `select`, Place and the worktop read world
/// boxes), with `front` made square to it: `toward` picks its side, else -Y or -X.
fn level(a: [f64; 3], b: [f64; 3], toward: Option<[f64; 2]>) -> Result<Line, String> {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    check(len > 1.0, "the line is shorter than 1 mm")?;
    check(
        d[2].abs() < 1e-6 * len.max(1.0),
        "the line must be level (a floor line or a wall's bottom edge)",
    )?;
    let along_x = d[1].abs() < 1e-6 * len;
    if !along_x && d[0].abs() >= 1e-6 * len {
        let degrees = d[1].atan2(d[0]).to_degrees();
        return Err(format!(
            "the line must run along X or Y (quarter turns only); this one is at {degrees:.1} degrees"
        ));
    }
    let mut front = if along_x { [0.0, -1.0] } else { [-1.0, 0.0] };
    if let Some(t) = toward {
        if t[0] * front[0] + t[1] * front[1] < 0.0 {
            front = [-front[0], -front[1]];
        }
    }
    Ok(Line {
        a,
        b,
        front,
        dimension: None,
    })
}

/// A sketch line from `sketch.inspect`'s reply, by curve id ("l1"). It faces the middle of the
/// sketch's other points (the room it is drawn in); its driving length dimension, if it has one,
/// is `dimension`.
pub fn from_sketch(sketch: &Value, curve: &str) -> Result<Line, String> {
    let (a, b, dimension, others) = sketch_line(sketch, curve)?;
    let toward = (!others.is_empty()).then(|| {
        let n = others.len() as f64;
        let c = others
            .iter()
            .fold([0.0, 0.0], |s, p| [s[0] + p[0] / n, s[1] + p[1] / n]);
        [c[0] - (a[0] + b[0]) / 2.0, c[1] - (a[1] + b[1]) / 2.0]
    });
    let mut found = level(a, b, toward.filter(|t| t[0].abs() + t[1].abs() > 1e-6))?;
    found.dimension = dimension;
    Ok(found)
}

/// Height from line: a sketch line's length (any way it runs) and its driving dimension.
pub fn sketch_length(sketch: &Value, curve: &str) -> Result<(f64, Option<String>), String> {
    let (a, b, dimension, _) = sketch_line(sketch, curve)?;
    Ok((span(a, b), dimension))
}

/// The box of a body's edges (`model.edges`): its least and greatest corner.
fn bounds(edges: &Value) -> Option<([f64; 3], [f64; 3])> {
    let ends = (edges["edges"].as_array()?.iter())
        .flat_map(|e| [point(&e["start"]), point(&e["end"])])
        .flatten();
    ends.fold(None, |b, p| {
        let (lo, hi) = b.unwrap_or((p, p));
        Some((
            std::array::from_fn(|i| lo[i].min(p[i])),
            std::array::from_fn(|i| hi[i].max(p[i])),
        ))
    })
}

/// A straight edge's ends and the axis it runs along, when it runs along one.
fn axis_of(e: &Value) -> Option<([f64; 3], [f64; 3], usize)> {
    let (a, b) = point(&e["start"]).zip(point(&e["end"]))?;
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len = span(a, b);
    let axis = (0..3).find(|&i| d[i].abs() > 0.999 * len && len > 1e-6)?;
    Some((a, b, axis))
}

/// Where the edge `index` is on its body, kept with the pick so it is found again when the body
/// is built again, made bigger or moved (#325): the axis it runs along and its middle as fractions
/// of the body's box (a board is a box, so an edge is on two of its sides).
pub fn relative(edges: &Value, index: u64) -> Option<Value> {
    let all = edges["edges"].as_array()?;
    let (a, b, axis) = axis_of(all.iter().find(|e| e["index"].as_u64() == Some(index))?)?;
    let (lo, hi) = bounds(edges)?;
    let at: Vec<f64> = (0..3)
        .map(|i| match hi[i] - lo[i] {
            s if s < 1e-9 => 0.5,
            s => (((a[i] + b[i]) / 2.0 - lo[i]) / s * 1e6).round() / 1e6,
        })
        .collect();
    Some(serde_json::json!({"axis": axis, "at": at}))
}

/// The edge a `relative` place names in the body's box now: along the same axis, on the same
/// sides (within 1 mm), nearest the place along it. None when no edge is there.
fn by_box(edges: &Value, place: &Value) -> Option<u64> {
    let axis = place["axis"].as_u64()? as usize;
    let at = point(&place["at"])?;
    let (lo, hi) = bounds(edges)?;
    let p: [f64; 3] = std::array::from_fn(|i| lo[i] + at[i] * (hi[i] - lo[i]));
    let fit = |e: &Value| {
        let (a, b, along) = axis_of(e).filter(|f| f.2 == axis)?;
        let across = (0..3).filter(|&i| i != along).map(|i| (a[i] - p[i]).abs());
        let across = across.fold(0.0, f64::max);
        let (s, t) = (a[along].min(b[along]), a[along].max(b[along]));
        let off = (s - p[along]).max(p[along] - t).max(0.0);
        (across < 1.0).then_some((off, across, e["index"].as_u64()?))
    };
    let all = edges["edges"].as_array()?.iter();
    let best = all
        .filter_map(fit)
        .min_by(|x, y| x.0.total_cmp(&y.0).then(x.1.total_cmp(&y.1)))?;
    Some(best.2)
}

/// The index of a picked edge in `model.edges` now. A cabinet built again renumbers its edges,
/// so the index alone finds another one. By its place on the body (`box`, from `relative`),
/// else (picked before #325) by its picked `point`: the edge through it seen from above,
/// nearest in height (the body may have gone up onto a base since), the one at its index on a
/// tie (with `level`, a floor line's, level ones only), else the index. With a `box` and no edge there, none (`u64::MAX`): the caller leaves the
/// cabinet where it stands.
// ponytail: a pre-#325 pick on a body moved sideways falls back to the index.
pub fn edge_index(edges: &Value, pick: &Value, level: bool) -> u64 {
    if pick["box"].is_object() {
        return by_box(edges, &pick["box"]).unwrap_or(u64::MAX);
    }
    let index = pick["index"].as_u64().unwrap_or(u64::MAX);
    let Some(p) = point(&pick["point"]) else {
        return index;
    };
    // (how far from above, how far in height) from the point to an edge
    let off = |e: &Value| {
        let (a, b) = point(&e["start"]).zip(point(&e["end"]))?;
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let t = match dx * dx + dy * dy {
            l if l < 1e-12 => 0.0,
            l => (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l).clamp(0.0, 1.0),
        };
        // a floor line: level edges only, not the upright one at its end (the body went up)
        if level && (b[2] - a[2]).abs() > 1e-6 {
            return None;
        }
        let flat = (a[0] + t * dx - p[0]).hypot(a[1] + t * dy - p[1]);
        let (lo, hi) = (a[2].min(b[2]), a[2].max(b[2]));
        let up = (lo - p[2]).max(p[2] - hi).max(0.0);
        (flat < 0.5).then_some(up)
    };
    let all = edges["edges"].as_array().into_iter().flatten();
    let near = all
        .filter_map(|e| Some((off(e)?, e["index"].as_u64()?)))
        .min_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then((a.1 != index).cmp(&(b.1 != index)))
        });
    near.map_or(index, |(_, i)| i)
}
/// A model edge's length, by index (`model.edges` of its body).
pub fn edge_length(edges: &Value, index: u64) -> Result<f64, String> {
    let all = edges["edges"].as_array().cloned().unwrap_or_default();
    let edge = all.iter().find(|e| e["index"].as_u64() == Some(index));
    let edge = edge.ok_or("the picked edge is not on its body any more")?;
    edge["length"]
        .as_f64()
        .ok_or("the picked edge has no length".into())
}

fn span(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt()
}

/// A sketch line's ends in world mm, its driving length dimension's parameter, and the world
/// places of the sketch's other points.
#[allow(clippy::type_complexity)]
fn sketch_line(
    sketch: &Value,
    curve: &str,
) -> Result<([f64; 3], [f64; 3], Option<String>, Vec<[f64; 3]>), String> {
    let curves = sketch["curves"].as_array().cloned().unwrap_or_default();
    let line = curves.iter().find(|c| c["id"] == curve);
    let line = line.ok_or(format!("the sketch has no curve `{curve}`"))?;
    check(line["type"] == "line", "pick a straight line")?;
    let points = sketch["points"].as_array().cloned().unwrap_or_default();
    let at = |id: &Value| {
        let p = points.iter().find(|p| p["id"] == *id)?;
        point(&p["world"])
    };
    let (a, b) = at(&line["start"])
        .zip(at(&line["end"]))
        .ok_or("the line's ends are not in the sketch")?;
    let others: Vec<[f64; 3]> = (points.iter())
        .filter(|p| p["id"] != "origin" && p["id"] != line["start"] && p["id"] != line["end"])
        .filter_map(|p| point(&p["world"]))
        .collect();
    let index = curves.iter().position(|c| c["id"] == curve);
    let constraints = sketch["constraints"].as_array().into_iter().flatten();
    let dimension = (constraints)
        .filter(|c| c["type"] == "length" && c["driven"] != true)
        .find(|c| c["l"].as_u64().map(|l| l as usize) == index)
        .and_then(|c| c["param"].as_str())
        .map(String::from);
    Ok((a, b, dimension, others))
}

/// The front of a body's flat face: its normal, when it is upright.
fn upright(faces: &Value, name: &str) -> Option<[f64; 2]> {
    let all = faces["faces"].as_array()?;
    let n = all.iter().find(|f| f["name"] == name)?["plane_normal"]
        .as_array()?
        .clone();
    let n = [
        n.first()?.as_f64()?,
        n.get(1)?.as_f64()?,
        n.get(2)?.as_f64()?,
    ];
    (n[2].abs() < 1e-6).then_some([n[0], n[1]])
}

/// A model edge by index (`model.edges` and `model.faces` of its body): the front is away from
/// the upright face it bounds.
pub fn from_edge(edges: &Value, faces: &Value, index: u64) -> Result<Line, String> {
    let all = edges["edges"].as_array().cloned().unwrap_or_default();
    let edge = all.iter().find(|e| e["index"].as_u64() == Some(index));
    let edge = edge.ok_or("the picked edge is not on its body any more")?;
    let ends = point(&edge["start"]).zip(point(&edge["end"]));
    let (a, b) = ends.ok_or("pick a straight edge")?;
    let length = edge["length"].as_f64().unwrap_or(0.0);
    let span = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
    check(
        (span - length).abs() < 1e-3 * length.max(1.0),
        "pick a straight edge",
    )?;
    let names = edge["name"].as_str().unwrap_or_default();
    let toward = names.split('|').find_map(|n| upright(faces, n));
    level(a, b, toward)
}

/// A wall face's bottom edge, by the face's index: the edge index (`from_edge` faces it away from
/// the face).
pub fn face_bottom(edges: &Value, faces: &Value, index: u64) -> Result<u64, String> {
    let all = faces["faces"].as_array().cloned().unwrap_or_default();
    let face = all.iter().find(|f| f["index"].as_u64() == Some(index));
    let name = face
        .and_then(|f| f["name"].as_str())
        .ok_or("the picked face is not on its body any more")?;
    check(
        upright(faces, name).is_some(),
        "pick an upright flat face, such as a wall's side",
    )?;
    let bounds = |e: &&Value| {
        e["name"]
            .as_str()
            .is_some_and(|n| n.split('|').any(|f| f == name))
    };
    let z = |e: &Value| {
        point(&e["start"])
            .zip(point(&e["end"]))
            .map(|(a, b)| (a[2] + b[2]) / 2.0)
    };
    let edges_of = edges["edges"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(bounds);
    let bottom = edges_of.min_by(|p, q| {
        z(p).unwrap_or(f64::MAX)
            .total_cmp(&z(q).unwrap_or(f64::MAX))
    });
    let bottom = bottom.ok_or("the face has no edges")?;
    Ok(bottom["index"].as_u64().unwrap_or(u64::MAX))
}

/// The front, flipped if asked.
pub fn facing(line: &Line, flip: bool) -> [f64; 2] {
    if flip {
        [-line.front[0], -line.front[1]]
    } else {
        line.front
    }
}

/// Along the cabinet's width (its right, seen from the front): the front turned a quarter.
fn right(front: [f64; 2]) -> [f64; 2] {
    [-front[1], front[0]]
}

/// The line's ends along `right`, the left one first.
fn ends(line: &Line, right: [f64; 2]) -> (f64, f64) {
    let along = |p: [f64; 3]| p[0] * right[0] + p[1] * right[1];
    let (s, e) = (along(line.a), along(line.b));
    (s.min(e), s.max(e))
}

pub fn length(line: &Line) -> f64 {
    ((line.b[0] - line.a[0]).powi(2) + (line.b[1] - line.a[1]).powi(2)).sqrt()
}

/// Width from line: the line less the offset (at the middle, less it at each end).
pub fn width(line: &Line, start: &str, offset: f64) -> f64 {
    match start {
        "middle" => length(line) - 2.0 * offset.abs(),
        _ => length(line) - offset,
    }
}

/// Where the cabinet's origin goes and its turn about Z in degrees: its back on the line, its
/// front facing `front`, its left side `offset` from the left end (or its right side from the
/// right end; or its middle `offset` right of the line's middle). `width` and `depth` are its
/// box's, in mm.
pub fn place(
    line: &Line,
    front: [f64; 2],
    start: &str,
    offset: f64,
    width: f64,
    depth: f64,
) -> ([f64; 3], i32) {
    let r = right(front);
    let (left, right_end) = ends(line, r);
    let along = match start {
        "right" => right_end - offset - width / 2.0,
        "middle" => (left + right_end) / 2.0 + offset,
        _ => left + offset + width / 2.0,
    };
    // the line's own place across it, from either end
    let across = line.a[0] * front[0] + line.a[1] * front[1] + depth / 2.0;
    let x = along * r[0] + across * front[0];
    let y = along * r[1] + across * front[1];
    let degrees = match (front[0].round() as i32, front[1].round() as i32) {
        (1, 0) => 90,
        (0, 1) => 180,
        (-1, 0) => -90,
        _ => 0,
    };
    ([x, y, line.a[2]], degrees)
}

/// `place` as `occurrence.move`'s translation, with the box's `size` (width and depth as
/// expressions, `Kit`'s `centre`) in it: the side at `start` stays where it is and the back on
/// the line when the cabinet's parameters change (at the middle it grows to both sides).
pub fn translate(
    line: &Line,
    front: [f64; 2],
    start: &str,
    offset: f64,
    size: [&str; 2],
) -> ([String; 3], i32) {
    let (base, degrees) = place(line, front, start, offset, 0.0, 0.0);
    let r = right(front);
    let grows = match start {
        "right" => -1.0,
        "middle" => 0.0,
        _ => 1.0,
    };
    let mm = |v: f64| format!("{} mm", (v * 1e6).round() / 1e6);
    let axis = |i: usize| {
        let mut e = mm(base[i]);
        for (c, s) in [(grows * r[i], size[0]), (front[i], size[1])] {
            if c.abs() > 0.5 {
                e += &format!(" {} ({s})/2", if c > 0.0 { "+" } else { "-" });
            }
        }
        e
    };
    ([axis(0), axis(1), mm(base[2])], degrees)
}

/// A free parameter name for a sketch line's dimension: `<Sketch>_<curve>`, then `_2`, ...
pub fn dimension_name(sketch: &str, curve: &str, design: &Value) -> String {
    let stem = format!("{}_{curve}", crate::kit::prefix(sketch));
    let all = design["params"].as_array().cloned().unwrap_or_default();
    let taken = |n: &str| all.iter().any(|p| p["name"] == n);
    (1..)
        .map(|i| {
            if i == 1 {
                stem.clone()
            } else {
                format!("{stem}_{i}")
            }
        })
        .find(|n| !taken(n))
        .unwrap_or(stem)
}

/// Whether a parameter name is one the app gave (`d1`, `d12`): unnamed.
pub fn unnamed(param: &str) -> bool {
    param
        .strip_prefix('d')
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// The Line field's pick from what is selected when the Cabinet dialog opens (#212): a sketch
/// line, or a model edge that is no cabinet's (a board's edge is Place Auto against that board).
/// The dialog's `selection` field when it holds something (it takes bodies, faces and edges),
/// else the design's selection, `document.inspect`'s with the body names in `design`.
pub fn from_selection(values: &Value, design: &Value) -> Option<Value> {
    let field = values["selection"].as_array().filter(|s| !s.is_empty());
    let item = field.or(design["selection"].as_array())?.first()?;
    match item["type"].as_str()? {
        "sketch_curve" | "external_sketch_curve" => Some(serde_json::json!({
            "type": "external_sketch_curve", "sketch": item["sketch"].as_u64()?, "id": item["id"].as_str()?,
        })),
        "edge" if crate::select::owner(design, item["body"].as_str()?).is_none() => {
            Some(item.clone())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
