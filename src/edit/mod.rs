//! Changing a cabinet after it is made. Its dialog values are remembered on its component, so
//! Edit can build it again with some of them changed, in the same place.

use crate::kit;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// Our key in a component's metadata.
pub const KEY: &str = "io.github.tomasdjo.woodwork";

/// The sizes that are design parameters: on an edit they are read from the design, where the
/// user may have changed them, not from what was remembered.
/// `wall_rail` is here so that `Kit` knows the cabinet has it (see `cabinet::build`).
/// The finger width is read as its mode: 0 is as wide as the boards are thick (#333).
const SIZES: [&str; 36] = [
    "width",
    "height",
    "depth",
    "thickness",
    "back_thickness",
    "plinth",
    "plinth_setback",
    "return",
    "reveal",
    "drawer_height",
    "drawer_thickness",
    "drawer_bottom",
    "drawer_side_height",
    "drawer_back_height",
    "tab_width",
    "runner_depth",
    "runner_play",
    "strip_thickness",
    "strip_height",
    "false_back",
    "sled_bottom",
    "cleat_height",
    "cleat_thickness",
    "wall_rail",
    "wall_rail_return",
    // joinery's (`joint`)
    "joint_spacing",
    "joint_edge",
    "dowel_d",
    "dowel_length",
    "dado_depth",
    "finger_width",
    // grooved fronts' (`fittings::groove_sizes`)
    "groove_spacing",
    "groove_depth",
    // shaker fronts' (`fittings::frame_sizes`)
    "frame_width",
    "panel_thickness",
    // a grip edge's gap (#230)
    "grip_gap",
];

/// The Edit fields only a box cabinet takes, and only a corner cabinet: the dialog hook hides
/// them for the other kind and a run leaves them out. Shrink them as the two kinds catch up.
/// Edit has only what is per cabinet; what is design-wide (joinery, hardware, thickness,
/// reveal, the plinth's height and set-back) is Woodwork settings' and Apply settings'.
const BOX_ONLY: [&str; 11] = [
    "top",
    "sizing",
    "drawer_width",
    "drawer_depth",
    "dividers",
    "doors",
    "drawers",
    "drawer_height",
    "drawers_at",
    "door_hinge",
    "back",
];
/// The Drawers function's change (#393), which it runs as an Edit: `{action, front, kind, pick}`,
/// applied to the remembered `drawer_stack` (`merge`), never remembered itself.
pub const DRAWER: &str = "_drawer";
const CORNER_ONLY: [&str; 3] = ["corner_doors", "shape", "return"];
/// The Edit fields both kinds of cabinet take.
const CABINETS: [&str; 15] = [
    "width",
    "height",
    "depth",
    "shelves",
    "shelf_pins",
    "shelf_support",
    "handles",
    "door_handles",
    "handle_position",
    "plinth",
    "plinth_type",
    "fronts",
    "front_style",
    "wall_mount",
    "labels",
];
/// Cabinet's fields only a new cabinet takes, and only Edit picked: with Mode Auto the hook
/// hides the other group (still sent then: a new cabinet drops `EDIT_ONLY`, Edit takes only
/// its own fields).
/// Size by and the drawer inside sizes are both's: Edit shows a drawer-sized cabinet by them,
/// and Width and Depth show or hide by Size by in either mode.
pub const NEW_ONLY: [&str; 8] = [
    "corner",
    "boards",
    "units",
    "thickness",
    "reveal",
    "material",
    "match",
    "name",
];
pub const EDIT_ONLY: [&str; 8] = [
    "handles",
    "door_handles",
    "fronts",
    "front_style",
    "handle_position",
    "back",
    "plinth_type",
    "labels",
];
/// Edit's sizes, read from the cabinet's parameters (`<Prefix>_<key>`, in mm) by the hook.
pub const SHOWN_SIZES: [&str; 5] = ["width", "height", "depth", "return", "drawer_height"];

