//! Base (#101, #302): one frame under a group of cabinets, on locking casters (a workbench
//! that rolls), feet or the floor, with a toe recess and kick board. Boards on edge round the cabinets' joint footprint, a cross board under each
//! place where two cabinets meet, a block in each corner (and two in the middle of a long
//! frame) with a caster under it. Numeric, at world coordinates, like the worktop: `lib.rs`
//! measures the cabinets, makes the frame, and stands the cabinets on it.

use crate::fittings;
use crate::joint::{Joinery, Joint, CARCASS, INNER};
use crate::kit::{check, mm, Kit};
use crate::Commands;
use serde_json::{json, Value};

/// A caster block's side, in mm: the caster's 80 mm plate fits under it.
const BLOCK: f64 = 90.0;
/// The most between two casters along the frame: past it a pair more, spaced evenly.
const LONG: f64 = 1500.0;

/// The plan boxes `[x0, y0, x1, y1]` of `cabinets` (their sides and backs seen from above, as
/// the worktop reads them) and each one's lowest point of any of its bodies: where it stands
/// now. `measure` is `inspect.measure`'s reply with those cabinets' bodies.
pub fn plans(measure: &Value, cabinets: &[String]) -> Result<(Vec<[f64; 4]>, Vec<f64>), String> {
    let (mut plans, mut floors) = (Vec::new(), Vec::new());
    for name in cabinets {
        let mut floor = f64::INFINITY;
        let mut box_ = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for body in measure["bodies"].as_array().into_iter().flatten() {
            let Some(part) = (body["name"].as_str())
                .and_then(|n| n.strip_prefix(name.as_str()))
                .and_then(|p| p.strip_prefix(' '))
            else {
                continue;
            };
            let at = |end: &str, i: usize| body["bbox"][end][i].as_f64().unwrap_or(f64::NAN);
            floor = floor.min(at("min", 2));
            if ["Side L", "Side R", "Back", "Back return"].contains(&part) {
                box_ = [
                    box_[0].min(at("min", 0)),
                    box_[1].min(at("min", 1)),
                    box_[2].max(at("max", 0)),
                    box_[3].max(at("max", 1)),
                ];
            }
        }
        check(
            box_[0].is_finite(),
            &format!("`{name}` has no sides to stand on a base"),
        )?;
        plans.push(box_);
        floors.push(floor);
    }
    check(
        !plans.is_empty(),
        "pick a board of each cabinet to stand on the base",
    )?;
    Ok((plans, floors))
}

/// The way the cabinet `name` faces, a unit axis in plan (#302): away from its `Back`, from the
/// middle of its sides. -Y (the drawing convention) when it has no back to tell.
// ponytail: the base's set-back goes by its first cabinet; back-to-back cabinets share one front.
pub fn front(measure: &Value, name: &str) -> [f64; 2] {
    let middle = |part: &str| {
        let full = format!("{name} {part}");
        let b = (measure["bodies"].as_array().into_iter().flatten())
            .find(|b| b["name"] == full.as_str())?;
        let at = |end: &str, i: usize| b["bbox"][end][i].as_f64().unwrap_or(0.0);
        Some([
            (at("min", 0) + at("max", 0)) / 2.0,
            (at("min", 1) + at("max", 1)) / 2.0,
        ])
    };
    let (Some(l), Some(r), Some(back)) = (middle("Side L"), middle("Side R"), middle("Back"))
    else {
        return [0.0, -1.0];
    };
    let away = [(l[0] + r[0]) / 2.0 - back[0], (l[1] + r[1]) / 2.0 - back[1]];
    match away[0].abs() > away[1].abs() {
        true => [away[0].signum(), 0.0],
        false => [0.0, away[1].signum()],
    }
}

/// The kick boards' material (#302): that of the cabinet `first`'s doors, else its fronts, else
/// its sides, from `inspect.measure`'s `measure`; only its own bodies (`select::owner`), so
/// `Cabinet 2`'s doors are not `Cabinet`'s.
pub fn kick_material<'a>(measure: &'a Value, first: &str) -> Option<&'a str> {
    let own: Vec<&Value> = (measure["bodies"].as_array().into_iter().flatten())
        .filter(|b| {
            let name = b["name"].as_str().unwrap_or_default();
            crate::select::owner(measure, name) == Some(first)
        })
        .collect();
    [" Door", " Front", " Side L"].into_iter().find_map(|part| {
        (own.iter())
            .filter(|b| b["name"].as_str().is_some_and(|n| n.contains(part)))
            .find_map(|b| b["material"].as_str().filter(|m| *m != "Default"))
    })
}

/// How high the base lifts its cabinets, in mm: the casters' or feet's height (none for a
/// riser) and the frame's. The same as `build`'s summary `lift`, without the cabinets.
pub fn lift(p: &Value) -> Result<f64, String> {
    let caster = match p["under"].as_str() {
        Some("none") => 0.0,
        _ => p["caster_height"].as_f64().unwrap_or(100.0),
    };
    let h = match timber(p)? {
        Some((_, w)) => w,
        None => p["frame_height"].as_f64().unwrap_or(70.0),
    };
    Ok(caster + h)
}

