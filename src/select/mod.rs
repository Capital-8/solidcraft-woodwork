//! The cabinet the user has selected: any of its panels, or a face or edge of one.

use serde_json::{json, Value};

pub struct Cabinet {
    pub name: String,
    /// World box around the two sides, mm. Doors and an overlaid back stand outside it.
    pub min: [f64; 3],
    pub max: [f64; 3],
    /// Side L, Side R and the back, seen from above: x0, y0, x1, y1. A cabinet without a
    /// back has an empty one.
    pub sides: [Plan; 2],
    pub back: Plan,
}

/// A box seen from above: x0, y0, x1, y1 in mm.
pub type Plan = [f64; 4];
type Dir = [f64; 2];

fn centre(b: Plan) -> Dir {
    [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
}

/// The direction a panel is thin in, pointing away from `from`.
fn away(panel: Plan, from: Dir) -> Dir {
    let (c, along_x) = (centre(panel), panel[2] - panel[0] > panel[3] - panel[1]);
    match along_x {
        true => [0.0, (c[1] - from[1]).signum()],
        false => [(c[0] - from[0]).signum(), 0.0],
    }
}

/// How far a box reaches in a direction.
fn reach(b: Plan, dir: Dir) -> f64 {
    let dot = |x: f64, y: f64| x * dir[0] + y * dir[1];
    dot(b[0], b[1]).max(dot(b[2], b[3]))
}

impl Cabinet {
    /// Takes the end panel or filler on the `place` side (right or left) into that side's
    /// plan, so that a cabinet placed there stands beyond it. Whether there was one.
    // ponytail: the panel stays a thin board seen from above; a filler wider than the
    // cabinet is deep would read as facing the other way.
    pub fn with_panel(&mut self, measure: &Value, place: &str) -> bool {
        let (n, letter) = if place == "left" { (0, "L") } else { (1, "R") };
        let (end, filler) = (
            format!("{} End panel {letter}", self.name),
            format!("{} Filler {letter}", self.name),
        );
        let bodies = measure["bodies"].as_array().into_iter().flatten();
        let mut found = false;
        for body in bodies {
            let name = body["name"].as_str().unwrap_or_default();
            if name == end || name == filler || name == format!("{filler} return") {
                let at = |end: &str, i: usize| body["bbox"][end][i].as_f64().unwrap_or(0.0);
                let s = &mut self.sides[n];
                *s = [
                    s[0].min(at("min", 0)),
                    s[1].min(at("min", 1)),
                    s[2].max(at("max", 0)),
                    s[3].max(at("max", 1)),
                ];
                found = true;
            }
        }
        found
    }

    /// The way from this cabinet to one placed against it (`place`: right, left or above), in
    /// the world, and which of this cabinet's sizes lies that way: half of it is how far its
    /// middle is from that side. A corner cabinet's return ends in one of its two sides, the
    /// one that faces the way its back is thin.
    pub fn toward(&self, place: &str) -> ([f64; 3], &'static str) {
        let [l, r] = self.sides;
        let (out_l, out_r) = (away(l, centre(r)), away(r, centre(l)));
        let out = match place {
            "right" => out_r,
            "left" => out_l,
            _ => return ([0.0, 0.0, 1.0], "height"),
        };
        let corner = out_l[0] * out_r[0] + out_l[1] * out_r[1] == 0.0;
        let whole = [self.min[0], self.min[1], self.max[0], self.max[1]];
        let thin = away(self.back, centre(whole));
        let along_return = corner && out[0] * thin[0] + out[1] * thin[1] != 0.0;
        let size = if along_return { "return" } else { "width" };
        ([out[0], out[1], 0.0], size)
    }

    /// Where a new cabinet of `width` x `depth` goes against this one, and its turn in
    /// degrees: the middle of its footprint in mm, standing on this one's floor or top.
    ///
    /// Right is against Side R and left against Side L, whichever way those face, with the
    /// backs flush. So a cabinet continues a corner cabinet's return turned a quarter, and a
    /// run that is turned carries on turned, corner cabinets included. Above keeps this
    /// cabinet's turn, left sides and backs flush.
    // ponytail: quarter turns only, read from the bounding boxes of the two sides and the back.
    pub fn seat(&self, place: &str, width: f64, depth: f64) -> ([f64; 3], i32) {
        let [l, r] = self.sides;
        let whole = [self.min[0], self.min[1], self.max[0], self.max[1]];
        let (out_l, out_r) = (away(l, centre(r)), away(r, centre(l)));
        // The new cabinet's own X, what it stands against, and which way it goes from it.
        let (x, against, step) = match place {
            "right" => (out_r, r, 1.0),
            "left" => (out_l.map(|v| -v), l, -1.0),
            // a corner cabinet's sides stand square to each other: go by its back
            _ if out_l[0] * out_r[0] + out_l[1] * out_r[1] == 0.0 => {
                let y = away(self.back, centre(whole));
                ([y[1], -y[0]], whole, 0.0)
            }
            _ => (out_r, whole, 0.0),
        };
        let y = [-x[1], x[0]]; // towards the back
        let along = match step == 0.0 {
            true => -reach(against, x.map(|v| -v)) + width / 2.0,
            false => step * (reach(against, x.map(|v| v * step)) + width / 2.0),
        };
        let across = reach(against, y) - depth / 2.0;
        let z = if place == "above" {
            self.max[2]
        } else {
            self.min[2]
        };
        let at = [
            x[0] * along + y[0] * across,
            x[1] * along + y[1] * across,
            z,
        ];
        (at, x[1].atan2(x[0]).to_degrees().round() as i32)
    }
}

pub fn names(measure: &Value) -> impl Iterator<Item = &str> {
    measure["bodies"]
        .as_array()
        .into_iter()
        .flatten()
        // `document.inspect` with `bodies: "names"` gives plain names
        .filter_map(|b| b.as_str().or(b["name"].as_str()))
}

/// The Cabinets panel's rows (SolidCraft 0.53): one per cabinet (its `Side L`), by name, with
/// its kind, outside sizes from its parameters (mm; none when one is missing), its Side L's
/// material and its fronts. `measure` is `inspect.measure`'s reply (names only is enough), `sides`
/// the measure of the Side L bodies, `params` `document.inspect`'s `params`.
pub fn rows(measure: &Value, sides: &Value, params: &Value) -> Vec<Value> {
    let param = |name: &str| {
        let all = params.as_array().into_iter().flatten();
        all.into_iter()
            .find(|p| p["name"] == name)
            .map(|p| p["value"].clone())
    };
    let mut cabinets: Vec<&str> = names(measure)
        .filter_map(|name| name.strip_suffix(" Side L"))
        .collect();
    cabinets.sort();
    let all: Vec<&str> = names(measure).collect();
    (cabinets.into_iter())
        .map(|cabinet| {
            let prefix = crate::kit::prefix(cabinet);
            let size = |key: &str| param(&format!("{prefix}_{key}")).unwrap_or(Value::Null);
            let kind = match param(&format!("{prefix}_return")) {
                Some(_) => "corner",
                None => "box",
            };
            // its own bodies only: `A Drawer 1 Drawer 1 Front` is cabinet `A Drawer 1`'s
            let parts: Vec<&str> = (all.iter())
                .filter(|n| owner(measure, n) == Some(cabinet))
                .filter_map(|n| n.strip_prefix(cabinet))
                .collect();
            let side = format!("{cabinet} Side L");
            let material = (sides["bodies"].as_array().into_iter().flatten())
                .find(|b| b["name"] == side.as_str())
                .map_or(Value::Null, |b| b["material"].clone());
            // `Door`, `Door L`, `Door 3`, `Door return`; not a shaker door's `Door rail top`
            let doors = (parts.iter().filter_map(|rest| rest.strip_prefix(" Door")))
                .filter(|rest| match rest.strip_prefix(' ') {
                    None => rest.is_empty(),
                    Some(r) => ["L", "R", "return"].contains(&r) || r.parse::<u32>().is_ok(),
                })
                .count();
            let drawers = (parts.iter())
                .filter(|rest| rest.starts_with(" Drawer ") && rest.ends_with(" Front"))
                .count();
            let count = |n: usize, what: &str| match n {
                0 => None,
                1 => Some(format!("1 {what}")),
                n => Some(format!("{n} {what}s")),
            };
            let fronts: Vec<String> = [count(doors, "door"), count(drawers, "drawer")]
                .into_iter()
                .flatten()
                .collect();
            let fronts = match fronts.is_empty() {
                true => "open".to_string(),
                false => fronts.join(", "),
            };
            json!({"id": cabinet, "name": cabinet, "kind": kind, "width": size("width"),
                   "height": size("height"), "depth": size("depth"), "material": material,
                   "fronts": fronts})
        })
        .collect()
}

/// The cabinet a body belongs to. Every cabinet has a body called "<name> Side L"; of the
/// names that fit, the longest wins, so "Base 2 Door"
/// is in "Base 2", not in "Base".
pub fn owner<'a>(measure: &'a Value, body: &str) -> Option<&'a str> {
    names(measure)
        .filter_map(|name| name.strip_suffix(" Side L"))
        .filter(|cabinet| body.starts_with(&format!("{cabinet} ")))
        .max_by_key(|cabinet| cabinet.len())
}