/// The dialog hook's reply for Edit: the fields the selected cabinet does not take, hidden.
/// A corner cabinet has a `<Prefix>_return` parameter. Nothing picked, or
/// not a cabinet: everything shown. Hidden only from view, so a run is the same.
/// `design` is `document.inspect`'s reply with body names.
pub fn hidden(values: &Value, design: &Value) -> Value {
    let picked = crate::select::picked(values, design);
    let Some(cabinet) = picked.first().and_then(|b| crate::select::owner(design, b)) else {
        return json!({});
    };
    let id = format!("{}_return", kit::prefix(cabinet));
    let all = design["params"].as_array().into_iter().flatten();
    let corner = all.into_iter().any(|p| p["name"] == id.as_str());
    let hide: &[&str] = if corner { &BOX_ONLY } else { &CORNER_ONLY };
    let mut reply: Map<String, Value> = (hide.iter())
        .map(|key| (key.to_string(), json!({"visible": false})))
        .collect();
    // Place is shown in Edit now: Auto keeps the cabinet where it is
    reply.insert("place".into(), json!({"default": "auto"}));
    Value::Object(reply)
}

/// The Edit dialog's fields as the cabinet is now (`merge` with no changes: what it remembers,
/// its sizes from the design): the hook answers each as the field's `default` (#128), so the
/// conditional fields show what applies and a field left as shown changes nothing. A corner's
/// doors are `corner_doors`; the yes/no choices and the plinth are the dialog's words.
pub fn shown(entry: &str, params: &Value) -> Map<String, Value> {
    let mut shown = Map::new();
    let corner = entry == "corner";
    let choices = [
        "door_hinge",
        "drawers_at",
        "fronts",
        "front_style",
        "handles",
        "door_handles",
        "handle_position",
        "plinth_type",
        "wall_mount",
        "back",
        "top",
        "shape",
        "sizing",
        "shelf_support",
    ];
    let numbers = [
        "shelves",
        "dividers",
        "doors",
        "drawers",
        "drawer_height",
        "drawer_width",
        "drawer_depth",
    ];
    for key in choices.iter().chain(&numbers) {
        let field = match *key {
            "doors" if corner => "corner_doors",
            k => k,
        };
        if let Some(v) = params.get(*key).filter(|v| v.is_string() || v.is_number()) {
            shown.insert(field.into(), v.clone());
        }
    }
    // The drawer stack (#393): the Drawers function's hook starts at a drawer's own height
    if let Some(v) = params.get("drawer_stack").filter(|v| !v.is_null()) {
        shown.insert("drawer_stack".into(), v.clone());
    }
    // Cabinet's Shelf pin holes is a tick box, Labels yes or no (as in Woodwork settings)
    shown.insert("shelf_pins".into(), json!(params["shelf_pins"] == true));
    let labels = params["labels"] == true;
    shown.insert("labels".into(), json!(if labels { "yes" } else { "no" }));
    let plinth = params["plinth"].as_f64().unwrap_or(0.0) > 0.0;
    shown.insert("plinth".into(), json!(if plinth { "yes" } else { "no" }));
    // Place Along a line: its line fields, so Edit starts at them
    if crate::along(params) {
        for key in crate::LINE_FIELDS.iter().filter(|k| !params[**k].is_null()) {
            shown.insert(key.to_string(), params[*key].clone());
        }
    }
    shown
}

/// Whether the dialog's line pick `a` is the remembered one `b` (a pick sent back as it was
/// shown): the same but for the place it remembers on its body (`box`), and where it was
/// clicked when only one of them says (a fresh click on the same edge number, after the body
/// renumbered its edges, has another point).
pub fn same_pick(a: &Value, b: &Value) -> bool {
    let (mut a, mut b) = (a[0].clone(), b[0].clone());
    let both = a.get("point").is_some() && b.get("point").is_some();
    for pick in [&mut a, &mut b] {
        if let Some(all) = pick.as_object_mut() {
            all.remove("box");
            if !both {
                all.remove("point");
            }
        }
    }
    a == b
}