/// Whether the base keeps its cabinets' overall height (#303): `keep_height`, by default yes on
/// feet or a riser and no on casters.
pub fn keeps_height(p: &Value) -> bool {
    match p["keep_height"].as_str() {
        Some(keep) => keep == "yes",
        None => p["under"] == "feet" || p["under"] == "none",
    }
}

/// The thickness in mm of the worktop over `cabinet`, of `worktops` (each its name, remembered
/// values and the cabinets it stands on), 0 with none (#303).
pub fn worktop_on(cabinet: &str, worktops: &[(String, Value, Vec<String>)]) -> f64 {
    (worktops.iter())
        .find(|w| w.2.iter().any(|c| c == cabinet))
        .map_or(0.0, |(_, p, _)| {
            let unit = if p["units"] == "in" { 25.4 } else { 1.0 };
            p["thickness"].as_f64().unwrap_or(38.0 / unit) * unit
        })
}

/// A cabinet's remembered values `params` (`edit::merge`'s) made fit a base that lifts by
/// `lift` mm (#303): with `keep` its overall height stays, so its height is lower by the lift;
/// without (or off its base: `lift` 0), it gets its own height back. `base_lift` (mm) notes what
/// was taken off, so a frame made again takes off the difference; a cabinet with Height from
/// line reads the line less it (`lib.rs` `along_line`, #293). False when nothing changes.
pub fn fitted(params: &mut Value, lift: f64, keep: bool) -> bool {
    let was = params["base_lift"].as_f64().unwrap_or(0.0);
    let now = if keep { lift } else { 0.0 };
    if (was - now).abs() < 1e-6 {
        return false;
    }
    // a height from a line too: the line read again overrides it, and one that cannot be read
    // keeps this
    let unit = if params["units"] == "in" { 25.4 } else { 1.0 };
    let height = params["height"].as_f64().unwrap_or(0.0) + (was - now) / unit;
    params["height"] = json!((height * 1e6).round() / 1e6);
    params["base_lift"] = json!(now);
    true
}

/// Whether a body is a base's caster block, `<Name> Block <n>`.
pub fn is_block(name: &str) -> bool {
    name.rsplit_once(" Block ")
        .is_some_and(|(_, n)| n.parse::<usize>().is_ok())
}

/// A timber frame's section `(thickness, width)` in mm (`frame_material: timber`): the timber's
/// thickness is the frame's across, its width the frame's height, standing on edge. 48 x 98 by
/// default (Norway's common stud). `None` for a frame of boards.
pub fn timber(p: &Value) -> Result<Option<(f64, f64)>, String> {
    if p["frame_material"] != "timber" {
        return Ok(None);
    }
    let t = p["timber_thickness"].as_f64().unwrap_or(48.0);
    let w = p["timber_width"].as_f64().unwrap_or(98.0);
    check(
        (20.0..=150.0).contains(&t),
        "timber thickness must be 20 to 150 mm",
    )?;
    check(
        (30.0..=300.0).contains(&w),
        "timber width must be 30 to 300 mm",
    )?;
    Ok(Some((t, w)))
}