/// What Cabinet's Mode Auto does with the picked boards: a door, front, shelf, divider or
/// drawer part of a cabinet edits it; a side, top, bottom or back (what Match selected and Place
/// use), or nothing, makes a new cabinet. One function for the dialog hook and the run, so the
/// two never disagree. `names` is `inspect.measure`'s or `document.inspect`'s reply with body
/// names.
#[derive(Debug, PartialEq)]
pub enum Auto<'a> {
    New,
    Beside(&'a str),
    Edit(&'a str, &'static str),
}

pub fn auto<'a>(names: &'a Value, picked: &[String]) -> Auto<'a> {
    let Some((body, cabinet)) = picked.first().and_then(|b| Some((b, owner(names, b)?))) else {
        return Auto::New;
    };
    let part = &body[cabinet.len() + 1..];
    let what = match part.split(' ').next().unwrap_or_default() {
        "Side" | "Top" | "Bottom" | "Back" => return Auto::Beside(cabinet),
        "Door" => "a door",
        "Drawer" if part.ends_with("Front") => "a drawer front",
        "Drawer" => "a drawer",
        "Shelf" => "a shelf",
        "Divider" => "a divider",
        _ => "a part",
    };
    Auto::Edit(cabinet, what)
}

impl Auto<'_> {
    /// What Mode's hint says Auto does.
    pub fn hint(&self) -> String {
        match self {
            Auto::New => "Auto: a new cabinet".into(),
            Auto::Beside(c) => format!("Auto: a new cabinet next to {c}"),
            Auto::Edit(c, what) => format!("Auto: editing {c} ({what} is picked)"),
        }
    }
}