/// The name of the file in our data that keeps what Edit shows for the cabinet `name`.
pub fn blob(name: &str) -> String {
    format!("edit/{}.json", kit::prefix(name))
}

/// What Edit's file for the cabinet `name` keeps (`blob`): its `shown` values and its boards'
/// first words (Side, Top, Drawer...) from their names `bodies`, so the hook knows a board of
/// "Cabinet 2" (made before, no file of its own) is not one of "Cabinet"'s.
pub fn copy<'a>(
    entry: &str,
    params: &Value,
    name: &str,
    bodies: impl Iterator<Item = &'a str>,
) -> Value {
    let mut parts: Vec<&str> = Vec::new();
    for b in bodies {
        let rest = b.strip_prefix(name).and_then(|r| r.strip_prefix(' '));
        if let Some(w) = rest.and_then(|r| r.split(' ').next()) {
            if !parts.contains(&w) {
                parts.push(w);
            }
        }
    }
    let shown = shown(entry, params);
    json!({"entry": entry, "units": params["units"], "shown": shown, "parts": parts})
}

/// Whether a cabinet made by `entry` (`cabinet` or `corner`) takes the Edit field `key`.
/// A Woodwork setting that is not a field of the Cabinet dialog (joinery, hardware, the cut
/// list's): refused, not left out without a word, as Edit changes only what is per cabinet.
pub fn design_wide(entry: &str, params: &Value) -> Result<(), String> {
    let stored = |k: &str| {
        crate::settings::SECTIONS
            .iter()
            .any(|(_, keys)| keys.contains(&k))
    };
    let given = |v: &Value| !v.is_null() && v != "keep";
    let wide: Vec<&String> = (params.as_object().into_iter().flatten())
        .filter(|(k, v)| given(v) && !takes(entry, k) && stored(k))
        .map(|(k, _)| k)
        .collect();
    if wide.is_empty() {
        return Ok(());
    }
    // Woodwork settings' fields the Cabinet dialog has too (material, plinth, ...) come with
    // every Edit from the dialog, so only those it lacks are refused.
    let manifest: Value =
        serde_json::from_str(include_str!("../../plugin.json")).unwrap_or_default();
    let entries = manifest["runtime"]["entries"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let cabinet = entries.iter().find(|e| e["name"] == "cabinet");
    let dialog =
        |k: &str| cabinet.is_some_and(|c| c["input_schema"]["properties"].get(k).is_some());
    match wide.into_iter().find(|k| !dialog(k)) {
        Some(k) => Err(format!(
            "`{k}` is a Woodwork setting, for the whole design: set it in Woodwork settings, then Apply settings to this cabinet"
        )),
        None => Ok(()),
    }
}

pub fn takes(entry: &str, key: &str) -> bool {
    CABINETS.contains(&key)
        || match entry {
            "corner" => CORNER_ONLY.contains(&key),
            _ => BOX_ONLY.contains(&key),
        }
}

/// The Edit dialog's patch for one cabinet made by `entry`, as it is: each field it takes starts
/// at its value (`shown`, the sizes from the design's parameters as `sizes`, in the cabinet's
/// units), the other kind's fields hidden.
pub fn fields(entry: &str, shown: &Map<String, Value>, sizes: &Map<String, Value>) -> Value {
    let mut reply = Map::new();
    for key in CABINETS.iter().chain(&BOX_ONLY).chain(&CORNER_ONLY) {
        let mut value = sizes.get(*key).or(shown.get(*key)).cloned();
        // a file from before Shelf pin holes was a tick box
        if *key == "shelf_pins" {
            value = value.map(|v| json!(v == true || v == "yes"));
        }
        let patch = match (takes(entry, key), value.or_else(|| assumed(key))) {
            (false, _) => json!({"visible": false}),
            (true, Some(v)) => json!({ "default": v }),
            (true, None) => continue,
        };
        reply.insert(key.to_string(), patch);
    }
    // Place is shown in Edit: Auto keeps the cabinet where it is. Along a line, it says so and
    // its line fields start at the cabinet's.
    reply.insert("place".into(), json!({"default": "auto"}));
    if shown
        .get("line")
        .is_some_and(|l| l.as_array().is_some_and(|l| !l.is_empty()))
    {
        reply.insert("place".into(), json!({"default": "line"}));
        // the two pick fields have no default of their own: none picked is `[]`
        for key in crate::LINE_FIELDS {
            let default = shown.get(key).cloned();
            let none = key.ends_with("_line").then(|| json!([]));
            if let Some(default) = default.or(none) {
                reply.insert(key.to_string(), json!({ "default": default }));
            }
        }
    }
    Value::Object(reply)
}

/// What a builder takes for an Edit field a cabinet does not remember (the Edit and Cabinet
/// dialogs' defaults): every field the hook shows needs a value, as a run requires them all.
fn assumed(key: &str) -> Option<Value> {
    Some(match key {
        "top" => json!("full"),
        "shape" => json!("L-shaped"),
        "door_hinge" | "drawers_at" => json!(if key == "door_hinge" { "left" } else { "top" }),
        "corner_doors" | "handles" | "wall_mount" => json!("none"),
        "door_handles" => json!("none"),
        "doors" | "drawers" | "dividers" | "drawer_height" => json!(0),
        "shelves" => json!(1),
        "fronts" => json!("overlay"),
        "front_style" => json!("flat"),
        "handle_position" => json!("auto"),
        "back" => json!("groove"),
        "plinth_type" => json!("board"),
        "sizing" => json!("outside"),
        "shelf_support" => json!("pins"),
        _ => return None,
    })
}

/// Edit's `changes` without the fields at the dialog's own default: for a cabinet whose values
/// the dialog could not show (made before Edit's file), those are taken as unchanged.
// ponytail: a change to exactly the default (Doors 0, say) is lost on that first Edit only
pub fn unshown(changes: &Value) -> Value {
    let default = |key: &str| {
        Some(match key {
            "width" => json!(600),
            "height" => json!(720),
            "depth" => json!(560),
            "return" => json!(900),
            "plinth" => json!("yes"),
            "shelf_pins" => json!(false),
            "labels" => json!("no"),
            "drawer_width" => json!(500),
            "drawer_depth" => json!(450),
            _ => return assumed(key),
        })
    };
    let mut changes = changes.clone();
    if let Some(all) = changes.as_object_mut() {
        all.retain(|k, v| !default(k).is_some_and(|d| same(&d, v)));
    }
    changes
}

/// The changes an Edit run makes to a cabinet made by `entry`: the fields it takes. The dialog
/// sends the other kind's fields too, hidden, at their schema defaults.
pub fn taken(entry: &str, changes: &Value) -> Value {
    let mut changes = changes.clone();
    if let Some(all) = changes.as_object_mut() {
        all.retain(|k, _| k == "selection" || k == DRAWER || takes(entry, k));
    }
    changes
}

/// Whether two values are the same, a number however it is written (`2` and `2.0`), and a
/// value left out the same as no, 0, none or auto (what a builder reads for it).
pub fn same(a: &Value, b: &Value) -> bool {
    let empty = |v: &Value| {
        v.is_null() || v == &json!(false) || v.as_f64() == Some(0.0) || v == "none" || v == "auto"
    };
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => (x - y).abs() < 1e-6,
        _ => a == b || (empty(a) && empty(b)),
    }
}