/// The frame's commands and summary for the cabinets' `plans`: what stands under it (`under`:
/// `casters`, the default, `feet`, or `none`: a riser on the floor, #263), Caster height (the
/// frame's underside above the floor, for casters or feet), Frame height and Thickness (its
/// boards on edge). The summary's `lift` is how high the cabinets stand, the frame's top.
pub fn build(p: &Value, plans: &[[f64; 4]]) -> Result<(Commands, Value), String> {
    let mut p = p.clone();
    if p.get("name").is_none() {
        p["name"] = json!("Base");
    }
    let kit = Kit::new(&p)?;
    let under = p["under"].as_str().unwrap_or("casters");
    check(
        matches!(under, "casters" | "feet" | "none"),
        "under the frame: casters, feet or none",
    )?;
    let caster = match under {
        "none" => 0.0,
        _ => kit.size(&p, "caster_height", 100.0)?,
    };
    // mm only (no Units field), so the dialog's bounds are these
    check(
        under == "none" || (fittings::CASTER_MIN..=300.0).contains(&caster),
        "caster height must be 50 to 300 mm",
    )?;
    let (t, h) = match timber(&p)? {
        Some(section) => section,
        None => {
            let h = kit.size(&p, "frame_height", 70.0)?;
            let t = kit.size(&p, "thickness", 18.0)?;
            check(
                (30.0..=300.0).contains(&h),
                "frame height must be 30 to 300 mm",
            )?;
            check((15.0..=50.0).contains(&t), "thickness must be 15 to 50 mm")?;
            (t, h)
        }
    };
    let outer = plans.iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |a, b| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        },
    );
    // The toe recess (#302): the frame stands back from the cabinets' front by `setback`, and
    // from each end by its own set-back; a kick board (`kick` yes, `kick_thickness` thick) covers
    // the front and each end that stands back, its face on the set-back line.
    let kick = match p["kick"] == "yes" {
        true => p["kick_thickness"].as_f64().unwrap_or(6.0),
        false => 0.0,
    };
    check(
        kick == 0.0 || (3.0..=25.0).contains(&kick),
        "kick board thickness must be 3 to 25 mm",
    )?;
    let front = p["_front"]
        .as_array()
        .map(|f| [0, 1].map(|i| f[i].as_f64().unwrap_or(0.0)))
        .unwrap_or([0.0, -1.0]);
    // seen from the front, the left end is the front turned a quarter
    let left = [front[1], -front[0]];
    let mut sides = Vec::new();
    for (name, dir, key) in [
        ("front", front, "setback"),
        ("left", left, "setback_left"),
        ("right", [-left[0], -left[1]], "setback_right"),
    ] {
        let back = p[key].as_f64().unwrap_or(0.0);
        check(
            (0.0..=300.0).contains(&back),
            &format!("{key}: 0 to 300 mm"),
        )?;
        // the front gets a kick board with any set-back, an end only when it stands back
        sides.push((
            name,
            dir,
            back,
            kick > 0.0 && (name == "front" || back > 0.0),
        ));
    }
    let (frame, kicks) = recess(outer, &sides, kick);
    let [x0, y0, x1, y1] = frame;
    let (w, d) = (x1 - x0, y1 - y0);
    check(
        w.min(d) >= 2.0 * (t + BLOCK),
        "the cabinets are too small for a base: its corner blocks would meet",
    )?;
    // The frame's long way (0: along X), and its short way.
    let long = usize::from(d > w);
    let (lo, hi) = ([x0, y0][long], [x1, y1][long]);
    let (slo, shi) = ([x0, y0][1 - long], [x1, y1][1 - long]);
    // A box given along the long way and the short way, as a board of the frame.
    let made: std::cell::RefCell<Vec<Board>> = Default::default();
    let board = |part: &str, a: f64, b: f64, la: f64, lb: f64| {
        made.borrow_mut().push((part.to_string(), [a, b, la, lb]));
        let (corner, size) = match long {
            0 => ([a, b], [la, lb]),
            _ => ([b, a], [lb, la]),
        };
        let at = [mm(corner[0]), mm(corner[1]), mm(caster)];
        let size = [mm(size[0]), mm(size[1]), mm(h)];
        kit.panel(
            part,
            [&at[0], &at[1], &at[2]],
            [&size[0], &size[1], &size[2]],
            None,
        );
    };
    let (len, short) = (hi - lo, shi - slo);
    board("Frame front", lo, slo, len, t);
    board("Frame back", lo, shi - t, len, t);
    board("Frame left", lo, slo + t, t, short - 2.0 * t);
    board("Frame right", hi - t, slo + t, t, short - 2.0 * t);
    // A cross board where two cabinets meet, centred on the joint: across the frame where they
    // meet along its long way, along it where they stand side by side across it (a narrow run,
    // or cabinets back to back). One along the frame runs only under the cabinets with that edge,
    // in pieces between the boards across it, so no two boards overlap (#216).
    let inside = |axis: usize, from: f64, to: f64| {
        let mut at: Vec<f64> = (plans.iter())
            .flat_map(|p| [p[axis], p[axis + 2]])
            .filter(|&j| j > from + t + BLOCK && j < to - t - BLOCK)
            .collect();
        at.sort_by(f64::total_cmp);
        at.dedup_by(|a, b| (*a - *b).abs() < 1.0);
        at
    };
    let joints = inside(long, lo, hi);
    let mut n = 0;
    for j in &joints {
        n += 1;
        board(
            &format!("Frame cross {n}"),
            j - t / 2.0,
            slo + t,
            t,
            short - 2.0 * t,
        );
    }
    // Stiffeners across the frame (#229), so no two boards across are more than Stiffener spacing
    // apart; the boards along it and the caster blocks keep clear of them too.
    let spacing = p["stiffener_spacing"].as_f64().unwrap_or(600.0);
    check(
        (300.0..=2000.0).contains(&spacing),
        "stiffener spacing must be 300 to 2000 mm",
    )?;
    let extra = stiffeners(lo + t / 2.0, hi - t / 2.0, &joints, spacing);
    check(
        (extra.iter()).all(|s| s - t / 2.0 >= lo + t + BLOCK && s + t / 2.0 <= hi - t - BLOCK),
        "stiffener spacing: a stiffener would stand on a corner's caster block; give a larger spacing",
    )?;
    for (k, s) in extra.iter().enumerate() {
        let part = format!("Frame stiffener {}", k + 1);
        board(&part, s - t / 2.0, slo + t, t, short - 2.0 * t);
    }
    let mut across = [&joints[..], &extra[..]].concat();
    across.sort_by(f64::total_cmp);
    // Boards along the frame: at each joint across it under the cabinets with that edge, and
    // under a cabinet wider across than the spacing that straddles it (#296); and where the
    // boards along are still more than the spacing apart, more by `stiffeners`, under such wide
    // cabinets only. Each in pieces between the boards across, clear of the caster blocks.
    // The caster blocks' places along the frame, at both its sides (none on a riser).
    let at = match under {
        "none" => vec![],
        _ => casters(lo + t, hi - t - BLOCK, &across, t)?,
    };
    let lines = inside(1 - long, slo, shi);
    let wide = |p: &&[f64; 4], j: f64| {
        p[3 - long] - p[1 - long] > spacing && p[1 - long] < j - 1.0 && p[3 - long] > j + 1.0
    };
    let more = stiffeners(slo + t / 2.0, shi - t / 2.0, &lines, spacing);
    let mut along: Vec<(f64, bool)> = lines
        .iter()
        .map(|&j| (j, true))
        .chain(more.into_iter().map(|s| (s, false)))
        .collect();
    along.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (j, joint) in along {
        let under = plans.iter().filter(|p| {
            let edged = (p[1 - long] - j).abs() < 1.0 || (p[3 - long] - j).abs() < 1.0;
            (joint && edged) || wide(p, j)
        });
        // cut at the boards across, and at the blocks where it would run into them
        let mut cuts: Vec<(f64, f64)> = across.iter().map(|c| (c - t / 2.0, c + t / 2.0)).collect();
        if j - t / 2.0 < slo + t + BLOCK || j + t / 2.0 > shi - t - BLOCK {
            cuts.extend(at.iter().map(|&a| (a, a + BLOCK)));
        }
        for (a, b) in pieces(under.map(|p| (p[long], p[long + 2])), lo + t, hi - t, &cuts) {
            n += 1;
            board(&format!("Frame cross {n}"), a, j - t / 2.0, b - a, t);
        }
    }
    // Blocks in the corners, and on a long frame pairs spaced evenly between them (#228), each
    // with a caster or a foot under its middle; a riser on the floor has neither.
    let mut n = 0;
    for a in at {
        for b in [slo + t, shi - t - BLOCK] {
            n += 1;
            let part = format!("Block {n}");
            board(&part, a, b, BLOCK, BLOCK);
            let (ca, cb) = (a + BLOCK / 2.0, b + BLOCK / 2.0);
            let (x, y) = if long == 0 { (ca, cb) } else { (cb, ca) };
            match under {
                "feet" => fittings::leg(&kit, n, kit.at(&mm(x), &mm(y), &mm(0.0)), &mm(caster)),
                _ => fittings::caster(&kit, n, &mm(x), &mm(y), &mm(caster), &mm(h), &part),
            }
        }
    }
    // The kick boards down to the floor, but over casters only the frame's height: it rolls.
    let z0 = if under == "casters" { caster } else { 0.0 };
    for (part, b) in &kicks {
        let at = [mm(b[0]), mm(b[1]), mm(z0)];
        let size = [mm(b[2] - b[0]), mm(b[3] - b[1]), mm(caster + h - z0)];
        kit.panel(
            part,
            [&at[0], &at[1], &at[2]],
            [&size[0], &size[1], &size[2]],
            None,
        );
    }
    // The frame's joints (#292): each board end butting into another board's face, and each
    // caster block to the boards beside it, by the cabinet joinery, numerically.
    // Pocket screws (#365), from the frame's inside so its outside shows no screw; a caster
    // block (90 thick, not the frame's thickness) by `INNER`, dowels, where a pocket's entry
    // would fall inside the block.
    let mut jp =
        json!({"joints": "pocket", "joints_inner": "dowels", "joint_edge": (h / 4.0).min(50.0)});
    for key in ["_existing", "fastener_models"] {
        jp[key] = p[key].clone();
    }
    let joinery = Joinery::new(&kit, &jp, (t, &mm(t)), true, false)?;
    let to = |a: f64, b: f64| match long {
        0 => [mm(a), mm(b), mm(caster)],
        _ => [mm(b), mm(a), mm(caster)],
    };
    let dir = |l: i32, s: i32| match long {
        0 => [l, s, 0],
        _ => [s, l, 0],
    };
    for (face, end, [a, b], [l, s], [ol, os]) in frame_joints(&made.borrow(), t, [lo, slo, hi, shi])
    {
        let scope = if end.contains("Block ") {
            INNER
        } else {
            CARCASS
        };
        joinery.joint(
            scope,
            &Joint {
                face,
                end,
                at: to(a, b),
                into: dir(l, s),
                out: dir(ol, os),
                along: [0, 0, 1],
                run: mm(h),
                single: false,
                between: false,
                fixed: None,
            },
        );
    }
    let cuts = joinery.finish();
    let (commands, mut summary) = kit.finish(cuts, [w, caster + h, d]);
    summary["kicks"] = json!(kicks.iter().map(|k| &k.0).collect::<Vec<_>>());
    summary["lift"] = json!(caster + h);
    summary[if under == "feet" { "feet" } else { "casters" }] = json!(n);
    Ok((commands, summary))
}