/// The cabinets of the picked `bodies`, once each in the order picked, and the bodies that are
/// no cabinet's (a hardware model's definition, a worktop, ...). `cabinets` are the cabinets'
/// name prefixes (`kit::prefix`): from their `Side L` boards in the run, from our files' names in
/// Apply settings' dialog hook, so both resolve alike. A board is the cabinet's whose prefix is
/// the longest its own starts with (`Base 2 Door` is `Base 2`'s, not `Base`'s), named as the
/// board begins; a hinge or slide model's copy (`HW hinge (A:1/A Door:1/HW hinge:2)`) the first
/// name on its path. With `by_name` (the hook, whose list misses cabinets made before they had a
/// file, pre-0.5.0), a board none of them owns is the cabinet named before its board word
/// (`Base 1 Side L`, `Base 1 Door 2`: `BOARD_WORDS`).
pub fn cabinets_of(
    cabinets: &[String],
    bodies: &[String],
    by_name: bool,
) -> (Vec<String>, Vec<String>) {
    let (mut found, mut skipped) = (Vec::new(), Vec::new());
    for body in bodies {
        let model = (body.strip_prefix("HW "))
            .and_then(|b| b.split_once('(')?.1.split_once(':'))
            .map(|(cabinet, _)| cabinet.to_string());
        let own = crate::kit::prefix(body);
        let board = (cabinets.iter())
            .filter(|c| {
                own.strip_prefix(c.as_str())
                    .is_some_and(|r| r.starts_with('_'))
            })
            .max_by_key(|c| c.len())
            .and_then(|c| {
                // its name: as many characters as the prefix has, or 2 fewer for a `c_` added
                let n = c.chars().count();
                [n, n.saturating_sub(2)].into_iter().find_map(|k| {
                    let name: String = body.chars().take(k).collect();
                    let next = body.chars().nth(k);
                    (crate::kit::prefix(&name) == *c && next == Some(' ')).then_some(name)
                })
            });
        let named = by_name.then(|| by_board_word(body)).flatten();
        match model.or(board).or(named) {
            Some(owner) if !found.contains(&owner) => found.push(owner),
            Some(_) => {}
            None => skipped.push(body.clone()),
        }
    }
    (found, skipped)
}