/// Whether two sizes are the same to what the Edit dialog shows: it rounds them to 1e-4 of
/// the cabinet's unit, so an inch design's height comes back a little different from the
/// design's (#332). Its own tolerance, not `same`'s: that one is for values, and a size the
/// user left as it is comes back rounded.
fn same_size(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => (x - y).abs() < 1e-4,
        _ => same(a, b),
    }
}

/// The values in which merged `params` differ from `base` (`merge` with no changes): an Edit
/// that changes none is not built again.
pub fn changed(params: &Value, base: &Value) -> Vec<String> {
    let (Some(p), Some(b)) = (params.as_object(), base.as_object()) else {
        return vec!["params".into()];
    };
    let mut keys: Vec<&String> = p
        .keys()
        .chain(b.keys())
        .filter(|k| {
            !matches!(
                k.as_str(),
                "_existing" | "_run" | "_own" | "_add" | "_stacked"
            )
        })
        .collect();
    keys.sort();
    keys.dedup();
    // a value left out is what the builder takes for it (the hook shows that)
    let differs = |k: &&String| {
        let at = |m: &Map<String, Value>| m.get(k.as_str()).cloned().or_else(|| assumed(k));
        !same(&at(p).unwrap_or_default(), &at(b).unwrap_or_default())
    };
    keys.into_iter().filter(differs).cloned().collect()
}