/// The frame's plan box and the kick boards' (`Kick front`, `Kick left`, `Kick right`) from the
/// cabinets' joint plan box `outer` (#302). Each of `sides` is its name (`front`, `left`,
/// `right`), the way out of it (a unit axis), its set-back, and whether a kick board `kick` thick
/// covers it: the frame stands back by the set-back and the kick board's thickness; the front's
/// kick board runs past the ends' boards, an end's from the front's back face to the frame's back.
pub fn recess(
    outer: [f64; 4],
    sides: &[(&str, [f64; 2], f64, bool)],
    kick: f64,
) -> ([f64; 4], Vec<(String, [f64; 4])>) {
    let index = |dir: [f64; 2]| {
        let i = usize::from(dir[0].abs() < 0.5);
        (i, dir[i] < 0.0)
    };
    let (mut line, mut frame) = (outer, outer);
    for &(_, dir, back, covered) in sides {
        let (i, low) = index(dir);
        let k = if covered { kick } else { 0.0 };
        match low {
            true => (line[i], frame[i]) = (outer[i] + back, outer[i] + back + k),
            false => (line[i + 2], frame[i + 2]) = (outer[i + 2] - back, outer[i + 2] - back - k),
        }
    }
    let mut kicks = Vec::new();
    for &(name, dir, _, _) in sides.iter().filter(|s| s.3) {
        let (i, low) = index(dir);
        let j = 1 - i;
        let along = if name == "front" { line } else { frame };
        let mut b = [0.0; 4];
        (b[i], b[i + 2]) = match low {
            true => (line[i], frame[i]),
            false => (frame[i + 2], line[i + 2]),
        };
        (b[j], b[j + 2]) = (along[j], along[j + 2]);
        kicks.push((format!("Kick {name}"), b));
    }
    (frame, kicks)
}