/// The first words of a cabinet's boards and parts after the cabinet's name.
const BOARD_WORDS: [&str; 16] = [
    "Side", "Top", "Bottom", "Back", "Door", "Drawer", "Shelf", "Plinth", "Rail", "Divider",
    "Cleat", "Wall", "Leg", "Filler", "End", "Caster",
];

/// The cabinet a body belongs to by its name alone: what comes before its first board word.
fn by_board_word(body: &str) -> Option<String> {
    let words: Vec<&str> = body.split(' ').collect();
    (1..words.len())
        .find(|&i| BOARD_WORDS.contains(&words[i]))
        .map(|i| words[..i].join(" "))
}

/// What Apply settings' dialog says on its field: the cabinets the picked parts resolve to
/// (`cabinets_of`), and the parts that are no cabinet's; all cabinets when none is picked.
pub fn applies_to(cabinets: &[String], bodies: &[String]) -> String {
    if bodies.is_empty() {
        return "Applies to all cabinets".into();
    }
    let (found, skipped) = cabinets_of(cabinets, bodies, true);
    let mut hint = match found.len() {
        1 => format!("Applies to 1 cabinet: {}", found[0]),
        n => format!("Applies to {n} cabinets: {}", found.join(", ")),
    };
    if !skipped.is_empty() {
        hint += &format!("; not part of a cabinet: {}", skipped.join(", "));
    }
    // the app takes at most 1024 bytes
    if hint.len() > 1000 {
        let mut end = 1000;
        while !hint.is_char_boundary(end) {
            end -= 1;
        }
        hint.truncate(end);
        hint += "...";
    }
    hint
}

/// The selected bodies, by name: what the dialog's `selection` field holds (SolidCraft 0.44 picks
/// it in the viewport), else the design's selection, which is what a script has. Both are
/// selection references; for a face or an edge, the body it is on. A plain name is taken too.
/// `design` is `document.inspect`'s reply.
pub fn picked(params: &Value, design: &Value) -> Vec<String> {
    let field = params["selection"]
        .as_array()
        .filter(|items| !items.is_empty());
    let items = field.or(design["selection"].as_array());
    let mut bodies: Vec<String> = (items.into_iter().flatten())
        .filter_map(|item| {
            item.as_str()
                .or(item["name"].as_str())
                .or(item["body"].as_str())
        })
        .map(String::from)
        .collect();
    bodies.dedup();
    bodies
}