/// What a cabinet's component remembers, as `component.metadata.set` takes it: the entry that
/// made it and the values it was made with. Where it was placed and what it was matched to
/// are not part of that.
pub fn remember(entry: &str, params: &Value, name: &str) -> Value {
    let mut params = params.as_object().cloned().unwrap_or_default();
    // The line fields stay (`line`, `start_at`, ...): Apply settings reads the line again.
    for key in [
        "place",
        "match",
        "selection",
        "_match",
        "_existing",
        "_run",
        "_own",
        "_add",
        "_stacked",
        "mode",
        "_line",
    ] {
        params.remove(key);
    }
    params.insert("name".into(), json!(name));
    json!({ KEY: {"entry": entry, "version": env!("CARGO_PKG_VERSION"), "params": params} })
}

/// The entry and the values to build a cabinet again with: what it `remembered`, its sizes as
/// they are in the design now, and the fields of the Edit dialog that were filled in.
/// `design` is `document.inspect`'s reply. `_existing` in the result tells `Kit` which
/// parameters the design already has, in mm.
pub fn merge(
    remembered: &Value,
    changes: &Value,
    design: &Value,
) -> Result<(String, Value), String> {
    let (Some(entry), Some(params)) = (
        remembered["entry"].as_str(),
        remembered["params"].as_object(),
    ) else {
        return Err("it does not remember how it was made: only a cabinet made by Woodwork 0.1.7 or later can be edited".into());
    };
    let mut params = params.clone();
    let scale = if params.get("units") == Some(&json!("in")) {
        25.4
    } else {
        1.0
    };
    let prefix = kit::prefix(params["name"].as_str().unwrap_or_default());
    let mut existing = Map::new();
    let mut run = Map::new();
    let mut own = Map::new();
    // the height the design has, and the expression it has it by
    let mut designed = Value::Null;
    let mut expression = None;
    for key in SIZES {
        let id = format!("{prefix}_{key}");
        let all = design["params"].as_array().into_iter().flatten();
        let found = all.into_iter().find(|p| p["name"] == id.as_str());
        if let Some(mm) = found.and_then(|p| p["value"].as_f64()) {
            // the reveal is a mm field whatever the cabinet's unit
            let scale = if key == "reveal" { 1.0 } else { scale };
            // The finger width of 0 is "as wide as the boards are thick": the parameter is
            // then the thickness, not a width of its own (#333). Its expression says which
            // it is: the auto and a width of the same size are different choices.
            // ponytail: the mode is read from the expression's text: a parameter written by
            // hand that means the thickness in another way is classified as a fixed width,
            // though it keeps its own expression and follows the thickness as that says
            let mm = match key {
                "finger_width"
                    if found.is_some_and(|p| p["expression"] == format!("{prefix}_thickness")) =>
                {
                    0.0
                }
                _ => mm,
            };
            params.insert(key.into(), json!((mm / scale * 1e6).round() / 1e6));
            existing.insert(key.into(), json!(mm));
        }
        if key == "height" {
            designed = params.get("height").cloned().unwrap_or_default();
            expression = found.and_then(|p| p["expression"].as_str());
        }
    }
    // The fastener counts only tell `Kit` that the cabinet has them (`joint::COUNTS`).
    for key in crate::joint::COUNTS {
        let id = format!("{prefix}_{key}");
        let all = design["params"].as_array().into_iter().flatten();
        let found = all.into_iter().find(|p| p["name"] == id.as_str());
        if let Some(v) = found.and_then(|p| p["value"].as_f64()) {
            existing.insert(key.into(), json!(v));
        }
    }
    let mixed = |p: &Map<String, Value>| {
        let count = |key: &str| p.get(key).and_then(Value::as_f64).unwrap_or(0.0);
        count("drawers") > 0.0 && count("doors") > 0.0
    };
    let was_mixed = mixed(&params);
    let was_height = params.get("drawer_height").cloned().unwrap_or(json!(0));
    // what the cabinet is before this edit, for a drawer stack made from its drawers (#393)
    let before = Value::Object(params.clone());
    for (key, value) in changes.as_object().into_iter().flatten() {
        // `selection` is the dialog's field: which cabinet, not a change to it; the Drawers
        // function's change is to the stack, below
        if value.is_null() || value == "keep" || key == "selection" {
            continue;
        }
        // the entries a field is for, and how a message calls them
        let only = |entries: &[&str], kind: &str| match entries.contains(&entry) {
            true => Ok(()),
            false => Err(format!("`{key}` is only for a {kind}")),
        };
        if key == DRAWER {
            only(&["cabinet"], "box cabinet")?;
            continue;
        }
        let cabinets = ["cabinet", "corner"];
        let (to, value) = match key.as_str() {
            "shelf_pins" | "labels" => {
                only(&cabinets, "cabinet")?;
                (key.as_str(), json!(value == "yes" || value == true))
            }
            k if CABINETS.contains(&k) => {
                only(&cabinets, "cabinet")?;
                (k, value.clone())
            }
            k if BOX_ONLY.contains(&k) => {
                only(&["cabinet"], "box cabinet")?;
                (k, value.clone())
            }
            "return" => {
                only(&["corner"], "corner cabinet")?;
                (key.as_str(), value.clone())
            }
            k if crate::LINE_FIELDS.contains(&k) => {
                only(&cabinets, "cabinet")?;
                (k, value.clone())
            }
            "shape" | "corner_doors" => {
                only(&["corner"], "corner cabinet")?;
                if value == "box" {
                    return Err("a corner cabinet stays a corner cabinet".into());
                }
                (key.strip_prefix("corner_").unwrap_or(key), value.clone())
            }
            _ => return Err(format!("`{key}` cannot be edited: what is not per cabinet is Woodwork settings', for new cabinets and Apply settings")),
        };
        params.insert(to.into(), value);
    }
    // Beside doors a drawer height of 0 was kept as 150 mm: without the doors, back to 0 (all
    // alike) unless the edit gives another one than the dialog showed.
    let kept = changes["drawer_height"].is_null() || same(&changes["drawer_height"], &was_height);
    if was_mixed && !mixed(&params) && kept {
        params.insert("drawer_height".into(), json!(0));
    }
    stack(&mut params, &before, changes, scale)?;
    // Holes drilled by the Joinery function of 0.2.0 and before (`joinery` beside the values):
    // the same kind of joint at build, unless the edit or the cabinet chose one.
    let method = |p: &Map<String, Value>| {
        p.get("joints").and_then(Value::as_str).unwrap_or("none") != "none"
    };
    let asked = changes["joints"].as_str().is_some_and(|m| m != "keep");
    if let Some(kind) = remembered["joinery"]
        .as_str()
        .filter(|_| !method(&params) && !asked)
    {
        let joints = if kind == "dowel" {
            "dowels"
        } else {
            "confirmat"
        };
        params.insert("joints".into(), json!(joints));
    }
    // The run's shared parameter the height follows (#137, #332): the design's expression names
    // it, so a cabinet of a run keeps following it when a base lowers the height. Not when the
    // height was given another value (Edit): that cabinet leaves the run, as it does today.
    // ponytail: the run's owner leaves the run when a base lowers its height: its parameter is
    // the line's expression, so the group's parameter drives the matched members only.
    // The height's own expression, the one the user wrote (#346): a base that keeps the overall
    // height lowers the height, and the expression follows, less what the base took off.
    if let Some(expression) = expression {
        let lift = params
            .get("base_lift")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let height = params.get("height").cloned().unwrap_or_default();
        if same_size(&height, &designed) {
            if let Some(group) = kit::group(expression, design, lift) {
                run.insert("height".into(), json!(group));
            } else if let Some(kept) = kit::own(expression, lift) {
                // The plugin's own term is not in the expression the design has (`kit::own`
                // kept it whole): the expression was rewritten, so the term the plugin wrote
                // cannot be told from the user's own. The expression is derived from the
                // height the cabinet was made with, the height without the base (#346).
                let kept = match kept == expression.trim() {
                    true => kit::derived(expression, lift),
                    false => kept,
                };
                own.insert("height".into(), json!(kept));
            }
        }
    }
    params.insert("_existing".into(), Value::Object(existing));
    if !run.is_empty() {
        params.insert("_run".into(), Value::Object(run));
    }
    if !own.is_empty() {
        params.insert("_own".into(), Value::Object(own));
    }
    Ok((entry.into(), Value::Object(params)))
}