/// A frame board as `build` lays it: its part name and `[a, b, la, lb]`, where it starts along
/// the frame's long way and its short way, and its lengths those ways.
type Board = (String, [f64; 4]);

/// A frame joint as `frame_joints` gives it: the face board, the end board, the place, the way
/// into the end board and the way to its pocket face.
type FrameJoint = (String, String, [f64; 2], [i32; 2], [i32; 2]);

/// The frame's joints (#292) among its `boards` (`t` thick, round `[lo, slo, hi, shi]`): the
/// face board, the end board, where the end meets the face (along the long way and the short
/// way, in the end board's middle), the way into the end board, and the way across it to its
/// face towards the frame's middle (#365), where its pockets go: towards the middle along the
/// frame for a joint across it (one exactly in the middle towards the low end), across the frame
/// for one along it, so no pocket is on the frame's outside. Each board across (the ends,
/// the cross boards, the stiffeners) into the front and the back; each board along (not the
/// front or back) into the boards across at its ends, a free end none; each caster block into
/// the board in front or behind it and the board across beside it.
pub fn frame_joints(boards: &[Board], t: f64, [lo, slo, hi, shi]: [f64; 4]) -> Vec<FrameJoint> {
    let near = |a: f64, b: f64| (a - b).abs() < 0.5;
    let front_back = |part: &str| part == "Frame front" || part == "Frame back";
    let block = |part: &str| part.contains("Block ");
    let across: Vec<&Board> = (boards.iter())
        .filter(|(p, s)| !front_back(p) && !block(p) && near(s[2], t) && s[3] > t + 0.5)
        .collect();
    // the board across with a face at `a` along, reaching the short place `b`
    let across_at = |a: f64, b: f64| {
        (across.iter())
            .find(|(_, s)| {
                (near(s[0] + s[2], a) || near(s[0], a)) && s[1] - 0.5 <= b && b <= s[1] + s[3] + 0.5
            })
            .map(|(p, _)| p.clone())
    };
    let mut out = Vec::new();
    let mut push = |face: String, end: &String, at: [f64; 2], into: [i32; 2]| {
        let inward = |x: f64, mid: f64| if x < mid { 1 } else { -1 };
        let side = match into[0] {
            0 => [inward(at[0], (lo + hi) / 2.0), 0],
            _ => [0, inward(at[1], (slo + shi) / 2.0)],
        };
        out.push((face, end.clone(), at, into, side));
    };
    for (part, [a, b, la, lb]) in boards {
        if front_back(part) {
            continue;
        }
        if block(part) {
            let (mid_a, mid_b) = (a + la / 2.0, b + lb / 2.0);
            if near(*b, slo + t) {
                push("Frame front".into(), part, [mid_a, *b], [0, 1]);
            } else if near(b + lb, shi - t) {
                push("Frame back".into(), part, [mid_a, b + lb], [0, -1]);
            }
            // each side on its own: a block can stand between two boards across
            if let Some(face) = across_at(*a, mid_b) {
                push(face, part, [*a, mid_b], [1, 0]);
            }
            if let Some(face) = across_at(a + la, mid_b) {
                push(face, part, [a + la, mid_b], [-1, 0]);
            }
        } else if near(*la, t) {
            // across: into the front and the back
            let mid = a + t / 2.0;
            if near(*b, slo + t) {
                push("Frame front".into(), part, [mid, *b], [0, 1]);
            }
            if near(b + lb, shi - t) {
                push("Frame back".into(), part, [mid, b + lb], [0, -1]);
            }
        } else if near(*lb, t) {
            // along: into the boards across at its ends
            let mid = b + t / 2.0;
            if let Some(face) = across_at(*a, mid).filter(|_| *a > lo) {
                push(face, part, [*a, mid], [1, 0]);
            }
            if let Some(face) = across_at(a + la, mid).filter(|_| a + la < hi) {
                push(face, part, [a + la, mid], [-1, 0]);
            }
        }
    }
    out
}