/// Where Place's Auto puts a new cabinet: against the board that is selected, left of a
/// Side L, right of a Side R, above a Top. At the origin with nothing selected or anything
/// else: Auto is what the dialog opens with, and a shelf selected for Match selected, or a
/// body that happens to be selected, must not stop a cabinet from being made.
pub fn side(picked: &[String], measure: &Value) -> &'static str {
    let board = picked
        .first()
        .and_then(|body| Some(&body[owner(measure, body)?.len() + 1..]));
    // An end panel or a filler (or its return) counts as the side it stands on.
    let board = board.map(|b| match crate::panel::is_panel(b) {
        true if b.ends_with(" L") || b.ends_with(" L return") => "Side L",
        true => "Side R",
        false => b,
    });
    match board {
        Some("Side L") => "left",
        Some("Side R") => "right",
        Some("Top" | "Top return") => "above",
        _ => "origin",
    }
}

/// Every body of a cabinet. `measure` is `inspect.measure`'s reply.
pub fn parts(measure: &Value, cabinet: &str) -> Vec<String> {
    names(measure)
        .filter(|body| owner(measure, body) == Some(cabinet))
        .map(String::from)
        .collect()
}

/// The name of the cabinet of the first selected body.
pub fn piece(picked: &[String], measure: &Value) -> Result<String, String> {
    let picked = picked.first().ok_or("select a part of a cabinet first")?;
    let name = owner(measure, picked).ok_or(format!("`{picked}` is not part of a cabinet"))?;
    Ok(name.into())
}

/// The cabinet of the first selected body.
pub fn cabinet(picked: &[String], measure: &Value) -> Result<Cabinet, String> {
    let name = piece(picked, measure)?;
    named(measure, &name)
}

/// The cabinet with that name.
pub fn named(measure: &Value, name: &str) -> Result<Cabinet, String> {
    // ponytail: world bounding box, so this is only right for a cabinet that still stands
    // square to the axes. Read the component's placement if turned cabinets matter.
    let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    let plan = |body: &Value| -> Plan {
        let at = |end: &str, i: usize| body["bbox"][end][i].as_f64().unwrap_or(0.0);
        [at("min", 0), at("min", 1), at("max", 0), at("max", 1)]
    };
    let mut sides = [[0.0; 4]; 2];
    for (n, side) in ["Side L", "Side R"].into_iter().enumerate() {
        let wanted = format!("{name} {side}");
        let bodies = measure["bodies"].as_array().into_iter().flatten();
        let body = (bodies.into_iter().find(|b| b["name"] == wanted.as_str()))
            .ok_or(format!("`{wanted}` is missing"))?;
        for i in 0..3 {
            min[i] = min[i].min(body["bbox"]["min"][i].as_f64().ok_or("body without bbox")?);
            max[i] = max[i].max(body["bbox"]["max"][i].as_f64().ok_or("body without bbox")?);
        }
        sides[n] = plan(body);
    }
    // On legs or casters the sides stand on them: the floor is under those.
    let ours = |n: &str| crate::fittings::is_foot(n) && owner(measure, n) == Some(name);
    let bodies = measure["bodies"].as_array().into_iter().flatten();
    for leg in bodies.filter(|b| b["name"].as_str().is_some_and(ours)) {
        min[2] = min[2].min(leg["bbox"]["min"][2].as_f64().unwrap_or(min[2]));
    }
    Ok(Cabinet {
        name: name.to_string(),
        min,
        max,
        sides,
        back: {
            let wanted = format!("{name} Back");
            let mut bodies = measure["bodies"].as_array().into_iter().flatten();
            let back = bodies.find(|b| b["name"] == wanted.as_str());
            back.map(plan).unwrap_or_default()
        },
    })
}

#[cfg(test)]
mod tests;