/// The Drawers function (#393), applied to the cabinet's `drawer_stack`, bottom up: `action`
/// `change` (the picked drawer's height and kind), `above` or `below` it (a new drawer next to
/// it), `remove` (the picked one; those above move down) or `top` (a new drawer on top, with
/// the cabinet picked too). `pick` is the picked board, `<Cabinet> Drawer <n> ...`; `front` is in
/// the cabinet's unit. A cabinet without a stack gets the one its Drawers and Drawer front height
/// give, as it is `before` this edit. `_add` tells the build which drawer is new or changed, for
/// its refusals, and `_stacked` that the run says the stack; the stack replaces Drawers, which
/// follows its count.
fn stack(
    params: &mut Map<String, Value>,
    before: &Value,
    changes: &Value,
    scale: f64,
) -> Result<(), String> {
    let Some(op) = changes.get(DRAWER).filter(|v| v.is_object()) else {
        // a Drawers changed beside a stack changes nothing: the stack's count stays
        if let Some(n) = params
            .get("drawer_stack")
            .and_then(Value::as_array)
            .map(Vec::len)
        {
            params.insert("drawers".into(), json!(n));
        }
        return Ok(());
    };
    let action = op["action"].as_str().unwrap_or("top");
    let name = params["name"].as_str().unwrap_or_default().to_string();
    let picked: Option<usize> = (op["pick"].as_str())
        .and_then(|b| b.strip_prefix(&format!("{name} Drawer ")))
        .and_then(|rest| rest.split(' ').next()?.parse().ok());
    let mut stack = match params.get("drawer_stack").and_then(Value::as_array) {
        Some(stack) => stack.clone(),
        None => (crate::cabinet::fronts(before)?.into_iter())
            .map(|(front, _)| json!({"front": (front * 1e6).round() / 1e6, "kind": "box"}))
            .collect(),
    };
    let n = stack.len();
    let at = match (action, picked) {
        ("top", _) => n,
        (_, None) => {
            return Err(format!(
                "{}: pick a board of a drawer (its front, a side or the bottom); with the cabinet picked, Add on top",
                match action {
                    "change" => "Change",
                    "above" => "Add above",
                    "below" => "Add below",
                    _ => "Remove",
                }
            ))
        }
        (_, Some(k)) if k == 0 || k > n => {
            return Err(format!("drawer {k} is not one of the cabinet's {n} drawers"))
        }
        (_, Some(k)) => k - 1,
    };
    match action {
        "remove" => drop(stack.remove(at)),
        "change" | "above" | "below" | "top" => {
            let kind = match op["kind"].as_str().unwrap_or("box") {
                k @ ("box" | "sled") => k,
                _ => return Err("Kind must be box or sled".into()),
            };
            // ponytail: Runner pitch (#383) rounds `front` up to whole pitches here, when merged
            let front = op["front"].as_f64().unwrap_or(0.0) * scale;
            kit::check(front > 0.0, "Front height: give the drawer's front height")?;
            let i = match action {
                "change" => {
                    stack.remove(at);
                    at
                }
                "above" => at + 1,
                _ => at,
            };
            kit::check(
                stack.len() < 8,
                "the cabinet has 8 drawers, the most it takes: remove one first",
            )?;
            stack.insert(i, json!({"front": front, "kind": kind}));
            params.insert("_add".into(), json!(i));
        }
        _ => return Err("action must be change, above, below, remove or top".into()),
    }
    params.insert("drawers".into(), json!(stack.len()));
    params.insert("drawer_stack".into(), Value::Array(stack));
    // the run says the stack it made (`rebuild`, from its own final values)
    params.insert("_stacked".into(), json!(true));
    Ok(())
}