/// The middles of the stiffeners between the frame's end boards' middles `first` and `last`:
/// each stretch between two boards across (the ends and the cross boards at `joints`) longer
/// than `spacing` gets as many as keep every gap within it, evenly spaced.
pub fn stiffeners(first: f64, last: f64, joints: &[f64], spacing: f64) -> Vec<f64> {
    let ends = [&[first][..], joints, &[last][..]].concat();
    (ends.windows(2))
        .flat_map(|w| {
            let gaps = ((w[1] - w[0]) / spacing).ceil().max(1.0) as usize;
            (1..gaps).map(move |k| w[0] + (w[1] - w[0]) * k as f64 / gaps as f64)
        })
        .collect()
}

/// Where the caster blocks start along the frame: the two corners `first` and `last`, and
/// between them as many more as keep the casters at most `LONG` apart, evenly spaced. A block
/// that would stand on a board across the frame (each `t` thick, centred on one of `across`) moves
/// to the nearest place clear of every one of them; if a move leaves two casters more than `LONG`
/// apart, a pair more is spread over the frame and placed again. Refused when no such layout is
/// found (boards across closer together than a block, all along the frame).
pub fn casters(first: f64, last: f64, across: &[f64], t: f64) -> Result<Vec<f64>, String> {
    let clear = |a: f64| {
        across
            .iter()
            .all(|&c| a >= c + t / 2.0 || a + BLOCK <= c - t / 2.0)
    };
    // the nearest start to `a` that stands on no board: `a` itself, or beside one of them
    let place = |a: f64| {
        let beside = across
            .iter()
            .flat_map(|&c| [c - t / 2.0 - BLOCK, c + t / 2.0]);
        std::iter::once(a)
            .chain(beside)
            .filter(|&b| b >= first && b <= last && clear(b))
            .min_by(|x, y| (x - a).abs().total_cmp(&(y - a).abs()))
            .unwrap_or(a)
    };
    let mut gaps = ((last - first) / LONG).ceil().max(1.0) as usize;
    loop {
        let at: Vec<f64> = (0..=gaps)
            .map(|k| first + (last - first) * k as f64 / gaps as f64)
            .enumerate()
            .map(|(k, a)| if k == 0 || k == gaps { a } else { place(a) })
            .collect();
        let spread = (at.windows(2)).all(|w| w[1] - w[0] <= LONG + 1e-9 && w[1] - w[0] >= BLOCK);
        if spread && at[1..at.len() - 1].iter().all(|&a| clear(a)) {
            return Ok(at);
        }
        // ten pairs more than needed and still no layout: the boards leave no room
        if gaps > ((last - first) / LONG).ceil() as usize + 10 {
            return Err("the cabinets' joints leave no room for the caster blocks under the frame:                         move the cabinets so their sides line up"
                .into());
        }
        gaps += 1;
    }
}

/// The stretches `(from, to)` a cross board covers: the union of `spans`, within `lo..hi`, less
/// each of `cuts` (the boards across, the caster blocks it would meet). Stretches shorter than
/// 1 mm are dropped.
fn pieces(
    spans: impl Iterator<Item = (f64, f64)>,
    lo: f64,
    hi: f64,
    cuts: &[(f64, f64)],
) -> Vec<(f64, f64)> {
    let mut spans: Vec<(f64, f64)> = spans
        .map(|(a, b)| (a.max(lo), b.min(hi)))
        .filter(|(a, b)| b > a)
        .collect();
    spans.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (a, b) in spans {
        match out.last_mut() {
            Some(last) if a <= last.1 + 1.0 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    for &(c0, c1) in cuts {
        out = (out.into_iter())
            .flat_map(|(a, b)| [(a, b.min(c0)), (a.max(c1), b)])
            .filter(|(a, b)| b - a >= 1.0)
            .collect();
    }
    out
}

/// A connector bolt's hole through two touching sides, in mm: one size for M6 bolts.
pub const BOLT_D: f64 = 9.0;

/// The counterbore (#260) on each side's outer face round a bolt's hole, in mm: room for an M6
/// bolt's head or nut and a washer, so they do not stand proud of the side.
pub const COUNTERBORE_D: f64 = 20.0;
pub const COUNTERBORE_DEPTH: f64 = 6.0;
/// The wood left under a counterbore for the washer to bear on, in mm.
pub const SHOULDER: f64 = 6.0;

/// A connector bolt: its two sides in name order, its number in that pair (1 to 4), the hole's box
/// in the world through both, and each side's counterbore box (in the pair's order).
pub type Bolt = ([String; 2], usize, [[f64; 3]; 2], [[[f64; 3]; 2]; 2]);

/// The connector bolt holes (#198) where a side of one of `cabinets` touches a side of another:
/// each the two sides in name order (the first gets the bolt the cut list counts), the hole's
/// number in that pair, 1 to 4, its box in the world through both, and a counterbore on each
/// side's outer face (#260). None of it depends on
/// the order the cabinets are picked in, so a run again finds the same holes by name. Two rows of two, at a quarter and three quarters of where they touch,
/// across and up. `measure` is `inspect.measure`'s reply, the cabinets where they stand.
/// A side thinner than the counterbore and `SHOULDER` behind it is refused: the washer needs
/// wood under it round the hole.
pub fn bolts(measure: &Value, cabinets: &[String]) -> Result<Vec<Bolt>, String> {
    let all = measure["bodies"].as_array().cloned().unwrap_or_default();
    let sides: Vec<(usize, String, [[f64; 3]; 2])> = (cabinets.iter().enumerate())
        .flat_map(|(i, c)| ["Side L", "Side R"].map(|s| (i, format!("{c} {s}"))))
        .filter_map(|(i, side)| {
            let b = all.iter().find(|b| b["name"] == side.as_str())?;
            let at = |end: &str| [0, 1, 2].map(|k| b["bbox"][end][k].as_f64().unwrap_or(f64::NAN));
            Some((i, side, [at("min"), at("max")]))
        })
        .collect();
    let mut holes = Vec::new();
    for (i, sa, a) in &sides {
        for (j, sb, b) in &sides {
            if i >= j {
                continue;
            }
            for k in 0..2 {
                let touch = (a[1][k] - b[0][k]).abs() < 0.5 || (b[1][k] - a[0][k]).abs() < 0.5;
                let span = |axis: usize| (a[0][axis].max(b[0][axis]), a[1][axis].min(b[1][axis]));
                let ((o0, o1), (z0, z1)) = (span(1 - k), span(2));
                if !touch || o1 - o0 < 4.0 * COUNTERBORE_D || z1 - z0 < 4.0 * COUNTERBORE_D {
                    continue;
                }
                let thin = [(sa, a), (sb, b)]
                    .into_iter()
                    .find(|(_, s)| s[1][k] - s[0][k] < COUNTERBORE_DEPTH + SHOULDER - 0.01);
                if let Some((side, _)) = thin {
                    return Err(format!(
                        "`{side}` is too thin for a counterbored connector bolt: sides need {} mm or more",
                        COUNTERBORE_DEPTH + SHOULDER
                    ));
                }
                let (pair, boxes) = match sa < sb {
                    true => ([sa.clone(), sb.clone()], [a, b]),
                    false => ([sb.clone(), sa.clone()], [b, a]),
                };
                for f in [0.25, 0.75] {
                    for g in [0.25, 0.75] {
                        let (o, z) = (o0 + (o1 - o0) * f, z0 + (z1 - z0) * g);
                        let mut hole = [[0.0; 3]; 2];
                        hole[0][k] = a[0][k].min(b[0][k]);
                        hole[1][k] = a[1][k].max(b[1][k]);
                        for (axis, at) in [(1 - k, o), (2, z)] {
                            hole[0][axis] = at - BOLT_D / 2.0;
                            hole[1][axis] = at + BOLT_D / 2.0;
                        }
                        // from the side's face away from the other, COUNTERBORE_DEPTH in
                        let counterbore = boxes.map(|s| {
                            let mut c = hole;
                            let low = s[0][k] <= hole[0][k] + 0.5;
                            c[0][k] = if low {
                                hole[0][k]
                            } else {
                                hole[1][k] - COUNTERBORE_DEPTH
                            };
                            c[1][k] = c[0][k] + COUNTERBORE_DEPTH;
                            for (axis, at) in [(1 - k, o), (2, z)] {
                                c[0][axis] = at - COUNTERBORE_D / 2.0;
                                c[1][axis] = at + COUNTERBORE_D / 2.0;
                            }
                            c
                        });
                        holes.push((pair.clone(), holes.len() % 4 + 1, hole, counterbore));
                    }
                }
            }
        }
    }
    Ok(holes)
}

/// A screw's clearance hole down through a cabinet's bottom into the frame, in mm: 4 x 50 mm
/// screws.
pub const SCREW_D: f64 = 4.5;

/// The screw holes (#198) down through each of `cabinets`' `Bottom` (and `Bottom return`) into a board of the base
/// `name`'s frame on which it rests: each the bottom, the board, the hole's number on that board,
/// 1 or 2, and its box in the world through the bottom. Two on each board that runs under the
/// bottom at least 100 mm, at a quarter and three quarters of that, on the board's middle line.
/// `measure` has the cabinets' and the frame's bodies where they stand.
pub fn screws(
    measure: &Value,
    cabinets: &[String],
    name: &str,
) -> Vec<(String, String, usize, [[f64; 3]; 2])> {
    let all = measure["bodies"].as_array().cloned().unwrap_or_default();
    let boxed = |b: &Value| {
        let at = |end: &str| [0, 1, 2].map(|k| b["bbox"][end][k].as_f64().unwrap_or(f64::NAN));
        [at("min"), at("max")]
    };
    let frame = format!("{name} Frame ");
    let boards: Vec<(String, [[f64; 3]; 2])> = (all.iter())
        .filter_map(|b| Some((b["name"].as_str()?.to_string(), boxed(b))))
        .filter(|(n, _)| n.starts_with(&frame))
        .collect();
    let mut holes = Vec::new();
    // a split corner cabinet's bottom is two boards
    let bottoms = cabinets
        .iter()
        .flat_map(|c| [format!("{c} Bottom"), format!("{c} Bottom return")]);
    for bottom in bottoms {
        let Some(under) = all.iter().find(|b| b["name"] == bottom.as_str()).map(boxed) else {
            continue;
        };
        for (board, b) in &boards {
            // its long way, and the middle of its thickness across it
            let k = usize::from(b[1][1] - b[0][1] > b[1][0] - b[0][0]);
            let mid = (b[0][1 - k] + b[1][1 - k]) / 2.0;
            let (lo, hi) = (under[0][k].max(b[0][k]), under[1][k].min(b[1][k]));
            let on = (under[0][2] - b[1][2]).abs() < 0.5
                && mid > under[0][1 - k] + SCREW_D
                && mid < under[1][1 - k] - SCREW_D;
            if !on || hi - lo < 100.0 {
                continue;
            }
            for (n, f) in [0.25, 0.75].into_iter().enumerate() {
                let mut hole = [[0.0; 3]; 2];
                let along = lo + (hi - lo) * f;
                for (axis, at) in [(k, along), (1 - k, mid)] {
                    hole[0][axis] = at - SCREW_D / 2.0;
                    hole[1][axis] = at + SCREW_D / 2.0;
                }
                (hole[0][2], hole[1][2]) = (under[0][2], under[1][2]);
                holes.push((bottom.clone(), board.clone(), n + 1, hole));
            }
        }
    }
    holes
}

/// Whether an Edit's `changed` fields change a cabinet's footprint, which its base's frame is
/// sized from (#198): its width, depth or a corner's return, or its shape.
pub fn resized(changed: &[String]) -> bool {
    (changed.iter()).any(|c| matches!(c.as_str(), "width" | "depth" | "return" | "shape"))
}

/// The file (`storage@0.1`) where the base `name` keeps its dialog's values, for the dialog hook
/// to read when a board of it is picked (#239).
pub fn file(name: &str) -> String {
    format!("base/{}.json", crate::kit::prefix(name))
}

/// Which of the bases whose files are `files` (each `base/<prefix>.json`) the body `body` is a
/// board, block, caster or foot of: the base's prefix followed by exactly one of the names `build`
/// gives (`Frame front`, `Frame cross 2`, `Block 3`, ...), so a cabinet called `Bench Frame` is
/// not taken for base `Bench`. None for any other body.
pub fn owner<'a>(body: &str, files: &[&'a str]) -> Option<&'a str> {
    let body = crate::kit::prefix(body);
    let part = |rest: &str| {
        let numbered = |head: &str| {
            rest.strip_prefix(head)
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        };
        [
            "_Frame_front",
            "_Frame_back",
            "_Frame_left",
            "_Frame_right",
            "_Kick_front",
            "_Kick_left",
            "_Kick_right",
        ]
        .contains(&rest)
            || [
                "_Frame_cross_",
                "_Frame_stiffener_",
                "_Block_",
                "_Caster_",
                "_Leg_",
            ]
            .iter()
            .any(|head| numbered(head))
    };
    (files.iter())
        .filter_map(|f| f.strip_prefix("base/")?.strip_suffix(".json"))
        .filter(|base| body.strip_prefix(base).is_some_and(part))
        .max_by_key(|base| base.len())
}