/// Where a cabinet's component stands, from `component.list`'s reply: the component it is in,
/// its placement there as `occurrence.move` takes it in `to_matrix`, and whether it is grounded.
pub fn placement(tree: &Value, name: &str) -> Result<(Value, Value, bool), String> {
    let components = tree["components"].as_array().into_iter().flatten();
    let occurrence = components
        .filter(|c| c["name"] == name)
        .find_map(|c| c["occurrences"].get(0))
        .ok_or(format!("`{name}` has no component"))?;
    // The list gives the placement with its translation in the last row; the move wants it
    // in the last column.
    let at = |row: usize, column: usize| occurrence["transform"][column][row].clone();
    let rows: Vec<Vec<Value>> = (0..3).map(|r| (0..4).map(|c| at(r, c)).collect()).collect();
    let grounded = occurrence["grounded"].as_bool().unwrap_or(true);
    Ok((occurrence["parent"].clone(), json!(rows), grounded))
}

/// The links a cabinet is part of, from `component.list`'s and `joint.list`'s replies: each
/// joint called `<cabinet> link` with `name`'s occurrence on one side, and whether it is the
/// cabinet's own, the one that holds it to the cabinet it stands against (its second side).
pub fn links(tree: &Value, joints: &Value, name: &str) -> Vec<(String, bool)> {
    let components = tree["components"].as_array().into_iter().flatten();
    let id = components
        .filter(|c| c["name"] == name)
        .find_map(|c| c["occurrences"].get(0))
        .map(|o| &o["id"]);
    let all = joints["joints"].as_array().into_iter().flatten();
    all.filter(|j| Some(&j["a"]) == id || Some(&j["b"]) == id)
        .filter_map(|j| Some((j["name"].as_str()?, Some(&j["b"]) == id)))
        .filter(|(joint, _)| joint.ends_with(" link"))
        .map(|(joint, own)| (joint.to_string(), own))
        .collect()
}

/// The cabinets that are held to `name` by a link.
pub fn hanging(tree: &Value, joints: &Value, name: &str) -> Vec<String> {
    let others = links(tree, joints, name).into_iter().filter(|l| !l.1);
    others
        .filter_map(|l| l.0.strip_suffix(" link").map(String::from))
        .collect()
}

/// Which of `bodies` have which material, from `inspect.measure`'s reply: so boards that got
/// another material than the rest keep it.
pub fn materials(measure: &Value, bodies: &[String]) -> BTreeMap<String, Vec<String>> {
    let mut by_material: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for body in measure["bodies"].as_array().into_iter().flatten() {
        let (Some(name), Some(material)) = (body["name"].as_str(), body["material"].as_str())
        else {
            continue;
        };
        if material != "Default" && bodies.iter().any(|b| b == name) {
            by_material
                .entry(material.into())
                .or_default()
                .push(name.into());
        }
    }
    by_material
}

#[cfg(test)]
mod tests;