/// The Base dialog's values for an existing base, from its file `kept` (the values it was
/// made with): each field's default, and a hint on Name that it is that base being edited.
pub fn fields(kept: &Value) -> Value {
    let mut reply = json!({});
    for (key, value) in kept.as_object().into_iter().flatten() {
        if key != "selection" && !key.starts_with('_') {
            reply[key] = json!({ "default": value });
        }
    }
    let name = kept["name"].as_str().unwrap_or("Base");
    reply["name"]["hint"] = json!(format!(
        "Editing {name}: cabinets picked beside its board are added to it"
    ));
    reply
}

/// A screw hole's feature name: its bottom, number and board, and where it is in the world to
/// 0.1 mm, so a frame made again with other sizes gives other names.
pub fn screw_name(screw: &(String, String, usize, [[f64; 3]; 2])) -> String {
    let (bottom, board, n, w) = screw;
    let at = |i: usize| ((w[0][i] + w[1][i]) / 2.0 * 10.0).round() / 10.0;
    format!(
        "{bottom} frame screw {n} into {board} at {}, {}",
        at(0),
        at(1)
    )
}

/// The frame screw features of `cabinet`'s bottoms in the timeline (`had`) that are not
/// `wanted` now: a run again deletes them before it cuts the new ones.
pub fn stale_screws<'a>(had: &[&'a str], wanted: &[String], cabinet: &str) -> Vec<&'a str> {
    let mine = format!("{cabinet} Bottom");
    (had.iter().copied())
        .filter(|f| {
            f.split_once(" frame screw ")
                .is_some_and(|(b, _)| b == mine || b == format!("{mine} return"))
        })
        .filter(|f| !wanted.iter().any(|w| w == f))
        .collect()
}

#[cfg(test)]
mod tests;
