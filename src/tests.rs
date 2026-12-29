use super::*;

/// The commands a run of `entry` calls, against an app that answers every command with `{}`.
fn calls(entry: &str) -> Vec<String> {
    let mut called = Vec::new();
    let mut run = |command: &str, _: Value| {
        called.push(command.to_string());
        Ok(json!({}))
    };
    let _ = execute(entry, &json!({}), &mut run);
    called
}

#[test]
fn a_run_that_builds_a_cabinet_frames_the_model() {
    for entry in ["cabinet", "corner"] {
        let called = calls(entry);
        // Fit frames the selection, so it is cleared first.
        assert_eq!(
            called[called.len() - 2..],
            ["select.clear", "view.fit"],
            "{entry}"
        );
        assert_eq!(called.iter().filter(|c| *c == "view.fit").count(), 1);
    }
    // Camera `leave` in Woodwork settings: cleared, not framed.
    let mut called = Vec::new();
    let mut run = |command: &str, _: Value| {
        called.push(command.to_string());
        Ok(json!({"document": {"settings": {"camera": "leave"}}}))
    };
    let _ = execute("cabinet", &json!({}), &mut run);
    // read once, after the design's units: it also holds the design-wide joinery and hardware
    assert_eq!(called[..2], ["_units", "storage.get"]);
    assert_eq!(called.last().unwrap(), "select.clear");
    // Material and the cut list change nothing worth framing.
    assert!(!calls("material").contains(&"view.fit".to_string()));
    assert!(!calls("cutlist").contains(&"view.fit".to_string()));
}

#[test]
fn a_design_with_only_the_users_own_bodies_is_listed_and_names_them() {
    // #340: a design whose bodies are none of Woodwork's own has no boards to list, but the
    // bodies it left out are named, so that nothing disappears without notice.
    let body =
        |name: &str| json!({"name": name, "bbox": {"min": [0, 0, 0], "max": [300, 200, 18]}});
    let mut run = |command: &str, _: Value| {
        Ok(match command {
            "inspect.measure" => {
                json!({"bodies": [body("Table saw"), body("Fridge Front")]})
            }
            "document.inspect" => json!({"units": "mm"}),
            _ => json!({}),
        })
    };
    let reply = execute("cutlist", &json!({}), &mut run).unwrap();
    // no boards, and the bodies left out are named
    assert_eq!(reply["boards"], 0);
    assert_eq!(reply["parts"], json!([]));
    assert_eq!(reply["left_out"], json!(["Table saw", "Fridge Front"]));
    assert_eq!(
        reply["message"],
        "2 bodies left out of the cut list: Table saw, Fridge Front"
    );
}

#[test]
fn drawing_fills_in_ids_and_replaces_the_old_sheet() {
    let side = |name: &str, x: f64| {
        json!({"name": name, "volume_mm3": 18.0 * 560.0 * 720.0,
        "bbox": {"min": [x, -280, 0], "max": [x + 18.0, 280, 720]}})
    };
    let run_with = |drawings: Value, noted: Value| {
        let mut called: Vec<(String, Value)> = Vec::new();
        let mut views = 0;
        let mut run = |command: &str, args: Value| {
            called.push((command.to_string(), args));
            Ok(match command {
                "inspect.measure" => {
                    json!({"bodies": [side("Base Side L", -300.0), side("Base Side R", 282.0)]})
                }
                "component.list" => json!({"components": [{"id": 0, "occurrences": []},
                    {"id": 3, "name": "Base", "occurrences": [{"id": 4, "parent": 0}]}]}),
                "drawing.list" => drawings.clone(),
                "drawing.open" | "drawing.create" => json!({"sources": [{"id": "src"}],
                    "sheets": [{"id": "old", "name": "Base", "title_block": {"cells": [{"name": "mass"}]}}],
                    "properties": {drawing::KEY: noted}}),
                "drawing.sheet.add" => json!({"sheet": "new", "sheets": []}),
                "drawing.view.base" | "drawing.view.projected" => {
                    views += 1;
                    json!({"view": format!("v{views}"), "sheet": "new"})
                }
                _ => json!({}),
            })
        };
        let reply = execute("drawing", &json!({"scope": "all"}), &mut run);
        (called, reply)
    };
    let woodwork = json!({"drawings": [{"id": "d1", "name": "Woodwork"}]});
    let (called, reply) = run_with(woodwork.clone(), json!({"old": "0", "deleted": "1"}));
    assert_eq!(
        reply.unwrap(),
        json!({"drawing": "Woodwork", "sheets": ["Base"], "remaining": [], "message": "Drew 1 sheet"})
    );
    let find = |command: &str| called.iter().find(|c| c.0 == command).unwrap().1.clone();
    assert_eq!(find("drawing.open"), json!({"drawing": "d1"}));
    // in the design's units (mm here), whatever the drawing was set to
    assert_eq!(
        find("drawing.set"),
        json!({"units": "mm", "length_format": "decimal"})
    );
    assert_eq!(
        find("drawing.sheet.add")["documents"],
        json!({"source": "src", "component": 3})
    );
    // its title block without the cells that weigh the cabinet
    assert_eq!(
        find("drawing.sheet.add")["title_block"],
        json!({"cells": []})
    );
    assert_eq!(find("drawing.view.base")["sheet"], "new");
    assert_eq!(find("drawing.view.projected")["parent"], "v1");
    let right = called
        .iter()
        .rfind(|c| c.0 == "drawing.dimension.add")
        .unwrap();
    assert_eq!(right.1["view"], "v2");
    // the old sheet goes once the new one is drawn, the new one's fingerprint is noted (the
    // old sheet's dropped), and the drawing is closed
    let names: Vec<&str> = called.iter().map(|c| c.0.as_str()).collect();
    assert_eq!(
        names[names.len() - 4..],
        [
            "drawing.note.add",
            "drawing.sheet.delete",
            "drawing.properties.set",
            "drawing.close"
        ]
    );
    assert_eq!(
        called[names.len() - 3].1,
        json!({"sheet": "old", "contents": "delete"})
    );
    let noted = find("drawing.properties.set");
    assert_eq!(noted["key"], drawing::KEY);
    let print = noted["value"]["new"].clone();
    assert_eq!(noted["value"], json!({"new": print}));
    // Drawn again with that fingerprint on its sheet: up to date, nothing drawn.
    let (called, reply) = run_with(woodwork, json!({"old": print}));
    let reply = reply.unwrap();
    assert_eq!(reply["sheets"], json!([]));
    assert_eq!(reply["remaining"], json!([]));
    assert_eq!(reply["message"], "All sheets were up to date");
    assert!(!called.iter().any(|c| c.0 == "drawing.sheet.add"));
    let kept = called
        .iter()
        .find(|c| c.0 == "drawing.properties.set")
        .unwrap();
    assert_eq!(kept.1["value"], json!({"old": print}));
    // no drawing yet: one is made, and its empty first sheet deleted
    let (called, _) = run_with(json!({"drawings": []}), json!(null));
    let created = called.iter().find(|c| c.0 == "drawing.create").unwrap();
    assert_eq!(created.1["units"], "mm");
    assert!(!called.iter().any(|c| c.0 == "drawing.open"));
    // nothing to draw, or a scope we do not know
    assert_eq!(
        calls("drawing").last().map(String::as_str),
        Some("inspect.measure")
    );
    let mut run = |_: &str, _: Value| Ok(json!({}));
    let err = execute("drawing", &json!({"scope": "every"}), &mut run).unwrap_err();
    assert_eq!(err, "scope must be selected or all");
    let err = execute("drawing", &json!({"scope": "all"}), &mut run).unwrap_err();
    assert_eq!(err, "the design has no cabinets");
}

#[test]
fn drawing_every_cabinet_stops_before_the_command_limit() {
    // 25 cabinets of 11 commands a sheet: 22 fit after the 7 that read and open, and the 3
    // that end the run.
    let n = 25;
    let side = |name: String, x: f64| {
        json!({"name": name, "volume_mm3": 18.0 * 560.0 * 720.0,
        "bbox": {"min": [x, -280, 0], "max": [x + 18.0, 280, 720]}})
    };
    let bodies: Vec<Value> = (0..n)
        .flat_map(|i| {
            let x = i as f64 * 600.0;
            [
                side(format!("C{i} Side L"), x),
                side(format!("C{i} Side R"), x + 582.0),
            ]
        })
        .collect();
    let components: Vec<Value> = (0..n)
        .map(|i| json!({"id": i + 1, "name": format!("C{i}"), "occurrences": [{"id": 100 + i, "parent": 0}]}))
        .chain([json!({"id": 0, "occurrences": []})])
        .collect();
    let mut count = 0;
    let mut run = |command: &str, _: Value| {
        count += 1;
        Ok(match command {
            "inspect.measure" => json!({ "bodies": bodies }),
            "component.list" => json!({ "components": components }),
            "drawing.create" => json!({"sources": [{"id": "src"}], "sheets": []}),
            "drawing.sheet.add" => json!({"sheet": format!("s{count}")}),
            _ => json!({}),
        })
    };
    let reply = execute("drawing", &json!({"scope": "all"}), &mut run).unwrap();
    assert_eq!(reply["sheets"].as_array().unwrap().len(), 22);
    assert_eq!(reply["remaining"], json!(["C22", "C23", "C24"]));
    assert_eq!(
        reply["message"],
        "Drew 22 of 25 sheets; run Drawing again for the rest"
    );
    assert!(count <= 256, "{count}");
}

#[test]
fn a_panel_is_made_in_its_cabinet_and_kept() {
    let side = |name: &str, x: f64| {
        json!({"name": name, "material": "Oak", "volume_mm3": 18.0 * 560.0 * 720.0,
        "bbox": {"min": [x, -280, 0], "max": [x + 18.0, 280, 720]}})
    };
    // A on the origin, B held to its right side
    let run_with = |params: Value| {
        let mut called: Vec<(String, Value)> = Vec::new();
        let mut run = |command: &str, args: Value| {
            called.push((command.to_string(), args.clone()));
            Ok(match command {
                "document.inspect" => json!({"selection": [{"name": "A Side L"}],
                    "params": [{"name": "A_thickness", "value": 18.0}]}),
                "inspect.measure" => {
                    json!({"bodies": [side("A Side L", -300.0), side("A Side R", 282.0)]})
                }
                "component.list" => json!({"components": [
                    {"id": 1, "name": "A", "occurrences": [{"id": 2, "parent": 0}]},
                    {"id": 3, "name": "B", "occurrences": [{"id": 4, "parent": 0}]}]}),
                "joint.list" => json!({"joints": [{"name": "B link", "a": 2, "b": 4}]}),
                "component.metadata" if args["component"] == "B" => {
                    json!({"metadata": {edit::KEY: {"link": {"to": "A", "place": "right"}}}})
                }
                "component.metadata" => json!({"metadata": {edit::KEY: {"entry": "cabinet",
                    "params": {"name": "A"}, "panels": [{"kind": "end", "side": "left"}]}}}),
                _ => json!({}),
            })
        };
        let reply = execute("panel", &params, &mut run);
        (called, reply)
    };
    let (_, reply) = run_with(json!({"kind": "end", "side": "right"}));
    assert_eq!(
        reply.unwrap_err(),
        "`A` has a cabinet against its right: a panel there would stand in it"
    );
    // on Auto by the picked Side L: made inside A, in the Side L's material, and remembered
    // in place of an old one on that side whose boards were deleted
    let (called, reply) = run_with(json!({"kind": "end", "side": "auto"}));
    assert_eq!(
        reply.unwrap(),
        json!({"cabinet": "A", "side": "left", "bodies": ["A End panel L"]})
    );
    let names: Vec<&str> = called.iter().map(|c| c.0.as_str()).collect();
    let at = |c: &str| names.iter().position(|n| *n == c).unwrap();
    assert!(at("component.activate") < at("solid.box"));
    let find = |command: &str| called.iter().find(|c| c.0 == command).unwrap().1.clone();
    assert_eq!(find("material.assign")["material"], "Oak");
    let kept = &find("component.metadata.set")["values"][edit::KEY];
    let extras = kept["extras"].as_array().unwrap();
    assert_eq!(extras.len(), 1);
    assert_eq!(extras[0]["entry"], "panel");
    assert_eq!(extras[0]["params"]["kind"], "end");
    assert_eq!(extras[0]["params"].get("unit"), None);
    assert!(kept.get("panels").is_none(), "{kept}");
    // a cabinet placed against a side that carries a panel stands beyond it, not linked
    let mut moved = json!(null);
    let mut run = |command: &str, args: Value| {
        if command == "occurrence.move" {
            moved = args;
        }
        Ok(match command {
            "document.inspect" => json!({"selection": [{"name": "A Side R"}]}),
            "inspect.measure" => json!({"bodies": [side("A Side L", -300.0),
                side("A Side R", 282.0), side("A End panel R", 300.0)]}),
            _ => json!({}),
        })
    };
    let reply = execute("cabinet", &json!({"place": "right"}), &mut run).unwrap();
    assert_eq!(
        (&reply["placed"], &reply["linked"]),
        (&json!("right of A"), &json!(false))
    );
    assert_eq!(moved["translate"][0], json!(318.0 + 300.0));
}

/// An empty design set to inches, as the commands a new cabinet or a dialog asks answer; what
/// was sent goes to `sent`.
fn inch_design(
    sent: &mut Vec<(String, Value)>,
) -> impl FnMut(&str, Value) -> Result<Value, String> + '_ {
    |command, args| {
        sent.push((command.to_string(), args));
        Ok(match command {
            "_units" => json!("in"),
            "storage.get" => json!({"document": null, "blobs": []}),
            "document.inspect" => json!({"units": "in", "params": [], "bodies": []}),
            _ => json!({}),
        })
    }
}

#[test]
fn a_cabinet_in_an_inch_design_is_made_in_clean_inches() {
    // #408: the dialog gives mm; what goes to the design's parameters is round inches, also
    // the sizes no dialog field gave, from the settings
    let mut sent = Vec::new();
    let params = json!({"width": 609.6, "height": 723.9, "depth": 558.8, "thickness": 19.05,
        "doors": 1, "reveal": 2.38125});
    let mut run = inch_design(&mut sent);
    execute("cabinet", &params, &mut run).unwrap();
    drop(run);
    let found = |name: &str| {
        let of = |c: &&(String, Value)| c.0 == "parameters.add" && c.1["name"] == name;
        sent.iter().find(of).map(|c| c.1["expression"].clone())
    };
    for (name, expression) in [
        ("Cabinet_width", "24 in"),
        ("Cabinet_height", "28.5 in"),
        ("Cabinet_thickness", "0.75 in"),
        ("Cabinet_reveal", "0.09375 in"),
        ("Cabinet_plinth", "4 in"),
        ("Cabinet_joint_spacing", "10 in"),
        ("Cabinet_back_thickness", "0.25 in"),
    ] {
        assert_eq!(found(name), Some(json!(expression)), "{name}");
    }
    // the design notes that it started in inches
    let note = sent.iter().find(|c| c.0 == "storage.patch").unwrap();
    assert_eq!(note.1, json!({"patch": {"defaults": "in"}}));
}

#[test]
fn an_inch_design_with_older_cabinets_keeps_the_metric_defaults() {
    // Cabinets from before 0.5.0 have no file of ours: the design's bodies say they are there
    // (`_made`). Nothing is noted, so Apply settings leaves their sizes, and Woodwork settings
    // does not offer other ones.
    let mut noted = false;
    let mut run = |command: &str, args: Value| {
        noted |= command == "storage.patch";
        match command {
            "_made" => Ok(json!(true)),
            _ => inch_design(&mut Vec::new())(command, args),
        }
    };
    let plinth = dialog("settings-plinth", &json!({}), &mut run).unwrap();
    assert_eq!(plinth["plinth"]["default"], 100.0);
    execute("cabinet", &json!({"width": 609.6}), &mut run).unwrap();
    assert!(!noted);
}

#[test]
fn a_remembered_size_outside_its_field_leaves_the_others() {
    // The app drops the hook's whole reply for one default outside its field's bounds: the
    // worktop would be made again as a new one, or an edited cabinet at 600 x 720.
    let kept = json!({"name": "Bench", "units": "in", "thickness": 1.5, "stock_depth": 610,
        "stock_length": 11.81, "front_overhang": 1});
    let mut run = |command: &str, _: Value| {
        Ok(match command {
            "_units" => json!("in"),
            "storage.get" => json!({"blobs": [{"name": "worktop/Bench.json"}]}),
            "document.inspect" => json!({"bodies": ["Bench"]}),
            "_get_blob" => kept.clone(),
            _ => json!({}),
        })
    };
    let values = json!({"selection": [{"type": "body", "name": "Bench"}]});
    let reply = dialog("worktop", &values, &mut run).unwrap();
    let default = |key: &str| reply[key]["default"].clone();
    assert_eq!(default("name"), "Bench");
    assert_eq!(default("thickness"), 38.1);
    assert_eq!(default("front_overhang"), 25.4);
    assert_eq!(
        [default("stock_depth"), default("stock_length")],
        [5000.0, 300.0]
    );
    // and the field says so, in the design's units
    let hint = |key: &str| reply[key]["hint"].as_str().unwrap_or_default().to_string();
    assert_eq!(
        hint("stock_depth"),
        "It was 610 in, over the most this field takes (196.85 in): a run makes it that"
    );
    assert!(hint("stock_length").starts_with("It was 11.81 in, under the least"));
    assert_eq!(hint("thickness"), "");
    // Edit: a cabinet's height from the design's parameters
    let shown = json!({"entry": "cabinet", "shown": {"width": 700, "height": 900}});
    let mut run = |command: &str, _: Value| {
        Ok(match command {
            "storage.get" => json!({"blobs": [{"name": "edit/A.json"}]}),
            "_get_blob" => shown.clone(),
            "_params" => json!({"A_height": 6000}),
            _ => json!({}),
        })
    };
    let values = json!({"mode": "edit", "selection": [{"type": "body", "name": "A Top"}]});
    let reply = dialog("cabinet", &values, &mut run).unwrap();
    assert_eq!(reply["height"]["default"], 5000.0);
    assert_eq!(reply["width"]["default"], 700);
    let hint = reply["height"]["hint"].as_str().unwrap();
    assert!(hint.starts_with("It was 6000 mm, over the most"), "{hint}");
    // after the hint the field has
    let mut reply = json!({"height": {"default": 6000, "hint": "Match selected takes it from A"}});
    units::within("cabinet", &mut reply);
    let hint = reply["height"]["hint"].as_str().unwrap();
    assert!(
        hint.starts_with("Match selected takes it from A. It was 6000 mm"),
        "{hint}"
    );
}

#[test]
fn the_dialogs_of_an_inch_design_start_at_round_inches() {
    let ask = |entry: &str, values: Value| {
        let mut sent = Vec::new();
        let mut run = inch_design(&mut sent);
        dialog(entry, &values, &mut run).unwrap()
    };
    let cabinet = ask("cabinet", json!({"mode": "new", "shape": "box"}));
    assert_eq!(cabinet["width"]["default"], 609.6);
    assert_eq!(cabinet["thickness"]["default"], 19.05);
    assert_eq!(cabinet["reveal"]["default"], 2.38125);
    let corner = ask("cabinet", json!({"mode": "new", "shape": "L-shaped"}));
    assert_eq!(corner["width"]["default"], 914.4);
    assert_eq!(ask("panel", json!({}))["width"]["default"], 50.8);
    assert_eq!(ask("drawers", json!({}))["front"]["default"], 139.7);
    assert_eq!(ask("base", json!({}))["caster_height"]["default"], 101.6);
    let worktop = ask("worktop", json!({"construction": "solid"}));
    assert_eq!(worktop["thickness"]["default"], 38.1);
    assert_eq!(worktop["front_overhang"]["default"], 38.1);
    let settings = ask("settings-plinth", json!({}));
    assert_eq!(settings["plinth"]["default"], 101.6);
    // a hint names its sizes in inches, and is about the values the dialog shows (the hook
    // gets an untouched field's default in mm)
    let values = json!({"mode": "new", "shape": "box", "width": 600, "height": 720,
        "depth": 560, "thickness": 18, "reveal": 10});
    let hint = ask("cabinet", values)["reveal"]["hint"].clone();
    let hint = hint.as_str().unwrap();
    assert!(hint.contains("0.02 to 0.236 in"), "{hint}");
}

#[test]
fn a_refusal_in_an_inch_design_is_in_inches() {
    let mut sent = Vec::new();
    let mut run = inch_design(&mut sent);
    let error = execute("cabinet", &json!({"thickness": 60}), &mut run).unwrap_err();
    assert!(error.contains("0.118 to 1.969 in"), "{error}");
}

#[test]
fn settings_patch_then_show_and_the_hook_names_our_data() {
    // the internal entry and every section's (Doors since #211)
    for entry in [
        "settings",
        "settings-fronts",
        "settings-doors",
        "settings-display",
    ] {
        assert_eq!(
            calls(entry),
            [
                "_units",
                "storage.get",
                "storage.patch",
                "storage.get",
                "material.list",
                "_user_get"
            ],
            "{entry}"
        );
    }
    let mut asked = Vec::new();
    let mut run = |command: &str, args: Value| {
        asked.push(json!([command, args]));
        Ok(json!({"document": {"settings": {"material": "MDF"}}}))
    };
    let reply = dialog("cabinet", &json!({}), &mut run).unwrap();
    // the design's units, our data, then the body names for Match selected
    assert_eq!(asked[1], json!(["storage.get", {"plugin": "woodwork"}]));
    assert_eq!(asked[2][0], "document.inspect");
    // and the user's own boards for the Material list (#416)
    assert_eq!(asked[3], json!(["_user_get", {"key": "materials"}]));
    // and the hardware for the item fields (#496)
    assert_eq!(asked[4], json!(["_user_get", {"key": "hardware"}]));
    assert_eq!(asked.len(), 5);
    assert_eq!(
        reply["hinge"]["choices"][0],
        json!({"const": "Hinge, 35 mm cup", "title": "Hinge, 35 mm cup"})
    );
    assert_eq!(reply["material"]["default"], "MDF");
    assert_eq!(
        reply["material"]["choices"][1],
        json!({"const": "MDF", "title": "MDF"})
    );
    assert_eq!(reply["match"], json!({"visible": false}));
}

#[test]
fn a_selected_sketch_line_sets_place_line_and_the_line_in_the_hook() {
    // #212: the design's selection, a sketch line: Place Along a line, on it
    let mut run = |command: &str, _: Value| {
        Ok(match command {
            "document.inspect" => json!({"bodies": ["A Side L"], "selection": [
                {"type": "sketch_curve", "sketch": 2, "id": "l1"}]}),
            _ => json!({}),
        })
    };
    let reply = dialog("cabinet", &json!({"mode": "new"}), &mut run).unwrap();
    assert_eq!(reply["place"], json!({"default": "line"}));
    let pick = json!({"type": "external_sketch_curve", "sketch": 2, "id": "l1"});
    assert_eq!(reply["line"], json!({"default": [pick]}));
    assert_eq!(reply["height_line"], json!({"default": []}));
    assert_eq!(reply["depth_line"], json!({"default": []}));
    // a cabinet's board selected: no answer for Place, so it stays Auto
    let mut run = |command: &str, _: Value| {
        Ok(match command {
            "document.inspect" => {
                json!({"bodies": ["A Side L"], "selection": [{"name": "A Side L"}]})
            }
            _ => json!({}),
        })
    };
    let reply = dialog("cabinet", &json!({"mode": "new"}), &mut run).unwrap();
    assert!(
        reply.get("place").is_none() && reply.get("line").is_none(),
        "{reply}"
    );
}

#[test]
fn the_edit_hook_reads_body_names_and_the_picked_cabinets_and_never_fails() {
    let mut asked = Vec::new();
    let mut run = |command: &str, args: Value| {
        asked.push(json!([command, args]));
        Ok(
            json!({"bodies": ["C Side L"], "params": [{"name": "C_return"}],
                  "selection": [{"type": "body", "name": "C Side L"}]}),
        )
    };
    let reply = dialog("edit", &json!({}), &mut run).unwrap();
    // the design's selection (the field is empty), our files (none here), so only the other
    // kind hidden
    assert_eq!(
        asked,
        [
            json!(["_units", {}]),
            json!(["_selection", {}]),
            json!(["storage.get", {"plugin": "woodwork"}]),
            json!(["document.inspect", {"bodies": "names", "timeline": false}])
        ]
    );
    assert_eq!(reply["doors"], json!({"visible": false}));
    // no default but Place Auto (keep it where it is): in Edit an empty field means unchanged
    assert_eq!(reply["place"], json!({"default": "auto"}));
    assert_eq!(reply.to_string().matches("default").count(), 1, "{reply}");
    let mut failing = |_: &str, _: Value| -> Result<Value, String> { Err("busy".into()) };
    assert_eq!(dialog("edit", &json!({}), &mut failing).unwrap(), json!({}));
}

#[test]
fn see_through_boards_change_our_materials_and_new_ones() {
    // On: our design materials that are solid get the opacity with their look; Oak (built in)
    // and one already see-through are left.
    let list = json!({"materials": [
        {"name": "MDF", "user": true, "appearance": {"color": "#b59a73", "opacity": 1.0}},
        {"name": "White melamine", "user": true, "appearance": {"opacity": 0.35}},
        {"name": "Birch plywood", "user": true, "appearance": {"name": "Wood"}},
        {"name": "Oak"}, {"name": "Steel", "user": true},
        {"name": "Walnut", "user": true, "appearance": {"color": "#5a3a22", "opacity": 1.0}}]});
    let stored = json!({"document": {"settings": {"see_through": "on"}}});
    let mut edits = Vec::new();
    let mut run = |command: &str, args: Value| {
        match command {
            "material.list" => return Ok(list.clone()),
            "storage.get" => return Ok(stored.clone()),
            // an own board (#416) goes see-through too, with its color; Steel is not ours
            "_user_get" => return Ok(json!([{"name": "Walnut", "thickness": 19.0}])),
            "material.edit" => edits.push(args),
            _ => {}
        }
        Ok(json!({}))
    };
    let reply = execute("settings", &json!({"see_through": "on"}), &mut run).unwrap();
    assert_eq!(
        reply["see_through"],
        json!(["MDF", "Birch plywood", "Walnut"])
    );
    assert_eq!(
        edits[2],
        json!({"material": "Walnut", "color": "#5a3a22", "opacity": 0.35, "pbr": null})
    );
    assert_eq!(
        edits[0],
        json!({"material": "MDF", "color": "#b59a73", "opacity": 0.35, "pbr": null})
    );
    assert_eq!(edits[1]["appearance"], "Wood - Cream Birch Uniform Preview");
    // a material made later is made see-through
    let mut made = Value::Null;
    let mut run = |command: &str, args: Value| {
        match command {
            "storage.get" => return Ok(stored.clone()),
            "material.create" => made = args,
            _ => {}
        }
        Ok(json!({}))
    };
    material::assign(&mut run, "Oak", &["A Side L".into()]).unwrap();
    assert_eq!(made["opacity"], 0.35);
    // off: solid again
    assert_eq!(material::opacity(&json!({})), 1.0);
    // off: an own board made see-through, removed from the user's list since, is solid again;
    // a material of the user's at another opacity is left alone (#416)
    let list = json!({"materials": [
        {"name": "Walnut", "user": true, "appearance": {"color": "#5a3a22", "opacity": 0.35}},
        {"name": "Smoked glass", "user": true, "appearance": {"color": "#333333", "opacity": 0.5}}]});
    let mut edits = Vec::new();
    let mut run = |command: &str, args: Value| {
        match command {
            "material.list" => return Ok(list.clone()),
            "material.edit" => edits.push(args),
            _ => {}
        }
        Ok(json!({}))
    };
    let changed = material::see_through(&mut run, 1.0).unwrap();
    assert_eq!(changed, ["Walnut"]);
    assert_eq!(
        edits[0],
        json!({"material": "Walnut", "opacity": 1.0, "color": "#5a3a22"})
    );
}

#[test]
fn an_own_board_is_made_from_the_saved_one_the_first_time() {
    let mut asked = Vec::new();
    let mut made = Value::Null;
    let mut run = |command: &str, args: Value| {
        asked.push(command.to_string());
        match command {
            "_user_get" => return Ok(json!([{"name": "Walnut", "color": "#5a3a22"}])),
            "material.create" => made = args,
            _ => {}
        }
        Ok(json!({}))
    };
    material::assign(&mut run, "Walnut", &["A Side L".into()]).unwrap();
    assert_eq!(
        made,
        json!({"name": "Walnut", "density_g_cm3": 0.7, "color": "#5a3a22"})
    );
    // already in the design: assigned, not made again, and the saved list is not read
    let list = json!({"materials": [{"name": "Walnut"}]});
    let mut asked = Vec::new();
    let mut run = |command: &str, _: Value| {
        asked.push(command.to_string());
        Ok(if command == "material.list" {
            list.clone()
        } else {
            json!({})
        })
    };
    material::assign(&mut run, "Walnut", &["A Side L".into()]).unwrap();
    assert_eq!(asked, ["material.list", "material.assign"]);
    // nowhere: refused with the fix
    let mut run = |_: &str, _: Value| Ok(json!({}));
    let no = material::assign(&mut run, "Cherry", &["A Side L".into()]).unwrap_err();
    assert!(no.contains("Own materials"), "{no}");
    assert!(material::sheet("Walnut") && material::sheet("MDF") && !material::sheet("Oak"));
    // grain by name and thickness: Walnut 12, saved without, has none
    let own = [
        json!({"name": "Walnut", "thickness": 19.0, "grain": true}),
        json!({"name": "Walnut", "thickness": 12.0, "grain": false}),
    ];
    assert!(material::grained("Walnut", 19.0, &own) && !material::grained("Walnut", 12.0, &own));
    assert!(!material::grained("Cherry", 19.0, &own));
    assert!(material::grained("Oak", 18.0, &[]) && !material::grained("MDF", 18.0, &own));
}

#[test]
fn a_cabinet_keeps_its_edit_values_in_a_small_file_not_in_our_document() {
    // Every hook parses our main document with 10M fuel (the Cabinet dialog ran out at 30
    // cabinets when each kept its values there): a cabinet run writes none of it, and its Edit
    // values go to a file of its own, small.
    let mut called = Vec::new();
    let mut run = |command: &str, args: Value| {
        called.push((command.to_string(), args));
        Ok(json!({}))
    };
    execute("cabinet", &json!({"name": "K 2", "drawers": 2}), &mut run).unwrap();
    assert!(!called.iter().any(|(c, _)| c == "storage.patch"));
    let blobs: Vec<&Value> = (called.iter())
        .filter(|(c, _)| c == "_put_blob")
        .map(|(_, a)| a)
        .collect();
    assert_eq!(blobs.len(), 1);
    assert_eq!(blobs[0]["name"], "edit/K_2.json");
    assert!(
        blobs[0]["data"].to_string().len() < 1500,
        "{}",
        blobs[0]["data"]
    );
    // the Edit hook in a 30-cabinet design: our files' names, the picked cabinet's file and its
    // sizes, never the whole design (whose names and parameters take most of the hook's 10M fuel)
    let mut asked = Vec::new();
    let files: Vec<Value> = (0..30)
        .map(|i| json!({"name": format!("edit/K{i}.json")}))
        .collect();
    let mut run = |command: &str, _: Value| {
        asked.push(command.to_string());
        Ok(json!({"blobs": files, "entry": "cabinet", "shown": {"doors": 1}}))
    };
    let pick = json!({"selection": [{"type": "body", "name": "K12 Side L"}]});
    let reply = dialog("edit", &pick, &mut run).unwrap();
    assert_eq!(asked, ["_units", "storage.get", "_get_blob", "_params"]);
    assert_eq!(reply["doors"], json!({"default": 1}));
}

/// What `make` wrote to a cabinet's file (`_put_blob`), for a run of `entry` with `params`.
fn kept_file(entry: &str, params: Value) -> (String, Value) {
    let mut put = None;
    let mut run = |command: &str, args: Value| {
        if command == "_put_blob" {
            put = Some((
                args["name"].as_str().unwrap().to_string(),
                args["data"].clone(),
            ));
        }
        Ok(json!({}))
    };
    execute(entry, &params, &mut run).unwrap();
    put.unwrap()
}

/// The Edit hook's reply for boards picked in its field, with these files in the design.
fn edit_hook(files: &[(String, Value)], picks: &[&str]) -> Value {
    let picks: Vec<Value> = (picks.iter())
        .map(|b| json!({"type": "body", "name": b}))
        .collect();
    let mut run = |command: &str, args: Value| match command {
        "storage.get" => {
            let names: Vec<Value> = files.iter().map(|(n, _)| json!({"name": n})).collect();
            Ok(json!({"blobs": names}))
        }
        "_get_blob" => Ok((files.iter())
            .find(|(n, _)| args["name"] == n.as_str())
            .map(|(_, d)| d.clone())
            .unwrap_or_default()),
        // the sizes as they are in the design now
        "_params" => Ok(json!({"C_width": 450.0, "C_drawer_height": 180.0})),
        _ => Ok(json!({"bodies": [], "selection": []})),
    };
    dialog("edit", &json!({"selection": picks}), &mut run).unwrap()
}

#[test]
fn the_edit_hook_starts_at_what_the_last_edit_built() {
    // An Edit builds the cabinet again through `make` with the merged values, which writes its
    // file: the next Edit starts at them, the drawer front height too (#129: it was left empty).
    let file = kept_file(
        "cabinet",
        json!({"name": "C", "drawers": 1, "doors": 1, "drawer_height": 180, "plinth": 100}),
    );
    let reply = edit_hook(&[file], &["C Top"]);
    assert_eq!(reply["drawers"], json!({"default": 1}), "{reply}");
    assert_eq!(reply["doors"], json!({"default": 1}));
    assert_eq!(reply["drawer_height"], json!({"default": 180.0}));
    assert_eq!(reply["width"], json!({"default": 450.0}));
    assert_eq!(reply["return"], json!({"visible": false}));
}

#[test]
fn a_cabinet_without_a_file_never_takes_another_cabinets() {
    // "Cabinet 2" made before has no file; "Cabinet"'s name starts its boards' names, but its
    // file does not list them (#129: Edit showed Drawers 2 for a cabinet with 1).
    let file = kept_file("cabinet", json!({"name": "Cabinet", "drawers": 2}));
    let reply = edit_hook(std::slice::from_ref(&file), &["Cabinet 2 Top"]);
    assert!(reply.get("drawers").is_none(), "{reply}");
    assert_eq!(
        edit_hook(&[file], &["Cabinet Top"])["drawers"],
        json!({"default": 2})
    );
}

#[test]
fn an_edit_that_would_lose_what_the_user_added_is_refused_until_rebuild_anyway() {
    // the cabinet as the dialog shows it, built again with one more door; the user's fillet is
    // in its timeline, which a rebuild would take with the component
    let kept = edit::remember("cabinet", &json!({"name": "A", "doors": 1}), "A");
    let dialog = json!({"doors": 2, "width": 600, "drawers": 0, "handles": "none",
        "plinth": "yes", "shelf_pins": false, "labels": "no", "fronts": "overlay"});
    let changes = edit::taken("cabinet", &dialog);
    let changes = settings::edit_plinth(
        &changes,
        &kept[edit::KEY],
        &json!({"params": []}),
        &json!({}),
    );
    let (_, params) = edit::merge(&kept[edit::KEY], &changes, &json!({"params": []})).unwrap();
    let (commands, summary) = build("cabinet", &params).unwrap();
    let mut features: Vec<String> = (commands.iter())
        .filter_map(|(_, args)| args["name"].as_str().map(String::from))
        .collect();
    let bodies: Vec<String> = (summary["bodies"].as_array().into_iter().flatten())
        .filter_map(|b| b.as_str().map(String::from))
        .collect();
    features.push("Fillet 1".into());
    // a connector bolt the Connector bolts entry drilled is Woodwork's own, under the cabinet's
    // name: not listed, and #299 replays it
    features.push("A Side R connector bolt 1 to B Side L".into());
    let mut called = Vec::new();
    let reply = execute(
        "edit",
        &dialog,
        &mut built_app(
            &[("A".to_string(), features.clone(), bodies.clone())],
            &[],
            &kept,
            &mut called,
        ),
    );
    // refused with the exact sentence, and its component is not deleted
    let err = reply.unwrap_err();
    assert_eq!(
        err,
        "`A` would lose what Woodwork did not make: features `Fillet 1`. Tick Rebuild anyway to build it again without them, or move them out of the cabinet first."
    );
    assert!(
        !called.iter().any(|(c, _)| c == "component.delete"),
        "{called:?}"
    );
    // ticked: built again, and the reply says what that lost
    let mut called = Vec::new();
    let mut dialog = dialog.clone();
    dialog["rebuild_anyway"] = json!(true);
    let reply = execute(
        "edit",
        &dialog,
        &mut built_app(
            &[("A".to_string(), features.clone(), bodies.clone())],
            &[],
            &kept,
            &mut called,
        ),
    )
    .unwrap();
    assert_eq!(reply["edited"], true, "{reply}");
    assert_eq!(
        reply["lost"],
        json!({"A": {"features": ["Fillet 1"], "bodies": []}}),
        "{reply}"
    );
    let said = reply["message"].as_str().unwrap_or_default();
    assert!(said.contains("lost 1 feature you added"), "{said}");
    assert!(
        called.iter().any(|(c, _)| c == "component.delete"),
        "{called:?}"
    );
}

#[test]
fn an_edit_off_a_base_builds_at_the_height_the_rebuild_gives_it() {
    // A stood on a base that took 170 mm off its height; the base is gone, and A still
    // remembers 550 mm of its 720. Six drawers fit its own height and not the draft, so a check
    // that builds the draft would refuse an Edit the rebuild itself accepts (#297).
    let kept = edit::remember(
        "cabinet",
        &json!({"name": "A", "doors": 0, "drawers": 5, "height": 550, "base_lift": 170,
            "width": 600, "plinth": "no"}),
        "A",
    );
    let dialog = json!({"doors": 0, "drawers": 6, "width": 600, "height": 550,
        "handles": "none", "plinth": "no", "shelf_pins": false, "labels": "no",
        "fronts": "overlay"});
    let changes = edit::taken("cabinet", &dialog);
    let changes = settings::edit_plinth(
        &changes,
        &kept[edit::KEY],
        &json!({"params": []}),
        &json!({}),
    );
    let (_, mut final_params) =
        edit::merge(&kept[edit::KEY], &changes, &json!({"params": []})).unwrap();
    // what the rebuild builds: off the base, its own height back (base::fitted)
    final_params["height"] = json!(720);
    let (commands, summary) = build("cabinet", &final_params).unwrap();
    let features: Vec<String> = (commands.iter())
        .filter_map(|(_, args)| args["name"].as_str().map(String::from))
        .collect();
    let bodies: Vec<String> = (summary["bodies"].as_array().into_iter().flatten())
        .filter_map(|b| b.as_str().map(String::from))
        .collect();
    assert!(
        build(
            "cabinet",
            &edit::merge(&kept[edit::KEY], &changes, &json!({"params": []}))
                .unwrap()
                .1
        )
        .is_err(),
        "the draft 550 mm is the one that does not fit six drawers"
    );
    let mut called = Vec::new();
    let reply = execute(
        "edit",
        &dialog,
        &mut built_app(
            &[("A".to_string(), features, bodies)],
            &[],
            &kept,
            &mut called,
        ),
    )
    .expect("an Edit off a base must not be refused on the draft height");
    assert_eq!(reply["edited"], true, "{reply}");
    assert!(
        called.iter().any(|(c, _)| c == "component.delete"),
        "{called:?}"
    );
}

#[test]
fn a_cabinet_that_cannot_be_built_is_not_deleted() {
    // #297: the check lists, it does not validate. The rebuild is what refuses a cabinet it
    // cannot build, and it builds before it deletes the component, so the cabinet stays.
    let kept = edit::remember(
        "cabinet",
        &json!({"name": "A", "doors": 0, "drawers": 5, "height": 550, "width": 600,
            "plinth": "no"}),
        "A",
    );
    let dialog = json!({"doors": 0, "drawers": 6, "width": 600, "height": 550,
        "handles": "none", "plinth": "no", "shelf_pins": false, "labels": "no",
        "fronts": "overlay"});
    let mut called = Vec::new();
    let err = execute(
        "edit",
        &dialog,
        &mut built_app(
            &[("A".to_string(), vec![], vec![])],
            &[],
            &kept,
            &mut called,
        ),
    )
    .unwrap_err();
    assert!(err.contains("too low for that many drawers"), "{err}");
    assert!(
        !called.iter().any(|(c, _)| c == "component.delete"),
        "{called:?}"
    );
}

#[test]
fn apply_settings_over_every_cabinet_builds_them_in_the_designs_order() {
    // "Base 2" stands before "Base": the longest-name-first list of prefixes must not order
    // the run, its progress or `applied`.
    let a = edit::remember("cabinet", &json!({"name": "Base 2"}), "Base 2");
    let one = |name: &str| {
        let (commands, summary) = build("cabinet", &json!({"name": name})).unwrap();
        let mut features: Vec<String> = (commands.iter())
            .filter_map(|(_, args)| args["name"].as_str().map(String::from))
            .collect();
        features.sort();
        let bodies = (summary["bodies"].as_array().into_iter().flatten())
            .filter_map(|b| b.as_str().map(String::from))
            .collect();
        (name.to_string(), features, bodies)
    };
    let mut called = Vec::new();
    let reply = execute(
        "rebuild",
        &json!({"selection": [], "with": "made"}),
        &mut built_app(&[one("Base"), one("Base 2")], &[], &a, &mut called),
    )
    .unwrap();
    assert_eq!(reply["applied"], json!(["Base", "Base 2"]), "{reply}");
}

#[test]
fn apply_settings_checks_every_cabinet_before_it_builds_any() {
    // A has only what Woodwork made; B has a body the user added in its component
    let a = edit::remember("cabinet", &json!({"name": "A"}), "A");
    let (a_commands, a_summary) = build("cabinet", &json!({"name": "A"})).unwrap();
    let (b_commands, b_summary) = build("cabinet", &json!({"name": "B"})).unwrap();
    let names = |commands: &Commands| -> Vec<String> {
        (commands.iter())
            .filter_map(|(_, args)| args["name"].as_str().map(String::from))
            .collect()
    };
    let bodies = |summary: &Value| -> Vec<String> {
        (summary["bodies"].as_array().into_iter().flatten())
            .filter_map(|b| b.as_str().map(String::from))
            .collect()
    };
    let (mut a_features, a_bodies) = (names(&a_commands), bodies(&a_summary));
    let (mut b_features, mut b_bodies) = (names(&b_commands), bodies(&b_summary));
    a_features.sort();
    b_features.sort();
    b_bodies.push("Body 7".into());
    let mut called = Vec::new();
    let reply = execute(
        "rebuild",
        &json!({"selection": [], "with": "made"}),
        &mut built_app(
            &[
                ("A".to_string(), a_features.clone(), a_bodies.clone()),
                ("B".to_string(), b_features.clone(), b_bodies.clone()),
            ],
            &[],
            &a,
            &mut called,
        ),
    );
    // every cabinet checked first: B's body would be lost, and A is not deleted either
    let err = reply.unwrap_err();
    assert_eq!(
        err,
        "Apply settings would lose what Woodwork did not make: `B`: bodies `Body 7`. Tick Rebuild anyway to build them again without them, or move them out of the cabinets first."
    );
    assert!(
        !called.iter().any(|(c, _)| c == "component.delete"),
        "{called:?}"
    );
    // ticked: both built again, and the reply says what B lost
    let mut called = Vec::new();
    let reply = execute(
        "rebuild",
        &json!({"selection": [], "with": "made", "rebuild_anyway": true}),
        &mut built_app(
            &[
                ("A".to_string(), a_features.clone(), a_bodies.clone()),
                ("B".to_string(), b_features.clone(), b_bodies.clone()),
            ],
            &[],
            &a,
            &mut called,
        ),
    )
    .unwrap();
    assert_eq!(reply["applied"], json!(["A", "B"]), "{reply}");
    assert_eq!(
        reply["lost"],
        json!({"B": {"features": [], "bodies": ["Body 7"]}}),
        "{reply}"
    );
    let said = reply["message"].as_str().unwrap_or_default();
    assert!(said.contains("lost 1 body you added"), "{said}");
}

#[test]
fn a_base_made_again_checks_the_cabinets_it_rebuilds() {
    // #297: a base made again at the end of Apply settings rebuilds the cabinets that stand on
    // it, to drop their plinth, and those are checked too: B holds a fillet the user added, so
    // the run is refused with B's name, before the base rebuilds it.
    let mut kit = edit::remember(
        "cabinet",
        &json!({"name": "A", "doors": 1, "plinth": 100}),
        "A",
    );
    // A stands on the base
    kit[edit::KEY]["link"] = json!({"to": "Bench", "place": "base"});
    let mut called = Vec::new();
    let reply = execute(
        "rebuild",
        &json!({"selection": ["A Side L"], "with": "made"}),
        &mut built_app(
            &[
                ("A".to_string(), vec![], vec![]),
                ("B".to_string(), vec!["Fillet 1".to_string()], vec![]),
            ],
            &[("Bench".to_string(), vec!["A".to_string(), "B".to_string()])],
            &kit,
            &mut called,
        ),
    );
    let err = reply.unwrap_err();
    assert_eq!(
        err,
        "Apply settings would lose what Woodwork did not make: `B`: features `Fillet 1`. Tick Rebuild anyway to build them again without them, or move them out of the cabinets first."
    );
    assert!(
        !called
            .iter()
            .any(|(c, a)| c == "component.delete" && a["component"] == "B"),
        "{called:?}"
    );
}

/// An app for a rebuild: the cabinets `(name, its features, its bodies)`, each a component with
/// A's remembered values (`kit`) and its own `component.metadata`, the bases `(name, the
/// cabinets they hold)`, and the timeline their features. Every command is kept in `called`.
fn built_app<'a>(
    cabinets: &[(String, Vec<String>, Vec<String>)],
    bases: &[(String, Vec<String>)],
    kit: &Value,
    called: &'a mut Vec<(String, Value)>,
) -> impl FnMut(&str, Value) -> Result<Value, String> + 'a {
    let square = json!([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]);
    let mut components = vec![json!({"id": 0, "name": "Untitled", "parent": null,
        "features": [], "sketches": [], "construction": [], "bodies": [], "occurrences": []})];
    let mut known: Vec<(String, Value)> = Vec::new();
    for (i, (name, features, bodies)) in cabinets.iter().enumerate() {
        let id = i as u64 * 10 + 1;
        components.push(
            json!({"id": id, "name": name, "parent": 0, "features": features,
            "sketches": [], "construction": [], "bodies": bodies,
            "occurrences": [{"id": id + 1, "parent": 0, "transform": square, "grounded": true}]}),
        );
        let mut kept = kit.clone();
        kept[edit::KEY]["params"]["name"] = json!(name);
        known.push((name.to_string(), json!({"metadata": kept})));
    }
    // the bases: a component each, and the cabinets they hold
    for (i, (name, holds)) in bases.iter().enumerate() {
        let id = (cabinets.len() + i) as u64 * 10 + 1;
        components.push(json!({"id": id, "name": name, "parent": 0, "features": [],
            "sketches": [], "construction": [], "bodies": [],
            "occurrences": [{"id": id + 1, "parent": 0, "transform": square, "grounded": true}]}));
        known.push((
            name.to_string(),
            json!({"metadata": {edit::KEY: {"entry": "base", "params": {"name": name},
            "cabinets": holds}}}),
        ));
    }
    let tree = json!({"active": 0, "active_path": [], "components": components});
    let timeline: Vec<Value> = cabinets
        .iter()
        .flat_map(|(_, features, _)| features.iter().map(|name| json!({"name": name})))
        .collect();
    let side = |name: &str| json!({"name": name, "bbox": {"min": [0.0, -280.0, 0.0], "max": [18.0, 280.0, 720.0]}});
    let measured: Vec<Value> = cabinets
        .iter()
        .flat_map(|(name, _, bodies)| {
            let mut all = vec![
                side(&format!("{name} Side L")),
                side(&format!("{name} Side R")),
            ];
            all.extend(bodies.iter().map(|body| json!({"name": body})));
            all
        })
        .collect();
    // what is picked: the app forgets it when the selection is cleared
    let mut picked = vec!["A Side L".to_string()];
    move |command: &str, args: Value| {
        called.push((command.to_string(), args.clone()));
        Ok(match command {
            "document.inspect" => {
                json!({"selection": picked.iter().map(|name| json!({"name": name})).collect::<Vec<Value>>(),
                "params": [], "timeline": timeline, "bodies": []})
            }
            "select.clear" => {
                picked.clear();
                json!({})
            }
            "inspect.measure" => json!({"bodies": measured}),
            "component.metadata" => known
                .iter()
                .find(|(name, _)| name == args["component"].as_str().unwrap_or_default())
                .map(|(_, about)| about.clone())
                .unwrap_or_else(|| json!({})),
            "component.list" => tree.clone(),
            "joint.list" => json!({"joints": []}),
            "_get_blob" => json!({"shown": {}}),
            _ => json!({}),
        })
    }
}

#[test]
fn edit_changes_one_cabinet_and_first_writes_the_file_of_one_made_before() {
    let side = |name: &str, x: f64| json!({"name": name, "bbox": {"min": [x, -280, 0], "max": [x + 18.0, 280, 720]}});
    let edit = |picks: Value, file: Value| {
        let mut called: Vec<String> = Vec::new();
        let mut run = |command: &str, _: Value| {
            called.push(command.to_string());
            Ok(match command {
                "document.inspect" => json!({"selection": picks, "params": []}),
                "inspect.measure" => {
                    json!({"bodies": [side("A Side L", 0.0), side("B Side L", 900.0)]})
                }
                "component.metadata" => json!({"metadata": {edit::KEY: {"entry": "cabinet",
                    "params": {"name": "A", "doors": 1, "shelves": 3}}}}),
                "component.list" => json!({"components": [{"id": 1, "name": "A",
                    "occurrences": [{"id": 2, "parent": 0, "transform": [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]}]}]}),
                "_get_blob" => file.clone(),
                _ => json!({}),
            })
        };
        // as the dialog sends it: every field, at its default where nothing could be shown
        let dialog = json!({"doors": 2, "shelves": 1, "width": 600, "drawers": 0, "handles": "none",
            "plinth": "yes", "shelf_pins": false, "labels": "no", "fronts": "overlay"});
        let reply = execute("edit", &dialog, &mut run);
        (called, reply)
    };
    let (_, reply) = edit(
        json!([{"name": "A Side L"}, {"name": "B Side L"}]),
        json!({}),
    );
    assert!(reply.unwrap_err().starts_with("Edit changes one cabinet"));
    // made before Edit's file: the dialog could not show its values, so a field at its default
    // is unchanged (3 shelves stay); Doors 2 is built in the same run, and the file written
    let (called, reply) = edit(json!([{"name": "A Side L"}]), Value::Null);
    let reply = reply.unwrap();
    assert_eq!(reply["edited"], true, "{reply}");
    assert_eq!(reply["changed"], json!(["doors"]));
    assert!(called.contains(&"_put_blob".to_string()));
    assert!(called.contains(&"component.delete".to_string()));
}

#[test]
fn cabinet_with_mode_edit_is_edit() {
    // the dialog: a box cabinet's fields as it is, its Shape greyed on Box
    let file = kept_file("cabinet", json!({"name": "C", "doors": 1}));
    let mut run = |command: &str, _: Value| match command {
        "storage.get" => Ok(json!({"blobs": [{"name": file.0}]})),
        "_get_blob" => Ok(file.1.clone()),
        _ => Ok(json!({})),
    };
    let pick = json!({"mode": "edit", "selection": [{"type": "body", "name": "C Top"}]});
    let reply = dialog("cabinet", &pick, &mut run).unwrap();
    assert_eq!(reply["doors"], json!({"default": 1}), "{reply}");
    assert_eq!(reply["shape"], json!({"default": "box", "enabled": false}));
    // the run: Edit's (a board that is no cabinet's is refused as Edit refuses it)
    let mut run = |_: &str, _: Value| Ok(json!({"selection": [{"name": "Loose"}], "bodies": []}));
    let err = execute("cabinet", &json!({"mode": "edit"}), &mut run).unwrap_err();
    assert!(err.contains("not part of a cabinet"), "{err}");
}

#[test]
fn mode_auto_goes_by_what_is_picked_in_the_dialog_and_the_run() {
    let names = json!({"bodies": ["C Side L", "C Top", "C Door", "C Drawer 1 Front", "C Shelf 1"]});
    let pick = |b: &str| vec![b.to_string()];
    assert_eq!(
        select::auto(&names, &pick("C Door")),
        select::Auto::Edit("C", "a door")
    );
    assert_eq!(
        select::auto(&names, &pick("C Drawer 1 Front")).hint(),
        "Auto: editing C (a drawer front is picked)"
    );
    assert_eq!(
        select::auto(&names, &pick("C Side L")).hint(),
        "Auto: a new cabinet next to C"
    );
    assert_eq!(select::auto(&names, &[]).hint(), "Auto: a new cabinet");
    // the dialog: a door picked shows Edit's fields, prefilled, the new cabinet's hidden; a
    // side picked shows the new cabinet's, Edit's hidden
    let file = kept_file("cabinet", json!({"name": "C", "doors": 2}));
    let dialog_with = |body: &str| {
        let (file, body) = (file.clone(), body.to_string());
        let mut run = move |command: &str, _: Value| match command {
            "storage.get" => Ok(json!({"blobs": [{"name": file.0}]})),
            "_get_blob" => Ok(file.1.clone()),
            "document.inspect" | "_selection" => {
                Ok(json!({"bodies": ["C Side L", "C Top", "C Door L"],
                "params": [], "selection": [{"type": "body", "name": body}]}))
            }
            _ => Ok(json!({})),
        };
        dialog("cabinet", &json!({"mode": "auto"}), &mut run).unwrap()
    };
    let reply = dialog_with("C Door L");
    assert_eq!(
        reply["mode"],
        json!({"hint": "Auto: editing C (a door is picked)"})
    );
    assert_eq!(reply["doors"], json!({"default": 2}), "{reply}");
    assert_eq!(reply["name"], json!({"visible": false}));
    // Size by stays, so Width and Depth show or hide by it, as in Edit picked
    assert!(reply["sizing"].get("visible").is_none(), "{reply}");
    let reply = dialog_with("C Side L");
    assert_eq!(
        reply["mode"],
        json!({"hint": "Auto: a new cabinet next to C"})
    );
    assert_eq!(reply["fronts"], json!({"visible": false}));
    assert!(reply["name"].get("visible").is_none(), "{reply}");
    // the run decides the same: a door picked edits C (a board of no cabinet is refused as
    // Edit refuses it), a side picked makes a new cabinet
    let run_with = |body: &str| {
        let body = body.to_string();
        let mut called = Vec::new();
        let mut run = |command: &str, _: Value| {
            called.push(command.to_string());
            Ok(match command {
                "document.inspect" => json!({"selection": [{"name": body}], "params": []}),
                "inspect.measure" => {
                    json!({"bodies": [{"name": "C Side L"}, {"name": "C Door L"}]})
                }
                _ => json!({}),
            })
        };
        let reply = execute(
            "cabinet",
            &json!({"mode": "auto", "place": "origin", "fronts": "inset"}),
            &mut run,
        );
        (called, reply)
    };
    let (called, _) = run_with("C Door L");
    assert!(
        called.contains(&"component.metadata".to_string()),
        "{called:?}"
    );
    let (called, reply) = run_with("Loose");
    assert!(
        reply.is_ok() && !called.contains(&"component.metadata".to_string()),
        "{called:?}"
    );
}
#[test]
fn the_cabinet_dialog_says_at_once_what_the_build_would_refuse() {
    // an app with nothing stored and nothing picked
    let mut run = |_: &str, _: Value| Ok(json!({}));
    let reply = dialog("cabinet", &json!({"shape": "box", "doors": 3}), &mut run).unwrap();
    let hint = reply["doors"]["hint"].as_str().unwrap();
    assert!(hint.contains("dividers + 1 = 1 here"), "{hint}");
    assert!(hint.contains("nothing is made or previewed"), "{hint}");
    // no Problem row any more (removed for 0.5.0): the reply names no such field
    assert!(reply.get("problem").is_none(), "{reply}");
    // a corner's doors are Doors there; a fine cabinet gets no hint
    let ok = dialog("cabinet", &json!({"shape": "box", "doors": 2}), &mut run).unwrap();
    assert!(ok["doors"].get("hint").is_none(), "{ok}");
    let low = dialog(
        "cabinet",
        &json!({"shape": "box", "height": 100, "drawers": 4}),
        &mut run,
    );
    let low = low.unwrap();
    assert!(low["height"]["hint"].is_string(), "{low}");
    // Woodwork settings: casters on a plinth too low for them, said on the plinth's height
    let values = json!({"plinth": 40, "plinth_type": "casters"});
    let reply = dialog("settings", &values, &mut run).unwrap();
    let hint = reply["plinth"]["hint"].as_str().unwrap_or_default();
    assert!(
        hint.contains("needs a plinth of 50 mm") && hint.contains("new cabinets"),
        "{reply}"
    );
}

#[test]
fn placing_measures_only_the_picked_cabinet_and_lands_where_a_full_measure_put_it() {
    let body = |name: &str, x: f64| {
        json!({"name": name, "material": "Oak", "volume_mm3": 18.0 * 560.0 * 720.0,
        "bbox": {"min": [x, -280, 0], "max": [x + 18.0, 280, 720]}})
    };
    let all = json!([
        body("A Side L", -300.0),
        body("A Side R", 282.0),
        body("A Top", -282.0),
        body("Z Side L", 2000.0),
        body("Z Side R", 2582.0)
    ]);
    // `narrow`: the app as it is (names only, or just the bodies asked for); else every body
    // measured whatever is asked, as the full `inspect.measure` the run made before
    let place = |narrow: bool| {
        let (mut moved, mut asked) = (Value::Null, Vec::new());
        let mut run = |command: &str, args: Value| {
            if command == "occurrence.move" {
                moved = args.clone();
            }
            Ok(match command {
                "document.inspect" => json!({"selection": [{"name": "A Side R"}]}),
                "inspect.measure" if narrow && args["names_only"] == true => {
                    let names = all
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|b| json!({"name": b["name"]}));
                    json!({"bodies": names.collect::<Vec<_>>()})
                }
                "inspect.measure" if narrow => {
                    asked.push(args["bodies"].clone());
                    let wanted = args["bodies"].as_array().unwrap();
                    let bodies = all
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|b| wanted.contains(&b["name"]));
                    json!({"bodies": bodies.cloned().collect::<Vec<_>>()})
                }
                "inspect.measure" => json!({"bodies": all}),
                _ => json!({}),
            })
        };
        let reply = execute("cabinet", &json!({"place": "auto"}), &mut run).unwrap();
        (reply["placed"].clone(), moved, asked)
    };
    let (placed, moved, asked) = place(true);
    assert_eq!(asked, [json!(["A Side L", "A Side R", "A Top"])]);
    let (full_placed, full_moved, _) = place(false);
    assert_eq!((&placed, &moved), (&full_placed, &full_moved));
    assert_eq!(placed, "right of A");
    assert_eq!(moved["translate"][0], json!(300.0 + 300.0));
}

#[test]
fn edit_picked_says_a_refused_change_on_its_field() {
    // Cabinet A, 900 wide with two dividers and three doors, kept in its Edit file; the dialog
    // in Edit picked asks for four doors (more than one per compartment)
    let mut run = |command: &str, _: Value| {
        Ok(match command {
            "storage.get" => json!({"blobs": [{"name": "edit/A.json"}]}),
            "_get_blob" => json!({"entry": "cabinet", "parts": ["Side"],
                "shown": {"doors": 3, "dividers": 2, "shelves": 1, "top": "full"}}),
            "_params" => json!({"A_width": 900.0, "A_height": 720.0, "A_depth": 560.0}),
            _ => json!({}),
        })
    };
    let picked = json!([{"type": "body", "name": "A Side L"}]);
    let values = json!({"mode": "edit", "selection": picked, "doors": 4, "dividers": 2});
    let reply = dialog("cabinet", &values, &mut run).unwrap();
    let text = reply["doors"]["hint"].as_str().unwrap_or_default();
    assert!(text.contains("dividers + 1 = 3 here"), "{reply}");
    assert!(reply.get("problem").is_none(), "{reply}");
    // as it is: no hint
    let values = json!({"mode": "edit", "selection": picked, "doors": 3, "dividers": 2});
    let reply = dialog("cabinet", &values, &mut run).unwrap();
    assert!(reply["doors"].get("hint").is_none(), "{reply}");
}

#[test]
fn mode_auto_says_a_refused_change_when_editing_and_when_new() {
    // Cabinet A, 900 wide with two dividers and three doors; Mode Auto with its door picked
    // edits it (`select::auto`), and four doors are more than one per compartment
    let mut run = |command: &str, _: Value| {
        Ok(match command {
            "document.inspect" => json!({"bodies": [{"name": "A Side L"}, {"name": "A Side R"},
                {"name": "A Door 1"}]}),
            "storage.get" => json!({"blobs": [{"name": "edit/A.json"}]}),
            "_get_blob" => json!({"entry": "cabinet", "parts": ["Side", "Door"],
                "shown": {"doors": 3, "dividers": 2, "shelves": 1, "top": "full"}}),
            "_params" => json!({"A_width": 900.0, "A_height": 720.0, "A_depth": 560.0}),
            _ => json!({}),
        })
    };
    let door = json!([{"type": "body", "name": "A Door 1"}]);
    let values = json!({"mode": "auto", "selection": door, "doors": 4, "dividers": 2});
    let reply = dialog("cabinet", &values, &mut run).unwrap();
    let hint = reply["mode"]["hint"].as_str().unwrap_or_default();
    assert!(hint.contains("editing A"), "{reply}");
    let text = reply["doors"]["hint"].as_str().unwrap_or_default();
    assert!(text.contains("dividers + 1 = 3 here"), "{reply}");
    // Auto with nothing picked is a new cabinet: three doors and no dividers are refused there
    let values = json!({"mode": "auto", "shape": "box", "doors": 3, "dividers": 0});
    let reply = dialog("cabinet", &values, &mut run).unwrap();
    assert_eq!(reply["mode"]["hint"], "Auto: a new cabinet", "{reply}");
    let text = reply["doors"]["hint"].as_str().unwrap_or_default();
    assert!(text.contains("dividers + 1 = 1 here"), "{reply}");
}

#[test]
fn a_cabinet_not_along_a_line_remembers_no_line() {
    // A script's stale line fields with Place At the origin: not kept, or Apply settings would
    // move the cabinet onto that line.
    let mut kept = Value::Null;
    let mut run = |command: &str, args: Value| {
        if command == "component.metadata.set" {
            kept = args["values"].clone();
        }
        Ok(json!({}))
    };
    let params = json!({"place": "origin", "line": [{"type": "edge", "body": "Wall", "index": 1}],
        "height_line": [], "depth_line": [], "start_at": "right", "offset": 5, "faces": "flip", "width_from_line": true});
    execute("cabinet", &params, &mut run).unwrap();
    let remembered = &kept[edit::KEY]["params"];
    for key in LINE_FIELDS {
        assert!(remembered.get(key).is_none(), "{key}: {remembered}");
    }
}

#[test]
fn along_a_line_names_its_dimension_and_sizes_the_width_by_it() {
    // A sketch line 1200 long in an inch design's dialog: the offset is in inches, the app's
    // `d1` is renamed after the sketch, and the width is an expression over it.
    let sketch = json!({
        "name": "Wall line",
        "curves": [{"id": "l1", "type": "line", "start": "l1.start", "end": "l1.end"}],
        "points": [{"id": "l1.start", "world": [0.0, 0.0, 0.0]}, {"id": "l1.end", "world": [1200.0, 0.0, 0.0]}],
        "constraints": [{"type": "length", "l": 0, "param": "d1"}],
    });
    let mut called: Vec<(String, Value)> = Vec::new();
    let mut run = |command: &str, args: Value| {
        called.push((command.to_string(), args));
        Ok(sketch.clone())
    };
    let mut params = crate::units::inches(
        json!({"offset": 2, "start_at": "left", "width_from_line": true,
        "line": [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}]}),
    );
    let design = json!({"params": [], "sketches": [{"id": 1}, {"id": 2}]});
    let (_, front, follows) = along_line(&mut params, &design, &mut run).unwrap();
    assert_eq!(front, [0.0, -1.0]);
    assert!(follows.contains("width follows Wall_line_l1"), "{follows}");
    assert_eq!(called[0].0, "sketch.inspect");
    assert_eq!(
        called[1],
        (
            "parameters.rename".into(),
            json!({"name": "d1", "new_name": "Wall_line_l1"})
        )
    );
    assert_eq!(params["_line"]["width"], "Wall_line_l1 - 2 in");
    assert_eq!(params["width"], json!(1149.2));
    // a dimension already named is used as it is; no pick, or drawer sizing, is refused
    let mut named = sketch.clone();
    named["constraints"][0]["param"] = json!("Run");
    let mut run = |_: &str, _: Value| Ok(named.clone());
    let mut p = json!({"width_from_line": true, "line": [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}],
        "height_line": [{"type": "external_sketch_curve", "sketch": 2, "id": "l1"}]});
    let (_, _, said) = along_line(&mut p, &design, &mut run).unwrap();
    assert_eq!(p["_line"]["width"], "Run");
    // Height from line: as tall as that line, following its dimension
    assert_eq!(
        (p["height"].clone(), p["_line"]["height"].clone()),
        (json!(1200.0), json!("Run"))
    );
    assert!(said.contains("height follows Run"), "{said}");
    // Depth from line: as deep as that line, following its dimension; not with drawer sizing
    let mut p = json!({"line": [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}],
        "depth_line": [{"type": "external_sketch_curve", "sketch": 2, "id": "l1"}]});
    let (_, _, said) = along_line(&mut p, &design, &mut run).unwrap();
    assert_eq!(
        (
            p["depth"].clone(),
            p["_line"]["depth"].clone(),
            p["_line"].get("height")
        ),
        (json!(1200.0), json!("Run"), None)
    );
    assert!(said.contains("depth follows Run"), "{said}");
    let mut p = json!({"sizing": "drawer", "line": [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}],
        "depth_line": [{"type": "external_sketch_curve", "sketch": 2, "id": "l1"}]});
    assert!(along_line(&mut p, &design, &mut run)
        .unwrap_err()
        .contains("drawers' inside"));
    let mut p = json!({"width_from_line": true, "sizing": "drawer",
        "line": [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}]});
    assert!(along_line(&mut p, &design, &mut run)
        .unwrap_err()
        .contains("drawers' inside"));
    let mut p = json!({"line": []});
    assert!(along_line(&mut p, &design, &mut run)
        .unwrap_err()
        .contains("pick a line"));
    let pick = json!([{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}]);
    let mut p = json!({"width_from_line": true, "offset": 1300, "line": pick});
    let err = along_line(&mut p, &design, &mut run).unwrap_err();
    assert!(err.contains("shorter than the offset"), "{err}");
    // a sketch no longer in the design: refused before any command, which would end the run
    let mut p = json!({"line": [{"type": "external_sketch_curve", "sketch": 7, "id": "l1"}]});
    let err = along_line(&mut p, &design, &mut run).unwrap_err();
    assert!(err.contains("no longer in the design"), "{err}");
    let mut p = json!({"start_at": "end", "line": pick});
    let err = along_line(&mut p, &design, &mut run).unwrap_err();
    assert!(err.contains("start_at must be"), "{err}");
}

#[test]
fn an_edit_detaches_a_size_from_its_line_only_when_it_gave_another_value() {
    // the dialog shows 15.748 in for 15.748031: not an override; 16 in is
    let base = json!({"depth": 15.748031});
    assert!(!overridden(&json!({"depth": 15.748}), &base, "depth"));
    assert!(overridden(&json!({"depth": 16.0}), &base, "depth"));
    // a depth line with drawer sizing is refused, before the cabinet is deleted
    let line = json!([{"type": "edge", "body": "Wall", "index": 1}]);
    assert!(depth_line_or_drawers(&json!({"depth_line": line, "sizing": "drawer"})).is_err());
    assert!(depth_line_or_drawers(&json!({"depth_line": line, "sizing": "outside"})).is_ok());
    assert!(depth_line_or_drawers(&json!({"depth_line": [], "sizing": "drawer"})).is_ok());
}

#[test]
fn apply_settings_says_why_a_cabinet_stayed_off_its_line() {
    // A cabinet along a line whose sketch is gone: built again where it stood, with the reason
    // in the reply's `lines` (end to end: tests/test_place.py, with the wall suppressed).
    let mut run = |command: &str, _: Value| {
        Ok(match command {
            "document.inspect" => json!({"sketches": [], "params": [
                {"name": "B_width", "value": 600.0}, {"name": "B_height", "value": 720.0},
                {"name": "B_depth", "value": 560.0}, {"name": "B_thickness", "value": 18.0}]}),
            "inspect.measure" => json!({"bodies": [{"name": "B Side L"}]}),
            "component.metadata" => json!({"metadata": {edit::KEY: {"entry": "cabinet",
                "params": {"name": "B", "line": [{"type": "external_sketch_curve", "sketch": 7, "id": "l1"}]}}}}),
            "component.list" => json!({"active": 0, "components": [{"name": "B", "occurrences": [
                {"id": 1, "parent": 0, "transform": [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]}]}]}),
            "joint.list" => json!({"joints": []}),
            _ => json!({}),
        })
    };
    let reply = apply(&json!({}), &json!({}), true, true, &mut run).unwrap();
    assert_eq!(reply["applied"], json!(["B"]), "{reply}");
    let why = reply["lines"]["B"].as_str().unwrap_or_default();
    assert!(
        why.contains("no longer in the design") && why.contains("left where it stood"),
        "{reply}"
    );
}

#[test]
fn apply_settings_builds_again_a_cabinet_whose_hardware_item_was_edited() {
    // #496: Cup from door end edited from 300 to 50 in Hardware, no setting changed: Apply
    // settings builds the cabinet again with it; with the item as built it is left as it is
    let hinge = crate::own::catalogue::builtin(own::HARDWARE, "Hinge, 35 mm cup").unwrap();
    let mut built = hinge.clone();
    built["cup_from_end"] = json!(300.0);
    let applied = |saved: Value| {
        let mut run = |command: &str, _: Value| {
            Ok(match command {
                "document.inspect" => json!({"sketches": [], "params": [
                    {"name": "B_width", "value": 600.0}, {"name": "B_height", "value": 720.0},
                    {"name": "B_depth", "value": 560.0}, {"name": "B_thickness", "value": 18.0}]}),
                "inspect.measure" => json!({"bodies": [{"name": "B Side L"}]}),
                "component.metadata" => json!({"metadata": {edit::KEY: {"entry": "cabinet",
                    "params": {"name": "B", "doors": 1, "hinge": "Hinge, 35 mm cup",
                        "_items": {"hinge": built.clone()}}}}}),
                "component.list" => {
                    json!({"active": 0, "components": [{"name": "B", "occurrences": [
                    {"id": 1, "parent": 0, "transform": [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]}]}]})
                }
                "joint.list" => json!({"joints": []}),
                "_user_get" => saved.clone(),
                _ => json!({}),
            })
        };
        apply(&json!({}), &json!({}), true, true, &mut run).unwrap()
    };
    let mut edited = hinge.clone();
    edited["cup_from_end"] = json!(50.0);
    // (this cabinet lacks most settings, so it is built again anyway: the reason tells)
    let hardware = |r: &Value| {
        r["changed"]["B"]
            .as_array()
            .is_some_and(|c| c.contains(&json!("hardware")))
    };
    let reply = applied(json!([edited]));
    assert!(hardware(&reply), "{reply}");
    let reply = applied(json!([built.clone()]));
    assert!(!hardware(&reply), "{reply}");
}

/// A base asks every cabinet it stands under about its spec before it builds any of them again
/// (#298): one made by a newer Woodwork is refused with nothing changed, not after the earlier
/// cabinets have lost their plinth.
#[test]
fn a_base_refuses_a_newer_cabinet_before_it_builds_any() {
    let side = |name: &str, x: f64| json!({"name": name, "bbox": {"min": [x, -280, 0], "max": [x + 18.0, 280, 720]}});
    let at = |x: f64| json!([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [x, 0, 0, 1]]);
    let mut called: Vec<(String, Value)> = Vec::new();
    let mut run = |command: &str, args: Value| {
        called.push((command.to_string(), args.clone()));
        Ok(match command {
            "document.inspect" => json!({"params": [], "bodies": [
                {"name": "A Side L"}, {"name": "A Side R"},
                {"name": "B Side L"}, {"name": "B Side R"}]}),
            "inspect.measure" => json!({"bodies": [
                side("A Side L", 0.0), side("A Side R", 582.0),
                side("B Side L", 700.0), side("B Side R", 1282.0)]}),
            "component.list" => json!({"components": [
                {"name": "A", "occurrences": [
                    {"id": 7, "parent": 0, "transform": at(0.0), "grounded": true}]},
                {"name": "B", "occurrences": [
                    {"id": 8, "parent": 0, "transform": at(700.0), "grounded": true}]}]}),
            "component.metadata" if args["component"] == "A" => json!({"metadata": {edit::KEY: {
                "entry": "cabinet", "params": {"name": "A", "doors": 1, "plinth": 100}}}}),
            "component.metadata" if args["component"] == "B" => json!({"metadata": {edit::KEY: {
                "entry": "cabinet", "spec": edit::SPEC + 1,
                "params": {"name": "B", "doors": 1, "plinth": 100}}}}),
            _ => json!({}),
        })
    };
    let params = json!({"name": "Bench", "selection": ["A Side L", "B Side L"]});
    let err = execute("base", &params, &mut run).unwrap_err();
    assert!(err.contains("`B` was made by a newer Woodwork"), "{err}");
    // A, which the run would have rebuilt first with plinth 0, is untouched
    assert!(
        !called.iter().any(|(c, _)| c == "component.delete"),
        "{called:?}"
    );
}

#[test]
fn a_base_refuses_a_cabinet_that_would_not_stand_on_it() {
    // B is held to a cabinet that is not picked (not grounded): it does not move, so the run is
    // refused, naming B, and nothing is left made
    let side = |name: &str, x: f64| json!({"name": name, "bbox": {"min": [x, 0.0, 0.0], "max": [x + 18.0, 560.0, 720.0]}});
    let bodies = json!({"bodies": [side("B Side L", 0.0), side("B Side R", 582.0)]});
    let mut run = |command: &str, _: Value| {
        Ok(match command {
            "inspect.measure" => bodies.clone(),
            "component.list" => json!({"active": 0, "components": [{"name": "B", "occurrences": [
                {"id": 1, "parent": 0, "grounded": false,
                 "transform": [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]}]}]}),
            _ => json!({}),
        })
    };
    let params = json!({"name": "Bench", "selection": ["B Side L"]});
    let err = execute("base", &params, &mut run).unwrap_err();
    assert!(err.contains("`B` did not go up onto the base"), "{err}");
}

/// `component.list` with cabinet A (occurrence 7, at x 100, y 200, z 170) and the base Bench (3).
fn on_a_base() -> Value {
    let at = json!([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [100, 200, 170, 1]]);
    json!({"components": [
        {"name": "A", "occurrences": [{"id": 7, "transform": at, "grounded": true}]},
        {"name": "Bench", "occurrences": [{"id": 3, "grounded": true}]},
    ]})
}

#[test]
fn a_cabinet_is_held_to_its_base_and_notes_it() {
    let mut asked = Vec::new();
    let mut run = |command: &str, args: Value| {
        asked.push(json!([command, args]));
        Ok(match command {
            "component.list" => on_a_base(),
            "component.metadata" => json!({"metadata": {edit::KEY: {"entry": "cabinet"}}}),
            _ => json!({}),
        })
    };
    on_base("Bench", "A", &mut run).unwrap();
    let find = |name: &str| asked.iter().find(|a| a[0] == name).map(|a| a[1].clone());
    // no longer grounded: it rides on the base
    assert_eq!(
        find("occurrence.ground").unwrap(),
        json!({"occurrence": "A:1", "grounded": false})
    );
    let joint = find("joint.create").unwrap();
    assert_eq!(
        (&joint["type"], &joint["name"]),
        (&json!("rigid"), &json!("A link"))
    );
    assert_eq!(
        (&joint["a"]["occurrence"], &joint["b"]["occurrence"]),
        (&json!("Bench:1"), &json!("A:1"))
    );
    // both frames at the cabinet's origin, so nothing moves
    assert_eq!(joint["a"]["frame"]["origin"], json!([100.0, 200.0, 170.0]));
    let noted = find("component.metadata.set").unwrap();
    assert_eq!(
        noted["values"][edit::KEY]["link"],
        json!({"to": "Bench", "place": "base"})
    );
}

#[test]
fn only_a_base_still_there_places_a_cabinet_again() {
    let noted = |to: &str, place: &str| json!({"metadata": {edit::KEY: {"link": {"to": to, "place": place}}}});
    let tree = on_a_base();
    assert_eq!(live_base(&noted("Bench", "base"), &tree), Some("Bench"));
    // a base deleted since: the cabinet goes back as it stood alone (its line, if any)
    assert_eq!(live_base(&noted("Gone", "base"), &tree), None);
    // a link to a neighbour is not a base's
    assert_eq!(live_base(&noted("Bench", "right"), &tree), None);
    assert_eq!(live_base(&json!({}), &tree), None);
}

#[test]
fn a_cabinet_beside_one_on_a_base_reaches_that_base() {
    let noted = |to: &str, place: &str| json!({"metadata": {edit::KEY: {"link": {"to": to, "place": place}}}});
    // B is beside A, A on Bench; C and D are placed against each other (a loop). The tree
    // holds them all: the walk goes from C to D and back to C, and stops on the loop.
    let mut tree = on_a_base();
    let components = tree["components"].as_array_mut().unwrap();
    components.push(json!({"name": "C", "occurrences": []}));
    components.push(json!({"name": "D", "occurrences": []}));
    let mut asked: Vec<String> = Vec::new();
    let mut run = |_: &str, args: Value| {
        let to = args["component"].as_str().unwrap_or_default().to_string();
        asked.push(to.clone());
        // The app answers a few times only: a walk that never stops (the guard gone) would
        // ask for ever, and the test would hang instead of failing.
        if asked.len() > 10 {
            return Err("the walk does not stop".into());
        }
        Ok(match to.as_str() {
            "A" => noted("Bench", "base"),
            "C" => noted("D", "right"),
            "D" => noted("C", "right"),
            _ => json!({}),
        })
    };
    assert_eq!(
        reached_base(&noted("A", "right"), &tree, &mut run),
        Some("Bench".into())
    );
    assert_eq!(
        reached_base(&noted("Bench", "base"), &tree, &mut run),
        Some("Bench".into())
    );
    assert_eq!(reached_base(&noted("C", "right"), &tree, &mut run), None);
    assert_eq!(reached_base(&json!({}), &tree, &mut run), None);
    // the loop was walked: C, then D, and back to C, which stops it
    drop(run);
    assert_eq!(asked, ["A", "C", "D"], "{asked:?}");
}

#[test]
fn a_component_that_is_gone_does_not_fail_the_run() {
    // #359: the base's component is deleted, but the cabinet still notes it. The walk must
    // not ask the app for the metadata of a component that is not there: the app keeps the
    // first failed command of a run and fails the whole run at the end.
    let noted = |to: &str, place: &str| json!({"metadata": {edit::KEY: {"link": {"to": to, "place": place}}}});
    // A is in the design; Bench and Gone are not
    let tree = json!({"components": [{"name": "A", "occurrences": []}]});
    let mut asked: Vec<String> = Vec::new();
    let mut run = |_: &str, args: Value| {
        let to = args["component"].as_str().unwrap_or_default().to_string();
        asked.push(to.clone());
        Err(format!("no component `{to}`"))
    };
    // the base is gone: the chain ends there, with no base
    assert_eq!(reached_base(&noted("Bench", "base"), &tree, &mut run), None);
    // a neighbour that is gone: the same
    assert_eq!(reached_base(&noted("Gone", "right"), &tree, &mut run), None);
    drop(run);
    assert_eq!(
        asked,
        Vec::<String>::new(),
        "asked for a component that is gone"
    );
}

#[test]
fn a_base_made_again_grounds_the_cabinets_it_held_first() {
    let mut asked = Vec::new();
    let mut run = |command: &str, args: Value| {
        asked.push(json!([command, args]));
        Ok(match command {
            "joint.list" => json!({"joints": [{"name": "A link", "a": 3, "b": 7}]}),
            _ => json!({}),
        })
    };
    release("Bench", &on_a_base(), &mut run).unwrap();
    assert_eq!(
        asked[1],
        json!(["occurrence.ground", {"occurrence": "A:1", "grounded": true}])
    );
    assert_eq!(asked.len(), 2);
}

/// An app with cabinet A (occurrence 7) on the base Bench (occurrence 3), held by `A link`, A
/// placed along the sketch line `l1` and noted as held to Bench; `base` false leaves Bench out
/// of the design. Each call is kept with its arguments.
fn on_bench(
    base: bool,
    called: &mut Vec<(String, Value)>,
) -> impl FnMut(&str, Value) -> Result<Value, String> + '_ {
    let side = |name: &str, x: f64| json!({"name": name, "bbox": {"min": [x, -280, 170], "max": [x + 18.0, 280, 890]}});
    let square = json!([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 170, 1]]);
    let mut components = vec![
        json!({"id": 1, "name": "A", "occurrences": [{"id": 7, "parent": 0, "transform": square, "grounded": false}]}),
    ];
    if base {
        components.push(json!({"id": 2, "name": "Bench", "occurrences": [{"id": 3, "parent": 0, "transform": square, "grounded": true}]}));
    }
    let line = json!([{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}]);
    move |command: &str, args: Value| {
        called.push((command.to_string(), args.clone()));
        Ok(match command {
            "document.inspect" => json!({"selection": [{"name": "A Side L"}], "params": [],
                "sketches": [{"id": 1, "name": "Wall line"}],
                "bodies": [{"name": "A Side L"}, {"name": "A Side R"}]}),
            "inspect.measure" => {
                json!({"bodies": [side("A Side L", 0.0), side("A Side R", 582.0)]})
            }
            "sketch.inspect" => json!({
                "curves": [{"id": "l1", "type": "line", "start": "l1.start", "end": "l1.end"}],
                "points": [{"id": "l1.start", "world": [0.0, 500.0, 0.0]}, {"id": "l1.end", "world": [1200.0, 500.0, 0.0]}],
                "constraints": []}),
            "component.metadata" if args["component"] == "Bench" => {
                json!({"metadata": {edit::KEY: {"entry": "base", "params": {"name": "Bench"}, "cabinets": ["A"]}}})
            }
            "component.metadata" => json!({"metadata": {edit::KEY: {"entry": "cabinet",
                "params": {"name": "A", "doors": 1, "line": line, "start_at": "left"},
                "link": {"to": "Bench", "place": "base"}}}}),
            "component.list" => json!({"components": components}),
            "joint.list" => json!({"joints": [{"name": "A link", "a": 3, "b": 7}]}),
            _ => json!({}),
        })
    }
}

#[test]
fn edit_of_a_cabinet_on_a_base_holds_it_there_not_on_its_line() {
    let dialog = json!({"doors": 2, "width": 600, "drawers": 0, "handles": "none", "plinth": "yes",
        "shelf_pins": false, "labels": "no", "fronts": "overlay"});
    let mut called = Vec::new();
    execute("edit", &dialog, &mut on_bench(true, &mut called)).unwrap();
    // back where it stood (the base's height), not moved onto its line, and held to the base
    let moved_onto_line = called
        .iter()
        .any(|(c, a)| c == "occurrence.move" && a.get("translate").is_some());
    assert!(!moved_onto_line, "placed along its line");
    assert!(called
        .iter()
        .any(|(c, a)| c == "occurrence.move" && a.get("to_matrix").is_some()));
    let link = called
        .iter()
        .find(|(c, a)| c == "joint.create" && a["name"] == "A link")
        .map(|c| &c.1);
    assert_eq!(
        link.map(|a| &a["a"]["occurrence"]),
        Some(&json!("Bench:1")),
        "{called:?}"
    );
    // the base gone: the line places it again, and nothing holds it to a base
    let mut called = Vec::new();
    execute("edit", &dialog, &mut on_bench(false, &mut called)).unwrap();
    assert!(called
        .iter()
        .any(|(c, a)| c == "occurrence.move" && a.get("translate").is_some()));
    assert!(!called
        .iter()
        .any(|(c, a)| c == "joint.create" && a["name"] == "A link"));
}

#[test]
fn mobile_base_run_again_grounds_what_it_held_before_deleting_itself() {
    let mut called = Vec::new();
    let _ = execute(
        "base",
        &json!({"name": "Bench"}),
        &mut on_bench(true, &mut called),
    );
    let at = |command: &str, args: Value| called.iter().position(|c| c.0 == command && c.1 == args);
    let grounded = at(
        "occurrence.ground",
        json!({"occurrence": "A:1", "grounded": true}),
    );
    let deleted = at("component.delete", json!({"component": "Bench"}));
    assert!(grounded.is_some() && deleted.is_some(), "{called:?}");
    assert!(grounded < deleted, "grounded after the base was deleted");
}

#[test]
fn apply_settings_puts_a_cabinet_on_a_base_back_on_its_line_and_the_base_under_it() {
    // Edit: the base holds it; Apply settings with the line read: the line, then a new base
    assert_eq!(
        on_base_or_line(Some("Bench"), false, true),
        (Some("Bench"), None)
    );
    assert_eq!(
        on_base_or_line(Some("Bench"), true, true),
        (None, Some("Bench"))
    );
    // a line that cannot be read: the base holds it, also in Apply settings
    assert_eq!(
        on_base_or_line(Some("Bench"), true, false),
        (Some("Bench"), None)
    );
    assert_eq!(on_base_or_line(None, true, true), (None, None));
}

#[test]
fn apply_settings_puts_a_cabinet_on_a_base_back_on_its_line_then_makes_the_base_again() {
    let mut called = Vec::new();
    let _ = execute(
        "rebuild",
        &json!({"selection": []}),
        &mut on_bench(true, &mut called),
    );
    let onto_line =
        (called.iter()).position(|(c, a)| c == "occurrence.move" && a.get("translate").is_some());
    let base_again =
        (called.iter()).position(|(c, a)| c == "component.delete" && a["component"] == "Bench");
    assert!(onto_line.is_some() && base_again.is_some(), "{called:?}");
    assert!(onto_line < base_again);
}

#[test]
fn apply_settings_counts_the_base_made_again_as_a_progress_step() {
    // A on Bench: A, then Bench, each a step of two
    let mut called = Vec::new();
    let _ = execute(
        "rebuild",
        &json!({"selection": []}),
        &mut on_bench(true, &mut called),
    );
    let steps: Vec<(String, f64)> = (called.iter())
        .filter(|(c, _)| c == "_progress")
        .map(|(_, a)| {
            (
                a["message"].as_str().unwrap_or_default().to_string(),
                a["fraction"].as_f64().unwrap_or(-1.0),
            )
        })
        .collect();
    assert_eq!(
        steps,
        [
            ("A (1 of 2)".to_string(), 0.0),
            ("Bench (2 of 2)".to_string(), 0.5)
        ],
        "{called:?}"
    );
}

#[test]
fn apply_settings_says_why_a_line_was_not_read_for_a_cabinet_on_a_base() {
    // the line's sketch deleted: A stays on its base, and Apply settings' `lines` says why
    let mut called = Vec::new();
    let mut inner = on_bench(true, &mut called);
    let mut run = |command: &str, args: Value| match command {
        "document.inspect" => Ok(json!({"selection": [], "params": [], "sketches": [],
            "bodies": [{"name": "A Side L"}, {"name": "A Side R"}]})),
        _ => inner(command, args),
    };
    let reply = execute("rebuild", &json!({"selection": []}), &mut run).unwrap();
    let said = reply["lines"]["A"].as_str().unwrap_or_default();
    assert!(
        said.contains("no longer in the design") && said.contains("left where it stood"),
        "{reply}"
    );
    drop(inner);
    // held to the base again, not placed along the line; and the base made again under it, as
    // Apply settings does for every base (#198), so its frame follows a resize
    assert!(called
        .iter()
        .any(|(c, a)| c == "joint.create" && a["a"]["occurrence"] == "Bench:1"));
    assert!(!called
        .iter()
        .any(|(c, a)| c == "occurrence.move" && a.get("translate").is_some()));
    assert!(called
        .iter()
        .any(|(c, a)| c == "component.delete" && a["component"] == "Bench"));
}

#[test]
fn apply_settings_refuses_a_call_without_a_selection() {
    // #335: a script's `plugin.run` passes the fields through unchecked (the entry has no
    // conditions), so a call that leaves the selection out must be refused here, not read as
    // every cabinet: only an explicit `[]` means that.
    let mut run = |_: &str, _: Value| -> Result<Value, String> { Err("the app was called".into()) };
    let err = execute("rebuild", &json!({}), &mut run).unwrap_err();
    assert_eq!(
        err,
        "Pick a part of each cabinet to apply the settings to, or send [] for every cabinet"
    );
    // an explicit `[]` means every cabinet: the run goes on, and A is built again
    let mut called = Vec::new();
    let reply = execute(
        "rebuild",
        &json!({"selection": []}),
        &mut on_bench(true, &mut called),
    )
    .unwrap();
    assert_eq!(reply["applied"], json!(["A"]), "{reply}");
}

#[test]
fn connector_bolt_cuts_keep_their_names_skip_what_is_there_and_bore_across_the_side() {
    // #260: one bolt between A Side R and B Side L, as base::bolts gives it
    let hole = [[582.0, 135.5, 345.5], [618.0, 144.5, 354.5]];
    let bores = [
        [[582.0, 130.0, 340.0], [588.0, 150.0, 360.0]],
        [[612.0, 130.0, 340.0], [618.0, 150.0, 360.0]],
    ];
    let bolt = (
        ["A Side R".to_string(), "B Side L".to_string()],
        1,
        hole,
        bores,
    );
    let wanted = bolt_cuts(&[bolt], crate::base::BoltSize::WOODWORK);
    let names: Vec<&str> = wanted.iter().map(|w| w.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "A Side R connector bolt 1 to B Side L",
            "A Side R connector counterbore 1 to B Side L",
            "B Side L connector hole 1 to A Side R",
            "B Side L connector counterbore 1 to A Side R",
        ]
    );
    // cut in each cabinet at the origin; the bolt already in the timeline is left as it is
    let side = |name: &str, x: f64| json!({"name": name, "bbox": {"min": [x, 0, 170], "max": [x + 18.0, 560, 890]}});
    let now = json!({"bodies": [side("A Side L", 0.0), side("A Side R", 582.0),
        side("B Side L", 600.0), side("B Side R", 1182.0)]});
    let square = json!([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]);
    let tree = json!({"components": [
        {"id": 1, "name": "A", "occurrences": [{"id": 2, "parent": 0, "transform": square}]},
        {"id": 3, "name": "B", "occurrences": [{"id": 4, "parent": 0, "transform": square}]}]});
    let mut cylinders: Vec<Value> = Vec::new();
    let mut run = |command: &str, args: Value| {
        if command == "solid.cylinder" {
            cylinders.push(args);
        }
        Ok(match command {
            "component.list" => tree.clone(),
            _ => json!({}),
        })
    };
    let had = ["A Side R connector bolt 1 to B Side L".to_string()];
    cut_world(&now, &wanted, &had, Vec::new(), &mut run).unwrap();
    let cut: Vec<&str> = cylinders
        .iter()
        .filter_map(|c| c["name"].as_str())
        .collect();
    assert_eq!(cut.len(), 3, "{cut:?}");
    assert!(!cut.contains(&"A Side R connector bolt 1 to B Side L"));
    // a 6 x 20 x 20 counterbore runs along x, 6 deep, not along a 20 mm size
    let bore = (cylinders.iter())
        .find(|c| c["name"] == "A Side R connector counterbore 1 to B Side L")
        .unwrap();
    assert_eq!(bore["axis"], json!([1, 0, 0]));
    assert_eq!(
        (bore["height"].as_str(), bore["diameter"].as_str()),
        (Some("6 mm"), Some("20 mm"))
    );
}

/// The boards of cabinets `A` (at the origin) and `B` (its left side against A's right) on the
/// floor, each 600 wide, 560 deep and 720 high with 18 mm sides, and `A End panel L` on A's left.
fn bolted_boards() -> Value {
    let side = |name: &str, x: f64| json!({"name": name, "bbox": {"min": [x, -280.0, 0.0], "max": [x + 18.0, 280.0, 720.0]}});
    json!([
        side("A Side L", 0.0),
        side("A Side R", 582.0),
        side("B Side L", 600.0),
        side("B Side R", 1182.0),
        side("A End panel L", -18.0)
    ])
}

/// An app with `bolted_boards`' cabinets (B with `b`, C with `c`), A's component remembering
/// `extras`, and `timeline` already in the design. `inspect.measure` answers `bodies` before A
/// is deleted and `later` after it, and B's component has moved by `moves` then, a quarter turn
/// when `turned`. The connector holes the boards have are the ones they were drilled at
/// (`drilled`, the boards as they were then; the ones measured before the rebuild when it is
/// none), moved with the cabinet that moved. Each call is kept with its arguments.
#[allow(clippy::too_many_arguments)]
fn beside_another<'a>(
    called: &'a mut Vec<(String, Value)>,
    extras: Value,
    timeline: Vec<String>,
    b: bool,
    c: bool,
    bodies: Value,
    later: Value,
    moves: [f64; 3],
    turned: bool,
    drilled: Option<Value>,
) -> impl FnMut(&str, Value) -> Result<Value, String> + 'a {
    let at = |by: [f64; 3]| {
        let mut matrix = json!([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]);
        matrix[3] = json!([by[0], by[1], by[2], 1]);
        matrix
    };
    // a quarter turn about Z, with `at`'s translation
    let turned_at = move |by: [f64; 3]| {
        let mut matrix = at(by);
        matrix[0] = json!([0, 1, 0, 0]);
        matrix[1] = json!([-1, 0, 0, 0]);
        matrix
    };
    let mut components = vec![json!({"id": 1, "name": "A",
        "occurrences": [{"id": 7, "parent": 0, "transform": at([0.0; 3]), "grounded": true}]})];
    if b {
        components.push(json!({"id": 2, "name": "B",
            "occurrences": [{"id": 8, "parent": 0, "transform": at([0.0; 3]), "grounded": true}]}));
    }
    if c {
        components.push(json!({"id": 3, "name": "C",
            "occurrences": [{"id": 9, "parent": 0, "transform": at([0.0; 3]), "grounded": true}]}));
    }
    let about = json!({"metadata": {edit::KEY: {"entry": "cabinet",
        "params": {"name": "A", "shelves": 0, "doors": 0}, "extras": extras}}});
    let timeline: Vec<Value> = timeline.into_iter().map(|n| json!({"name": n})).collect();
    let mut deleted = false;
    move |command: &str, args: Value| {
        called.push((command.to_string(), args.clone()));
        Ok(match command {
            "document.inspect" => json!({"selection": [{"name": "A Side L"}],
                "params": [{"name": "A_thickness", "value": 18.0}], "sketches": [],
                "timeline": timeline, "bodies": []}),
            "inspect.measure" => {
                json!({"bodies": if deleted { later.clone() } else { bodies.clone() }})
            }
            "model.faces" => {
                // the connector holes the boards have: the pattern they were drilled at
                let boards = json!({"bodies": drilled.clone().unwrap_or_else(|| bodies.clone())});
                let mut cabinets = vec!["A".to_string()];
                if b {
                    cabinets.push("B".to_string());
                }
                if c {
                    cabinets.push("C".to_string());
                }
                let holes = crate::base::bolts(&boards, &cabinets, crate::base::BoltSize::WOODWORK)
                    .unwrap_or_default();
                let faces: Vec<Value> = (holes.iter())
                    .map(|(_, _, hole, _)| {
                        let centre =
                            |axis: usize| (hole[0][axis] + hole[1][axis]) / 2.0 + moves[axis];
                        json!({"centroid": [centre(0), centre(1), centre(2)],
                            "cylinder": {"radius": crate::base::BOLT_D / 2.0}})
                    })
                    .collect();
                json!({"faces": faces})
            }
            "component.metadata" if args["component"] == "A" => about.clone(),
            "component.metadata" => json!({"metadata": {edit::KEY: {"entry": "cabinet",
                "params": {"name": "B"}}}}),
            "component.list" => {
                let mut all = components.clone();
                if deleted && b {
                    all[1]["occurrences"][0]["transform"] =
                        if turned { turned_at(moves) } else { at(moves) };
                }
                json!({"components": all, "active": 0})
            }
            "joint.list" => json!({"joints": []}),
            "component.create" => json!({"occurrence": "A:1"}),
            "component.delete" => {
                deleted = true;
                json!({})
            }
            _ => json!({}),
        })
    }
}

/// `beside_another`'s app, with A built again: the reply, and every command with its arguments.
fn rebuilt_with(extras: Value, timeline: Vec<String>, b: bool) -> (Value, Vec<(String, Value)>) {
    rebuilt_with_bodies(extras, timeline, b, bolted_boards())
}

/// The same, with the bodies the app measures: a side too thin for a bolt is one of them.
fn rebuilt_with_bodies(
    extras: Value,
    timeline: Vec<String>,
    b: bool,
    bodies: Value,
) -> (Value, Vec<(String, Value)>) {
    rebuilt_after(
        extras,
        timeline,
        b,
        false,
        bodies.clone(),
        bodies,
        [0.0; 3],
        false,
    )
}

/// The same, with the bodies the app measures before A is built again (`before`) and after it
/// (`after`), how far B's component moved meanwhile (`moves`), and whether it was turned.
#[allow(clippy::too_many_arguments)]
fn rebuilt_after(
    extras: Value,
    timeline: Vec<String>,
    b: bool,
    c: bool,
    before: Value,
    after: Value,
    moves: [f64; 3],
    turned: bool,
) -> (Value, Vec<(String, Value)>) {
    rebuilt_after_drilled(extras, timeline, b, c, before, after, moves, turned, None)
}

/// `rebuilt_after`, with the boards the connector holes were drilled at, when they are not the
/// ones the app measures before the rebuild: a cabinet whose size was changed in Parameters
/// keeps its holes where they were drilled (#382).
#[allow(clippy::too_many_arguments)]
fn rebuilt_after_drilled(
    extras: Value,
    timeline: Vec<String>,
    b: bool,
    c: bool,
    before: Value,
    after: Value,
    moves: [f64; 3],
    turned: bool,
    drilled: Option<Value>,
) -> (Value, Vec<(String, Value)>) {
    let mut called = Vec::new();
    let reply;
    {
        let mut run = beside_another(
            &mut called,
            extras.clone(),
            timeline,
            b,
            c,
            before.clone(),
            after,
            moves,
            turned,
            drilled,
        );
        let about = json!({"metadata": {edit::KEY: {"entry": "cabinet",
            "params": {"name": "A", "shelves": 0, "doors": 0}, "extras": extras}}});
        let design = json!({"params": [{"name": "A_thickness", "value": 18.0}], "sketches": []});
        let measure = json!({"bodies": before});
        let params = json!({"name": "A", "shelves": 0, "doors": 0});
        reply = rebuild(
            "A", &about, "cabinet", &params, None, &design, &measure, false, &mut run,
        )
        .unwrap();
    }
    (reply, called)
}

/// `bodies` with A's sides `height` high instead of 720.
fn a_side_of_height_in(mut bodies: Value, height: f64) -> Value {
    for body in bodies.as_array_mut().into_iter().flatten() {
        let side = body["name"].as_str().unwrap_or_default();
        if side.starts_with("A Side") {
            body["bbox"]["max"][2] = json!(height);
        }
    }
    bodies
}

/// `bolted_boards` with A's sides `height` high instead of 720.
fn a_side_of_height(height: f64) -> Value {
    a_side_of_height_in(bolted_boards(), height)
}

/// Three cabinets in one bolted run: each 600 wide with 18 mm sides, 560 deep and 720 high,
/// their left sides at `at`.
fn run_of_three(at: [f64; 3]) -> Value {
    let side = |name: &str, x: f64| json!({"name": name, "bbox": {"min": [x, -280.0, 0.0], "max": [x + 18.0, 280.0, 720.0]}});
    let mut all = Vec::new();
    for (name, x) in ["A", "B", "C"].iter().zip(at) {
        all.push(side(&format!("{name} Side L"), x));
        all.push(side(&format!("{name} Side R"), x + 582.0));
    }
    json!(all)
}

/// What the last `component.metadata.set` of a rebuild left as the cabinet's `extras`.
fn kept_extras(called: &[(String, Value)]) -> Option<Value> {
    let set = |(c, a): &&(String, Value)| {
        c == "component.metadata.set" && a["values"][edit::KEY]["extras"].is_array()
    };
    called
        .iter()
        .rfind(set)
        .map(|(_, a)| a["values"][edit::KEY]["extras"].clone())
}

#[test]
fn rebuild_drills_the_connector_bolts_it_remembers_after_placing_the_cabinet() {
    // #299: A remembers the bolts run over A and B. Built again, it drills them: four holes and
    // their counterbores on each touching side, after the cabinet is back where it stood, and
    // not the one B still has (a neighbour's holes are not cut twice). B survives the rebuild;
    // its cut is the retained one.
    let extras = json!([{"entry": "bolts", "params": {"cabinets": ["A", "B"]}}]);
    let had = "B Side L connector hole 1 to A Side R".to_string();
    let (reply, called) = rebuilt_with(extras.clone(), vec![had.clone()], true);
    let cut: Vec<&str> = (called.iter())
        .filter(|(c, _)| c == "solid.cylinder")
        .filter_map(|(_, a)| a["name"].as_str())
        .collect();
    assert_eq!(cut.len(), 15, "{cut:?}");
    assert!(!cut.contains(&had.as_str()), "cut again what was there");
    assert!(cut.contains(&"A Side R connector bolt 1 to B Side L"));
    // after the cabinet was put back where it stood
    let moved = (called.iter())
        .rposition(|(c, a)| c == "occurrence.move" && a.get("to_matrix").is_some())
        .expect("placed");
    let first = (called.iter())
        .position(|(c, _)| c == "solid.cylinder")
        .expect("a cut");
    assert!(moved < first, "{called:?}");
    // the cabinet still remembers them
    assert_eq!(kept_extras(&called), Some(extras), "{reply}");
    assert!(reply["extras_dropped"].is_null(), "{reply}");
}

#[test]
fn rebuild_makes_the_end_panel_it_remembers_again() {
    // #299: a panel extra is today's panel, made before the cabinet is placed, and remembered
    let extras = json!([{"entry": "panel",
        "params": {"kind": "end", "side": "left"}}]);
    let (_, called) = rebuilt_with(extras.clone(), Vec::new(), true);
    assert!(
        called
            .iter()
            .any(|(c, a)| c == "solid.box" && a["body_name"] == "A End panel L"),
        "{called:?}"
    );
    assert_eq!(kept_extras(&called), Some(extras));
}

#[test]
fn rebuild_drops_a_bolts_extra_whose_cabinet_is_gone_and_says_so() {
    // #299: B is gone, so the entry leaves A's list, the reply says why and the build goes on
    let extras = json!([{"entry": "bolts", "params": {"cabinets": ["A", "B"]}}]);
    let (reply, called) = rebuilt_with(extras, Vec::new(), false);
    assert_eq!(
        reply["extras_dropped"],
        json!(["bolts with B: no longer touching"])
    );
    assert_eq!(kept_extras(&called), Some(json!([])));
    assert!(!called.iter().any(|(c, _)| c == "solid.cylinder"));
}

#[test]
fn rebuild_drops_a_bolts_extra_whose_side_is_too_thin_and_says_so() {
    // #299: a side thinner than a counterbored bolt needs refuses `base::bolts`; the entry
    // leaves A's list with that reason and the build goes on, instead of failing the whole run
    let extras = json!([{"entry": "bolts", "params": {"cabinets": ["A", "B"]}}]);
    let side = |name: &str, x: f64| {
        let thick = match name {
            "A Side R" | "B Side L" => 11.0,
            _ => 18.0,
        };
        json!({"name": name, "bbox": {"min": [x, -280.0, 0.0], "max": [x + thick, 280.0, 720.0]}})
    };
    let bodies = json!([
        side("A Side L", 0.0),
        side("A Side R", 582.0),
        side("B Side L", 593.0),
        side("B Side R", 1175.0),
    ]);
    let (reply, called) = rebuilt_with_bodies(extras, Vec::new(), true, bodies);
    assert_eq!(
        reply["extras_dropped"],
        json!([
            "`A Side R` is too thin for a counterbored connector bolt: sides need 12 mm or more"
        ])
    );
    assert_eq!(kept_extras(&called), Some(json!([])));
    assert!(!called.iter().any(|(c, _)| c == "solid.cylinder"));
}

#[test]
fn rebuild_drops_a_bolts_extra_whose_overlap_changed_and_says_so() {
    // #382: A is lower now, so a pattern at a quarter and three quarters of where the sides
    // touch would move up and miss the holes B still has. The entry leaves A's list with that
    // reason and no hole is cut, instead of drilling a pattern that cannot join the two.
    let extras = json!([{"entry": "bolts", "params": {"cabinets": ["A", "B"]}}]);
    let had = "B Side L connector hole 1 to A Side R".to_string();
    let (reply, called) = rebuilt_after(
        extras,
        vec![had],
        true,
        false,
        bolted_boards(),
        a_side_of_height(500.0),
        [0.0; 3],
        false,
    );
    assert_eq!(
        reply["extras_dropped"],
        json!(["bolts with B: the overlap changed, the holes would not line up"])
    );
    assert_eq!(kept_extras(&called), Some(json!([])));
    assert!(!called.iter().any(|(c, _)| c == "solid.cylinder"));
}

#[test]
fn rebuild_drops_a_bolts_extra_whose_height_changed_in_parameters() {
    // #382: A's height was changed in Parameters before the Edit, so the holes B still has are
    // where they were drilled, at the old height. A pattern of the overlap now would miss them:
    // the entry leaves A's list with that reason and no hole is cut, instead of drilling a
    // pattern that cannot join the two.
    let extras = json!([{"entry": "bolts", "params": {"cabinets": ["A", "B"]}}]);
    let had = "B Side L connector hole 1 to A Side R".to_string();
    let (reply, called) = rebuilt_after_drilled(
        extras,
        vec![had],
        true,
        false,
        a_side_of_height(650.0),
        a_side_of_height(650.0),
        [0.0; 3],
        false,
        Some(bolted_boards()),
    );
    assert_eq!(
        reply["extras_dropped"],
        json!(["bolts with B: the overlap changed, the holes would not line up"])
    );
    assert_eq!(kept_extras(&called), Some(json!([])));
    assert!(!called.iter().any(|(c, _)| c == "solid.cylinder"));
}

#[test]
fn rebuild_keeps_the_bolts_where_a_taller_cabinet_covers_them() {
    // #382: A is taller than B now, so where they touch is B's side as it was and the holes stay
    // where B has them: the entry is kept and the pattern is cut again.
    let extras = json!([{"entry": "bolts", "params": {"cabinets": ["A", "B"]}}]);
    let had = "B Side L connector hole 1 to A Side R".to_string();
    let (reply, called) = rebuilt_after(
        extras,
        vec![had],
        true,
        false,
        bolted_boards(),
        a_side_of_height(900.0),
        [0.0; 3],
        false,
    );
    assert!(reply["extras_dropped"].is_null(), "{reply}");
    let cut = (called.iter())
        .filter(|(c, _)| c == "solid.cylinder")
        .count();
    assert_eq!(cut, 15, "{called:?}");
}

#[test]
fn rebuild_keeps_the_bolts_where_b_moved_them_with_itself() {
    // #382: A is deeper and B moved back with it, so B's holes went too and the pattern A cuts
    // still meets them. The old pattern is judged with B's box where B now stands.
    let extras = json!([{"entry": "bolts", "params": {"cabinets": ["A", "B"]}}]);
    let had = "B Side L connector hole 1 to A Side R".to_string();
    let side = |name: &str, x: f64, y: f64, y2: f64| json!({"name": name, "bbox": {"min": [x, y, 0.0], "max": [x + 18.0, y2, 720.0]}});
    let after = json!([
        side("A Side L", 0.0, -300.0, 300.0),
        side("A Side R", 582.0, -300.0, 300.0),
        side("B Side L", 600.0, -260.0, 300.0),
        side("B Side R", 1182.0, -260.0, 300.0),
    ]);
    let (reply, called) = rebuilt_after(
        extras,
        vec![had],
        true,
        false,
        bolted_boards(),
        after,
        [0.0, 20.0, 0.0],
        false,
    );
    assert!(reply["extras_dropped"].is_null(), "{reply}");
    let cut = (called.iter())
        .filter(|(c, _)| c == "solid.cylinder")
        .count();
    assert_eq!(cut, 15, "{called:?}");
}

#[test]
fn rebuild_drops_a_bolts_extra_whose_old_holes_cannot_be_located() {
    // #382: B was turned since the holes were drilled, so where its holes are now cannot be
    // worked out from its box. A pattern cut now could miss them, so none is cut and the entry
    // leaves the list with that reason.
    let extras = json!([{"entry": "bolts", "params": {"cabinets": ["A", "B"]}}]);
    let had = "B Side L connector hole 1 to A Side R".to_string();
    let (reply, called) = rebuilt_after(
        extras,
        vec![had],
        true,
        false,
        bolted_boards(),
        bolted_boards(),
        [0.0; 3],
        true,
    );
    assert_eq!(
        reply["extras_dropped"],
        json!(["bolts with B: the old holes cannot be located"])
    );
    assert_eq!(kept_extras(&called), Some(json!([])));
    assert!(!called.iter().any(|(c, _)| c == "solid.cylinder"));
}

#[test]
fn rebuild_keeps_a_pair_whose_own_holes_are_all_gone() {
    // #382: A, B and C were bolted in one run and only a B–C hole is left in the design. A is
    // made lower, so a pattern at the new overlap differs from where A–B was drilled — but no
    // A–B hole is left to miss, so both sides get that pattern and the entry stays. A retained
    // hole of another pair must not drop it.
    let extras = json!([{"entry": "bolts", "params": {"cabinets": ["A", "B", "C"]}}]);
    let had = "C Side L connector hole 1 to B Side R".to_string();
    let (reply, called) = rebuilt_after(
        extras,
        vec![had.clone()],
        true,
        true,
        run_of_three([0.0, 600.0, 1200.0]),
        a_side_of_height_in(run_of_three([0.0, 600.0, 1200.0]), 500.0),
        [0.0; 3],
        false,
    );
    assert!(reply["extras_dropped"].is_null(), "{reply}");
    let cut: Vec<&str> = (called.iter())
        .filter(|(c, _)| c == "solid.cylinder")
        .filter_map(|(_, a)| a["name"].as_str())
        .collect();
    assert!(
        cut.contains(&"A Side R connector bolt 1 to B Side L"),
        "{cut:?}"
    );
    assert!(
        cut.contains(&"B Side L connector hole 1 to A Side R"),
        "{cut:?}"
    );
    assert!(!cut.contains(&had.as_str()), "cut again what was there");
}

#[test]
fn rebuild_drops_a_bolts_extra_when_the_cabinet_touches_nobody() {
    // #382: A, B and C were bolted in one run; A was moved clear of both. The B–C pattern keeps
    // the run's holes, but none of them is A's, so A's entry leaves the list and nothing is cut.
    let extras = json!([{"entry": "bolts", "params": {"cabinets": ["A", "B", "C"]}}]);
    let had = "C Side L connector hole 1 to B Side R".to_string();
    let (reply, called) = rebuilt_after(
        extras,
        vec![had],
        true,
        true,
        run_of_three([0.0, 1000.0, 1600.0]),
        run_of_three([0.0, 1000.0, 1600.0]),
        [0.0; 3],
        false,
    );
    assert_eq!(
        reply["extras_dropped"],
        json!(["bolts with B, C: no longer touching"])
    );
    assert_eq!(kept_extras(&called), Some(json!([])));
    assert!(!called.iter().any(|(c, _)| c == "solid.cylinder"));
}

#[test]
fn the_hardware_definitions_are_hidden_where_they_are_made() {
    // `HOME`'s placement: a new one by `component.create`'s reply, an existing one from the tree
    let hidden = |components: Value| {
        let mut called: Vec<(String, Value)> = Vec::new();
        let mut run = |command: &str, args: Value| {
            called.push((command.to_string(), args.clone()));
            Ok(match command {
                "component.list" => json!({"active": 0, "components": components.clone()}),
                "component.create" if args["name"] == hardware::HOME => json!({"occurrence": 9}),
                _ => json!({}),
            })
        };
        let copy = ("occurrence.copy", json!({"component": hardware::HINGE}));
        let _ = component(
            (vec![copy], json!({"name": "Cabinet"})),
            &json!({}),
            "",
            &mut run,
        );
        (called.into_iter())
            .filter(|c| c.0 == "browser.visibility")
            .map(|c| c.1)
            .collect::<Vec<_>>()
    };
    let hide = |id: i64| vec![json!({"visible": false, "paths": [[id]]})];
    assert_eq!(hidden(json!([{"name": "Untitled"}])), hide(9));
    let home = json!({"name": hardware::HOME, "occurrences": [{"id": 4}]});
    assert_eq!(hidden(json!([{"name": "Untitled"}, home])), hide(4));
    // all there already: nothing made, nothing hidden again
    let hinge = json!({"name": hardware::HINGE});
    assert!(hidden(json!([{"name": "Untitled"}, home, hinge])).is_empty());
}

#[test]
fn mobile_base_builds_a_cabinet_with_a_plinth_again_without_it() {
    // #281: A remembered with a plinth is built again with plinth 0 before it is lifted; with
    // none it is left as it is
    for (plinth, rebuilt) in [(100, true), (0, false)] {
        let mut called = Vec::new();
        {
            let mut inner = on_bench(true, &mut called);
            let mut run = |command: &str, args: Value| match command {
                "component.metadata" if args["component"] == "A" => {
                    Ok(json!({"metadata": {edit::KEY: {"entry": "cabinet",
                        "params": {"name": "A", "doors": 1, "plinth": plinth},
                        "link": {"to": "Bench", "place": "base"}}}}))
                }
                _ => inner(command, args),
            };
            let _ = execute("base", &json!({"name": "Bench"}), &mut run);
        }
        let deleted = called
            .iter()
            .any(|(c, a)| c == "component.delete" && a["component"] == "A");
        assert_eq!(deleted, rebuilt, "plinth {plinth}");
        let remembered = called.iter().find(|(c, a)| {
            c == "component.metadata.set" && a["values"][edit::KEY]["params"]["name"] == "A"
        });
        if rebuilt {
            let params = &remembered.expect("A remembered").1["values"][edit::KEY]["params"];
            assert_eq!(params["plinth"], 0, "{params}");
        }
    }
}

#[test]
fn a_base_made_again_changes_its_joinery_parameters_not_adds_them() {
    // #292: Bench has its frame joints' parameters already: they are changed (the screws'
    // count), a count no longer used goes to 0 (the plain screws', #365), none is added twice, and the
    // base's file does not keep `_existing`
    let mut called = Vec::new();
    {
        let mut inner = on_bench(true, &mut called);
        let mut run = |command: &str, args: Value| match command {
            "document.inspect" => Ok(json!({"selection": [{"name": "A Side L"}],
                "params": [{"name": "Bench_joint_edge", "value": 17.5},
                    {"name": "Bench_pocket_screws", "value": 8.0}, {"name": "Bench_screws", "value": 24.0}],
                "sketches": [], "bodies": [{"name": "A Side L"}, {"name": "A Side R"}]})),
            _ => inner(command, args),
        };
        let _ = execute("base", &json!({"name": "Bench"}), &mut run);
    }
    let named = |command: &str, name: &str| {
        (called.iter())
            .filter(|(c, a)| c == command && a["name"] == name)
            .map(|c| c.1.clone())
            .collect::<Vec<_>>()
    };
    assert!(
        named("parameters.add", "Bench_joint_edge").is_empty(),
        "{called:?}"
    );
    assert!(named("parameters.add", "Bench_pocket_screws").is_empty());
    let screws = named("parameters.change", "Bench_pocket_screws");
    assert!(screws.len() == 1 && screws[0]["expression"].as_str().unwrap().contains("max(2"));
    assert_eq!(
        named("parameters.change", "Bench_screws")[0]["expression"],
        "0"
    );
    let file = called
        .iter()
        .find(|(c, a)| c == "_put_blob" && a["name"] == base::file("Bench"));
    let file = file.expect("the base's file written");
    assert!(file.1["data"].get("_existing").is_none(), "{file:?}");
}

#[test]
fn a_base_may_not_share_its_parameters_prefix_with_another_component() {
    // #292: base `A 1` would write `A_1_screws`..., cabinet `A-1`'s prefix too
    let mut called = Vec::new();
    let mut inner = on_bench(false, &mut called);
    let mut run = |command: &str, args: Value| match command {
        "component.list" => {
            Ok(json!({"components": [{"id": 1, "name": "A-1", "occurrences": []}]}))
        }
        _ => inner(command, args),
    };
    let err = execute("base", &json!({"name": "A 1"}), &mut run).unwrap_err();
    assert!(
        err.contains("would share its parameters with `A-1`"),
        "{err}"
    );
}

#[test]
fn height_from_a_line_on_a_base_is_the_line_less_the_lift() {
    // #293: 1200 mm line, dimension `Run`, a cabinet lowered 101.6 mm (4 in) for its base
    let sketch = json!({
        "name": "Wall line",
        "curves": [{"id": "l1", "type": "line", "start": "l1.start", "end": "l1.end"}],
        "points": [{"id": "l1.start", "world": [0.0, 0.0, 0.0]}, {"id": "l1.end", "world": [1200.0, 0.0, 0.0]}],
        "constraints": [{"type": "length", "l": 0, "param": "Run"}],
    });
    let mut run = |_: &str, _: Value| Ok(sketch.clone());
    let design = json!({"params": [], "sketches": [{"id": 1}, {"id": 2}]});
    let line = json!([{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}]);
    let tall = json!([{"type": "external_sketch_curve", "sketch": 2, "id": "l1"}]);
    for (unit, over) in [("mm", "Run - 101.6 mm"), ("in", "Run - 4 in")] {
        let mut p = json!({"unit": unit, "line": line, "height_line": tall, "base_lift": 101.6});
        along_line(&mut p, &design, &mut run).unwrap();
        assert_eq!(p["height"], json!(1098.4), "{unit}");
        assert_eq!(p["_line"]["height"], over);
    }
}

#[test]
fn a_height_from_a_line_without_a_driving_dimension_is_a_number() {
    // #332: a line with no driving dimension (an edge, or a sketch line nobody dimensioned)
    // gives no expression to follow: the height is the number the line is read at, and the
    // cabinet keeps it when the line is read again. The run's expression must not take its
    // place: the cabinet would stop following the line.
    let sketch = json!({
        "name": "Wall line",
        "curves": [{"id": "l1", "type": "line", "start": "l1.start", "end": "l1.end"}],
        "points": [{"id": "l1.start", "world": [0.0, 0.0, 0.0]}, {"id": "l1.end", "world": [900.0, 0.0, 0.0]}],
    });
    let mut run = |_: &str, _: Value| Ok(sketch.clone());
    let design = json!({"params": [], "sketches": [{"id": 1}, {"id": 2}]});
    let line = json!([{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}]);
    let tall = json!([{"type": "external_sketch_curve", "sketch": 2, "id": "l1"}]);
    // (900 mm is a round number of mm, whatever the cabinet's unit)
    for unit in ["mm", "in"] {
        let mut p = json!({"unit": unit, "line": line, "height_line": tall});
        along_line(&mut p, &design, &mut run).unwrap();
        assert_eq!(p["height"], json!(900.0), "{unit}");
        assert_eq!(p["_line"]["height"], "900 mm", "{unit}");
    }
    // on a base that keeps the overall height: the number is the line less the lift
    let mut p = json!({"line": line, "height_line": tall, "base_lift": 170});
    along_line(&mut p, &design, &mut run).unwrap();
    assert_eq!(p["height"], json!(730.0));
    assert_eq!(p["_line"]["height"], "730 mm");
}

#[test]
fn apply_settings_gives_a_cabinet_off_its_base_its_height_back() {
    // #303: A was lowered 100 mm for Bench, which is gone: built again 100 mm taller, no lift
    let mut called = Vec::new();
    {
        let mut inner = on_bench(false, &mut called);
        let mut run = |command: &str, args: Value| match command {
            "component.metadata" if args["component"] == "A" => {
                Ok(json!({"metadata": {edit::KEY: {"entry": "cabinet",
                    "params": {"name": "A", "doors": 1, "height": 800, "base_lift": 100},
                    "link": {"to": "Bench", "place": "base"}}}}))
            }
            _ => inner(command, args),
        };
        let _ = execute(
            "rebuild",
            &json!({"selection": [], "with": "made"}),
            &mut run,
        );
    }
    let made = called.iter().find(|(c, a)| {
        c == "component.metadata.set" && a["values"][edit::KEY]["params"]["name"] == "A"
    });
    let params = &made.expect("A built again").1["values"][edit::KEY]["params"];
    assert_eq!(
        (params["height"].clone(), params["base_lift"].clone()),
        (json!(900.0), json!(0.0)),
        "{params}"
    );
}

#[test]
fn a_worktop_made_again_by_a_base_ignores_what_is_selected() {
    // Preview keeps the selection (a board of the base) through `select.clear`
    let remembered = json!({"metadata": {edit::KEY: {"entry": "worktop",
        "params": {"name": "Worktop"}, "cabinets": ["A"]}}});
    let mut called = Vec::new();
    let mut inner = on_bench(true, &mut called);
    let mut run = |command: &str, args: Value| match command {
        "document.inspect" => Ok(
            json!({"selection": [{"name": "Bench Frame front"}], "params": [],
            "bodies": [{"name": "A Side L"}, {"name": "Bench Frame front"}]}),
        ),
        "component.list" => Ok(json!({"components": [
            {"id": 1, "name": "A", "occurrences": []}, {"id": 4, "name": "Worktop", "occurrences": []}]})),
        "component.metadata" if args["component"] == "Worktop" => Ok(remembered.clone()),
        _ => inner(command, args),
    };
    let again = json!({"name": "Worktop", "selection": [], "_remake": true});
    let err = execute("worktop", &again, &mut run)
        .err()
        .unwrap_or_default();
    assert!(!err.contains("is not part of"), "{err}");
    let no_flag = json!({"name": "Worktop", "selection": []});
    let err = execute("worktop", &no_flag, &mut run).unwrap_err();
    assert!(err.contains("is not part of"), "{err}");
}

/// The Worktop hook's reply for bodies picked in its field, with these files stored.
fn worktop_hook(files: &[(&str, Value)], picks: &[&str]) -> Value {
    worktop_hook_in(files, picks, "mm")
}

/// `worktop_hook` in a design in `units`.
fn worktop_hook_in(files: &[(&str, Value)], picks: &[&str], units: &str) -> Value {
    let picks: Vec<Value> = (picks.iter())
        .map(|b| json!({"type": "body", "name": b}))
        .collect();
    let mut run = |command: &str, args: Value| match command {
        "storage.get" => {
            let names: Vec<Value> = files.iter().map(|(n, _)| json!({"name": n})).collect();
            Ok(json!({"blobs": names}))
        }
        "_get_blob" => Ok((files.iter())
            .find(|(n, _)| args["name"] == *n)
            .map(|(_, d)| d.clone())
            .unwrap_or_default()),
        // every file's worktop has its first piece in the design, but "Gone"
        "document.inspect" => {
            let live: Vec<Value> = (files.iter())
                .filter_map(|(_, d)| d["name"].as_str())
                .filter(|n| *n != "Gone")
                .map(|n| json!(format!("{n} 1")))
                .collect();
            Ok(json!({"bodies": live, "selection": []}))
        }
        "_units" => Ok(json!(units)),
        _ => Ok(json!({"bodies": [], "selection": []})),
    };
    dialog("worktop", &json!({"selection": picks}), &mut run).unwrap()
}

#[test]
fn the_worktop_hook_starts_at_the_picked_worktops_values() {
    let kept = json!({"name": "Bench top", "left_overhang": 25, "dog_holes": "all"});
    let files = [
        ("worktop/Bench_top.json", kept),
        ("worktop/Bench.json", json!({"name": "Bench"})),
    ];
    let reply = worktop_hook(&files, &["Bench top 2"]);
    assert_eq!(reply["left_overhang"]["default"], 25, "{reply}");
    assert_eq!(reply["dog_holes"]["default"], "all");
    assert_eq!(reply["name"]["hint"], "Editing Bench top");
    // its tool's shelf too; any other body, or none, changes nothing
    assert_eq!(
        worktop_hook(&files, &["Bench top Tool shelf"])["name"]["default"],
        "Bench top"
    );
    // any other body, or none, or a file whose worktop is gone: only the material, thickness
    // and stock, as Woodwork settings stored them before #397 (here none: the defaults)
    let choices = crate::own::material_choices(&[], true, &[]);
    let defaults = json!({"material": {"default": "Oak", "choices": choices},
        "thickness": {"default": 38.0},
        "stock_depth": {"default": 610.0}, "stock_length": {"default": 3000.0}});
    assert_eq!(worktop_hook(&files, &["A Side L"]), defaults);
    let gone = [(
        "worktop/Gone.json",
        json!({"name": "Gone", "left_overhang": 5}),
    )];
    assert_eq!(worktop_hook(&gone, &["Gone 1"]), defaults);
    assert_eq!(worktop_hook(&files, &[]), defaults);
    // saved before #397, it has no material: the stored settings' stands for it; saved since,
    // its own
    assert_eq!(reply["material"]["default"], "Oak");
    let mdf = [(
        "worktop/Bench.json",
        json!({"name": "Bench", "material": "MDF"}),
    )];
    assert_eq!(
        worktop_hook(&mdf, &["Bench 1"])["material"]["default"],
        "MDF"
    );
}

#[test]
fn a_worktop_from_before_397_keeps_its_metric_sizes_in_an_inch_design() {
    // #466: it saved no thickness or stock; only a new worktop starts at round inches
    let files = [("worktop/Bench.json", json!({"name": "Bench"}))];
    let sizes = |reply: &Value| {
        ["thickness", "stock_depth", "stock_length"].map(|k| reply[k]["default"].as_f64())
    };
    let old = worktop_hook_in(&files, &["Bench 1"], "in");
    assert_eq!(
        sizes(&old),
        [Some(38.0), Some(610.0), Some(3000.0)],
        "{old}"
    );
    let new = worktop_hook_in(&files, &[], "in");
    assert_eq!(
        sizes(&new),
        [Some(38.1), Some(609.6), Some(3048.0)],
        "{new}"
    );
}

/// Material's All of it (#397) on `body` in a design with a cabinet A, a torsion box worktop
/// Bench and a base B: the bodies it gives `MDF`, and the metadata it writes.
fn all_of_it(body: &str) -> (Vec<String>, Vec<Value>) {
    let (bodies, written) = all_of(body, "MDF", json!({"material": "Oak"}));
    (bodies.unwrap(), written)
}

/// `all_of_it` giving `board`, the worktop and base remembering `params`.
fn all_of(body: &str, board: &str, params: Value) -> (Result<Vec<String>, String>, Vec<Value>) {
    let names = [
        "A Side L",
        "A Side R",
        "A Top",
        "Bench box Top",
        "Bench box Side L",
        "Bench box Divider 1",
        "Bench Tool shelf",
        "B Frame front",
        "B Kick front",
        "B Caster 1",
    ];
    let mut written = Vec::new();
    let mut run = |command: &str, args: Value| match command {
        "inspect.measure" => Ok(json!({"bodies": names.map(|n| json!({"name": n}))})),
        "component.list" => Ok(json!({"components": [{"name": "A"}, {"name": "Bench"},
            {"name": "Bench box"}, {"name": "B"}]})),
        "storage.get" => {
            Ok(json!({"blobs": [{"name": "base/B.json"}, {"name": "worktop/Bench.json"}]}))
        }
        "component.metadata" => {
            let entry = match args["component"].as_str() {
                Some("Bench") => "worktop",
                Some("B") => "base",
                // a torsion box's own component remembers nothing
                Some("Bench box") => "",
                _ => "cabinet",
            };
            Ok(json!({"metadata": {edit::KEY: {"entry": entry, "params": params}}}))
        }
        "component.metadata.set" | "_put_blob" => {
            written.push(args);
            Ok(json!({}))
        }
        "_get_blob" => Ok(json!({"name": "x", "material": "Oak"})),
        _ => Ok(json!({})),
    };
    let bodies = whole(body, board, &mut run);
    (bodies, written)
}

#[test]
fn material_all_of_it_takes_a_worktop_a_base_or_a_cabinet() {
    // one board of a torsion box: all of the worktop's but its tool's shelf, remembered
    let (bodies, written) = all_of_it("Bench box Divider 1");
    assert_eq!(
        bodies,
        ["Bench box Top", "Bench box Side L", "Bench box Divider 1"]
    );
    assert_eq!(written[0]["values"][edit::KEY]["params"]["material"], "MDF");
    assert_eq!(written[1]["data"]["material"], "MDF");
    // a base board: its boards, not its casters
    let (bodies, written) = all_of_it("B Kick front");
    assert_eq!(bodies, ["B Frame front", "B Kick front"]);
    assert_eq!(written[0]["component"], "B");
    // a cabinet's: its parts, nothing remembered
    let (bodies, written) = all_of_it("A Top");
    assert_eq!(bodies, ["A Side L", "A Side R", "A Top"]);
    assert!(written.is_empty());
}

#[test]
fn material_all_of_it_refuses_what_would_not_build_again() {
    // a torsion box in oak, refused before anything is remembered
    let torsion = json!({"material": "Birch plywood", "construction": "torsion"});
    let (err, written) = all_of("Bench box Top", "Oak", torsion);
    assert!(err
        .unwrap_err()
        .starts_with("a torsion box is made of sheet"));
    assert!(written.is_empty());
    // a timber frame stays timber
    let (err, written) = all_of("B Frame front", "MDF", json!({"frame_material": "timber"}));
    assert!(err.unwrap_err().contains("has a timber frame"));
    assert!(written.is_empty());
    // a base's dialog lists the four boards only: an own board goes on with Selected parts (#416)
    let (err, written) = all_of("B Frame front", "Walnut", json!({}));
    assert!(err
        .unwrap_err()
        .contains("give its boards `Walnut` with Selected parts"));
    assert!(written.is_empty());
}

#[test]
fn the_worktop_hook_leaves_the_dog_holes_alone() {
    // its reply names only the material, thickness and stock (and a picked worktop's saved
    // values): a dog hole size being typed is never refilled (#380)
    let reply = worktop_hook(&[], &[]);
    for key in ["dog_d", "dog_spacing", "box_height", "opening_margin"] {
        assert!(reply.get(key).is_none(), "{key}: {reply}");
    }
}

#[test]
fn drawers_runs_an_edit_of_the_picked_drawers_cabinet() {
    // #393: a drawer front picked, Remove: cabinet A's stack (its two Auto drawers) less drawer 1
    let side = json!({"name": "A Side L", "bbox": {"min": [0, -280, 0], "max": [18, 280, 720]}});
    let drawers = |action: &str, pick: &str| {
        let pick = json!([{"type": "body", "name": pick}]);
        let mut run = |command: &str, _: Value| {
            Ok(match command {
                "document.inspect" => json!({"selection": [], "params": []}),
                "inspect.measure" => json!({"bodies": [side.clone()]}),
                "component.metadata" => json!({"metadata": {edit::KEY: {"entry": "cabinet",
                    "params": {"name": "A", "drawers": 2, "shelves": 0}}}}),
                "component.list" => json!({"components": [{"id": 1, "name": "A",
                    "occurrences": [{"id": 2, "parent": 0, "transform": [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]}]}]}),
                "_get_blob" => json!({"shown": {}}),
                _ => json!({}),
            })
        };
        let params = json!({"selection": pick, "action": action, "front": 140, "kind": "box"});
        execute("drawers", &params, &mut run)
    };
    let reply = drawers("remove", "A Drawer 1 Front").unwrap();
    assert_eq!(reply["edited"], true, "{reply}");
    assert_eq!(
        reply["message"],
        "Drawers from the bottom: 357 mm box; 359 mm open above."
    );
    // the cabinet picked: only Add on top
    let refused = drawers("remove", "A Side L").unwrap_err();
    assert!(
        refused.contains("with the cabinet picked, Add on top"),
        "{refused}"
    );
}

#[test]
fn the_drawers_hook_starts_at_the_picked_drawer() {
    // #393: its height and kind from the cabinet's stack; a cabinet's board: Add on top
    let file = json!({"shown": {"drawer_stack": [
        {"front": 240, "kind": "box"}, {"front": 160, "kind": "sled"}]}});
    let mut run = |command: &str, _: Value| {
        Ok(match command {
            "inspect.measure" => {
                json!({"bodies": [{"name": "A Side L"}, {"name": "A Drawer 2 Front"}]})
            }
            "_get_blob" => file.clone(),
            _ => json!({}),
        })
    };
    let pick = |b: &str| json!({"selection": [{"type": "body", "name": b}]});
    let reply = dialog("drawers", &pick("A Drawer 2 Bottom"), &mut run).unwrap();
    assert_eq!(
        reply,
        json!({"action": {"default": "change"}, "front": {"default": 160.0}, "kind": {"default": "sled"}})
    );
    let reply = dialog("drawers", &pick("A Side L"), &mut run).unwrap();
    assert_eq!(reply, json!({"action": {"default": "top"}}));
}

#[test]
fn material_all_of_it_keeps_a_cabinet_named_like_a_box() {
    // a cabinet `Bench box` of its own beside the worktop `Bench`: its parts, nothing remembered
    let names = ["Bench box Side L", "Bench box Top", "Bench 1"];
    let mut written = Vec::new();
    let mut run = |command: &str, args: Value| match command {
        "inspect.measure" => Ok(json!({"bodies": names.map(|n| json!({"name": n}))})),
        "component.list" => Ok(json!({"components": [{"name": "Bench"}, {"name": "Bench box"}]})),
        "storage.get" => Ok(json!({"blobs": []})),
        "component.metadata" => {
            let entry = if args["component"] == "Bench" {
                "worktop"
            } else {
                "cabinet"
            };
            Ok(json!({"metadata": {edit::KEY: {"entry": entry, "params": {}}}}))
        }
        "component.metadata.set" | "_put_blob" => {
            written.push(args);
            Ok(json!({}))
        }
        _ => Ok(json!({})),
    };
    let bodies = whole("Bench box Side L", "MDF", &mut run).unwrap();
    assert_eq!(bodies, ["Bench box Side L", "Bench box Top"]);
    assert!(written.is_empty());
}

#[test]
fn a_long_message_is_cut_to_what_the_apps_log_takes() {
    // #441: the app stops a plugin whose log message passes 1024 bytes, as the cut list's did in
    // a design with about 100 bodies of the user's own.
    let names: Vec<String> = (0..150).map(|i| format!("Étagère réglée {i}")).collect();
    let message = format!("150 bodies left out of the cut list: {}", names.join(", "));
    let line = log_line(&message);
    assert!(line.len() <= 1024 && line.len() > 1000, "{}", line.len());
    assert!(
        message.starts_with(line.strip_suffix('…').unwrap()),
        "{line}"
    );
    // the limit falls inside a character: the cut goes before it
    for shift in ["", "a"] {
        assert!(log_line(&format!("{shift}{}", "é".repeat(600))).len() <= 1024);
    }
    // one that fits is whole
    assert_eq!(log_line(&"a".repeat(1024)), "a".repeat(1024));
}

#[test]
fn a_picked_sketch_is_found_by_its_id_or_its_name() {
    let design = json!({"sketches": [{"id": 1, "name": "Sink"}]});
    let bodies = Value::Null;
    // by its id, as the app's selection gives it
    assert!(super::there(&json!({"sketch": 1}), &design, &bodies));
    // by its name, as a script may give it
    assert!(super::there(&json!({"sketch": "Sink"}), &design, &bodies));
    // a sketch that is gone, either way
    assert!(!super::there(&json!({"sketch": 2}), &design, &bodies));
    assert!(!super::there(&json!({"sketch": "Gone"}), &design, &bodies));
    // a pick with neither a sketch nor a body: what it is, `along_line` says
    assert!(super::there(&json!({"type": "face"}), &design, &bodies));
}

#[test]
fn a_worktop_made_again_looks_only_at_the_sketches_that_can_be_on_it() {
    // #470: every timeline.inspect is a command of the run's 256, so only a user's sketch made
    // after the old top is looked at: not a label (of a body), the top's own outline, or
    // anything made before it
    let remembered = json!({"metadata": {edit::KEY: {"entry": "worktop",
        "params": {"name": "Worktop"}, "cabinets": ["A"]}}});
    let mut called = Vec::new();
    let mut inner = on_bench(false, &mut called);
    let mut run = |command: &str, args: Value| match command {
        "document.inspect" => Ok(json!({"selection": [], "params": [],
            "sketches": [{"id": 5, "name": "A Side L label"}, {"id": 12, "name": "Worktop outline"},
                {"id": 15, "name": "Sink outline"}, {"id": 16, "name": "A Side R label"}],
            "timeline": [{"id": 5, "name": "A Side L label"}, {"id": 10, "name": "Worktop"},
                {"id": 12, "name": "Worktop outline"}, {"id": 15, "name": "Sink outline"},
                {"id": 16, "name": "A Side R label"}],
            "bodies": [{"name": "A Side L"}, {"name": "A Side R"}]})),
        "inspect.measure" => Ok(json!({"bodies": [
            {"name": "A Side L", "bbox": {"min": [0, -280, 170], "max": [18, 280, 890]}},
            {"name": "A Side R", "bbox": {"min": [582, -280, 170], "max": [600, 280, 890]}},
            {"name": "Worktop", "bbox": {"min": [0, -300, 890], "max": [600, 300, 928]}}]})),
        "component.list" => Ok(json!({"components": [
            {"id": 1, "name": "A", "occurrences": []}, {"id": 4, "name": "Worktop", "occurrences": []}]})),
        "component.metadata" if args["component"] == "Worktop" => Ok(remembered.clone()),
        _ => inner(command, args),
    };
    let again = json!({"name": "Worktop", "selection": [], "_remake": true});
    let _ = execute("worktop", &again, &mut run);
    drop(run);
    drop(inner);
    let inspected: Vec<&Value> = (called.iter())
        .filter(|c| c.0 == "timeline.inspect")
        .map(|c| &c.1["feature"])
        .collect();
    assert_eq!(inspected, [&json!(15)], "{called:?}");
}

#[test]
fn a_first_worktop_inspects_no_sketch() {
    let mut called = Vec::new();
    let mut inner = on_bench(false, &mut called);
    let mut run = |command: &str, args: Value| match command {
        "document.inspect" => Ok(json!({"selection": [{"name": "A Side L"}], "params": [],
            "sketches": [{"id": 15, "name": "Sink"}],
            "bodies": [{"name": "A Side L"}, {"name": "A Side R"}]})),
        _ => inner(command, args),
    };
    let _ = execute("worktop", &json!({"selection": []}), &mut run);
    drop(run);
    drop(inner);
    assert!(called.iter().any(|c| c.0 == "solid.box"), "{called:?}");
    assert!(
        !called.iter().any(|c| c.0 == "timeline.inspect"),
        "{called:?}"
    );
}

#[test]
fn a_side_is_hidden_by_a_cabinet_against_it_an_end_panel_or_a_board_standing_against_it() {
    // A run of three: B is placed right of A, C right of B.
    let tree = json!({"components": [
        {"id": 0, "occurrences": []},
        {"id": 1, "name": "A", "occurrences": [{"id": 11, "parent": 0}]},
        {"id": 2, "name": "B", "occurrences": [{"id": 22, "parent": 0}]},
        {"id": 3, "name": "C", "occurrences": [{"id": 33, "parent": 0}]}]});
    let joints = json!({"joints": [
        {"name": "B link", "a": 11, "b": 22},
        {"name": "C link", "a": 22, "b": 33}]});
    let mut run = |command: &str, args: Value| {
        Ok::<Value, String>(match command {
            // each cabinet's own link note: the place it was placed at
            "component.metadata" => match args["component"].as_str().unwrap_or_default() {
                "B" => json!({"metadata": {edit::KEY: {"link": {"to": "A", "place": "right"}}}}),
                "C" => json!({"metadata": {edit::KEY: {"link": {"to": "B", "place": "right"}}}}),
                _ => json!({"metadata": {edit::KEY: {}}}),
            },
            _ => json!({}),
        })
    };
    // The box of a side: 18 mm thick, 560 deep, 720 high, its inner face at `x`.
    let side = |name: &str, x: f64| json!({"name": name, "bbox": {"min": [x, -280.0, 0.0], "max": [x + 18.0, 280.0, 720.0]}});
    // A cabinet's own metadata: B was placed right of A, C right of B.
    let alone = json!({"metadata": {edit::KEY: {}}});
    let linked = json!({"metadata": {edit::KEY: {"link": {"to": "A", "place": "right"}}}});
    // The run of three: each cabinet's own sides measured, so only the links can hide them.
    let own = |name: &str, x: f64| {
        json!({"bodies": [
            side(&format!("{name} Side L"), x),
            side(&format!("{name} Side R"), x + 582.0)]})
    };
    // the inner sides of the run are hidden, the outer ones show
    assert_eq!(
        hidden(
            "A",
            &alone,
            &tree,
            &joints,
            &own("A", -300.0),
            None,
            &mut run
        )
        .unwrap(),
        json!({"left": false, "right": true})
    );
    assert_eq!(
        hidden(
            "B",
            &linked,
            &tree,
            &joints,
            &own("B", 300.0),
            None,
            &mut run
        )
        .unwrap(),
        json!({"left": true, "right": true})
    );
    assert_eq!(
        hidden(
            "C",
            &linked,
            &tree,
            &joints,
            &own("C", 900.0),
            None,
            &mut run
        )
        .unwrap(),
        json!({"left": true, "right": false})
    );
    // an end panel over the left side hides it, while its board is there; a filler does not
    let panel = json!({"metadata": {edit::KEY: {"panels": [{"kind": "end", "side": "left"}]}}});
    let panelled = json!({"bodies": [
        side("A Side L", -300.0), side("A Side R", 282.0), side("A End panel L", -318.0)]});
    assert_eq!(
        hidden("A", &panel, &tree, &joints, &panelled, None, &mut run).unwrap()["left"],
        json!(true)
    );
    let filler = json!({"metadata": {edit::KEY: {"panels": [{"kind": "filler", "side": "left"}]}}});
    assert_eq!(
        hidden(
            "A",
            &filler,
            &tree,
            &joints,
            &own("A", -300.0),
            None,
            &mut run
        )
        .unwrap()["left"],
        json!(false)
    );
    // a board of another cabinet standing against the side: within 1 mm it hides it, 2 mm
    // away it does not
    let apart = json!({"bodies": [
        side("D Side L", -300.0), side("D Side R", 282.0),
        side("E Side L", 302.0), side("E Side R", 584.0)]});
    let no_joints = json!({"joints": []});
    assert_eq!(
        hidden("D", &alone, &tree, &no_joints, &apart, None, &mut run).unwrap(),
        json!({"left": false, "right": false})
    );
    let close = json!({"bodies": [
        side("D Side L", -300.0), side("D Side R", 282.0),
        side("E Side L", 300.5), side("E Side R", 582.5)]});
    assert_eq!(
        hidden("D", &alone, &tree, &no_joints, &close, None, &mut run).unwrap(),
        json!({"left": false, "right": true})
    );
    // Both cabinet and neighbour turned a quarter turn: a side's thickness is along Y now and
    // its depth along X, so its box is 560 wide across X (#361). The 0.5 mm board still hides
    // the right side.
    let turned = |name: &str, y: f64| json!({"name": name, "bbox": {"min": [-280.0, y, 0.0], "max": [280.0, y + 18.0, 720.0]}});
    let rotated = json!({"bodies": [
        turned("D Side L", -300.0), turned("D Side R", 282.0),
        turned("E Side L", 300.5), turned("E Side R", 882.5)]});
    assert_eq!(
        hidden("D", &alone, &tree, &no_joints, &rotated, None, &mut run).unwrap(),
        json!({"left": false, "right": true})
    );
    // A cabinet turned off the axes measures its side fat: no board is square to it, even one
    // 0.5 mm from the fat box (the limit, `docs/dev/known-limits.md`).
    let askew = |name: &str, x: f64| json!({"name": name, "bbox": {"min": [x, -200.0, 0.0], "max": [x + 400.0, 200.0, 720.0]}});
    let turned_off = json!({"bodies": [
        askew("D Side L", -400.0), askew("D Side R", 0.0),
        side("E Side L", 400.5), side("E Side R", 982.5)]});
    assert_eq!(
        hidden("D", &alone, &tree, &no_joints, &turned_off, None, &mut run).unwrap(),
        json!({"left": false, "right": false})
    );
    // a board of the user's own, no cabinet's, hides no side
    let mine = json!({"bodies": [
        side("D Side L", -300.0), side("D Side R", 282.0),
        side("Table top", 300.5)]});
    assert_eq!(
        hidden("D", &alone, &tree, &no_joints, &mine, None, &mut run).unwrap(),
        json!({"left": false, "right": false})
    );
    // The boxes are measured once for the whole run, so a cabinet rebuilt earlier in it is
    // measured as it was: they may be out of date. The links do not read the boxes, so the
    // sides of a run are still hidden.
    let stale = json!({"bodies": [
        side("B Side L", 300.0), side("B Side R", 582.0),
        side("A Side R", 280.0), side("C Side L", 602.0)]});
    assert_eq!(
        hidden("B", &linked, &tree, &joints, &stale, None, &mut run).unwrap(),
        json!({"left": true, "right": true})
    );
}

#[test]
fn an_end_panel_that_is_gone_hides_no_side() {
    // The end panel hides the side it is on while its board is there; when the board is gone
    // the side shows again (#305). A filler covers no side at all.
    let tree = json!({"components": []});
    let joints = json!({"joints": []});
    let mut run = |_: &str, _: Value| Ok::<Value, String>(json!({}));
    let end = json!({"metadata": {edit::KEY: {"panels": [{"kind": "end", "side": "left"}]}}});
    let filler = json!({"metadata": {edit::KEY: {"panels": [{"kind": "filler", "side": "left"}]}}});
    // The box of a side: 18 mm thick, 560 deep, 720 high, its inner face at `x`.
    let side = |name: &str, x: f64| json!({"name": name, "bbox": {"min": [x, -280.0, 0.0], "max": [x + 18.0, 280.0, 720.0]}});
    // The cabinet's own sides, and its end panel.
    let with = json!({"bodies": [
        side("A Side L", -300.0), side("A Side R", 282.0), side("A End panel L", -318.0)]});
    // The end panel is there: the left side is hidden.
    assert_eq!(
        hidden("A", &end, &tree, &joints, &with, None, &mut run).unwrap()["left"],
        json!(true)
    );
    // Its board is gone: the left side shows again.
    let without = json!({"bodies": [side("A Side L", -300.0), side("A Side R", 282.0)]});
    assert_eq!(
        hidden("A", &end, &tree, &joints, &without, None, &mut run).unwrap()["left"],
        json!(false)
    );
    // A filler covers no side, board or no board.
    assert_eq!(
        hidden("A", &filler, &tree, &joints, &with, None, &mut run).unwrap()["left"],
        json!(false)
    );
    // A cabinet made by this release remembers it in `extras`, not `panels`.
    let made = json!({"metadata": {edit::KEY: {"extras": [
        {"entry": "panel", "params": {"kind": "end", "side": "left"}}]}}});
    assert_eq!(
        hidden("A", &made, &tree, &joints, &with, None, &mut run).unwrap()["left"],
        json!(true)
    );
    assert_eq!(
        hidden("A", &made, &tree, &joints, &without, None, &mut run).unwrap()["left"],
        json!(false)
    );
}

#[test]
fn the_sides_are_read_at_the_size_the_cabinet_is_built_with() {
    // A 600 x 560 x 720 cabinet, its 18 mm sides at the outer faces. Built again 400 wide, 600
    // deep and 800 high (Edit), the sides move inward with the width and grow with the depth
    // and the height, so a board 0.5 mm beyond the old face no longer touches it (#361).
    let side = |name: &str, min: Value, max: Value| json!({"name": name, "bbox": {"min": min, "max": max}});
    let measure = json!({"bodies": [
        side("A Side L", json!([-300.0, -280.0, 0.0]), json!([-282.0, 280.0, 720.0])),
        side("A Side R", json!([282.0, -280.0, 0.0]), json!([300.0, 280.0, 720.0]))]});
    // the sizes it has now
    let was = json!({"width": 600, "depth": 560, "height": 720});
    let square = json!([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]);
    let (left, right) = sides_as_built(
        &measure,
        "A",
        &square,
        &json!({"width": 400, "depth": 600, "height": 800, "units": "mm"}),
        &was,
    )
    .unwrap();
    assert_eq!(
        left,
        [-200.0, -300.0, 0.0, -182.0, 300.0, 800.0],
        "{left:?}"
    );
    assert_eq!(
        right,
        [182.0, -300.0, 0.0, 200.0, 300.0, 800.0],
        "{right:?}"
    );
    // Wider, deeper, lower: the faces move out and down.
    let (left, right) = sides_as_built(
        &measure,
        "A",
        &square,
        &json!({"width": 700, "depth": 500, "height": 600, "units": "mm"}),
        &was,
    )
    .unwrap();
    assert_eq!(
        left,
        [-350.0, -250.0, 0.0, -332.0, 250.0, 600.0],
        "{left:?}"
    );
    assert_eq!(
        right,
        [332.0, -250.0, 0.0, 350.0, 250.0, 600.0],
        "{right:?}"
    );
    // The sizes it has: the boxes as measured, to the millimetre.
    let (left, right) = sides_as_built(
        &measure,
        "A",
        &square,
        &json!({"width": 600, "depth": 560, "height": 720, "units": "mm"}),
        &was,
    )
    .unwrap();
    assert_eq!(
        left,
        [-300.0, -280.0, 0.0, -282.0, 280.0, 720.0],
        "{left:?}"
    );
    assert_eq!(
        right,
        [282.0, -280.0, 0.0, 300.0, 280.0, 720.0],
        "{right:?}"
    );
    // Turned a quarter turn: the width moves along world Y, the depth along world X.
    let turned = json!({"bodies": [
        side("A Side L", json!([-280.0, -300.0, 0.0]), json!([280.0, -282.0, 720.0])),
        side("A Side R", json!([-280.0, 282.0, 0.0]), json!([280.0, 300.0, 720.0]))]});
    let turn = json!([[0, -1, 0, 0], [1, 0, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]);
    let (left, right) = sides_as_built(
        &turned,
        "A",
        &turn,
        &json!({"width": 400, "depth": 560, "height": 720, "units": "mm"}),
        &was,
    )
    .unwrap();
    assert_eq!(
        left,
        [-280.0, -200.0, 0.0, 280.0, -182.0, 720.0],
        "{left:?}"
    );
    assert_eq!(
        right,
        [-280.0, 182.0, 0.0, 280.0, 200.0, 720.0],
        "{right:?}"
    );
    // A size that is not a number (a line's) leaves the measured boxes: no correction.
    assert!(sides_as_built(
        &measure,
        "A",
        &square,
        &json!({"width": "A_width", "depth": 560, "height": 720, "units": "mm"}),
        &was,
    )
    .is_none());
}

#[test]
fn a_neighbours_filler_and_its_return_hide_no_side_but_its_end_panel_does() {
    // B's left side is 0.5 mm from A's right filler's return, a full-depth upright board of
    // another cabinet: #305 says a filler hides nothing. A's end panel there does.
    let board = |name: &str, x: f64| json!({"name": name, "bbox": {"min": [x, -280.0, 0.0], "max": [x + 18.0, 280.0, 720.0]}});
    let with = |name: &str| {
        json!({"bodies": [
        board("A Side L", -300.0), board("A Side R", 282.0),
        board("B Side L", 319.0), board("B Side R", 901.0), board(name, 300.5)]})
    };
    assert_eq!(
        touching(&with("A Filler R return"), "B", None),
        (false, false)
    );
    assert_eq!(touching(&with("A Filler R"), "B", None), (false, false));
    assert_eq!(touching(&with("A End panel R"), "B", None), (true, false));
    // any other board of that cabinet still hides it
    assert_eq!(touching(&with("A Top"), "B", None), (true, false));
}

#[test]
fn a_side_shorter_than_the_cabinet_keeps_its_box_when_the_sizes_did_not_change() {
    // On legs the side stands 100 mm up and an overlay back makes it 6 mm shallower than the
    // 600 x 560 x 720 cabinet: unchanged sizes leave the measured boxes as they are, and a
    // taller cabinet grows the side by the difference, not to the cabinet's outside (#361).
    let side = |name: &str, min: Value, max: Value| json!({"name": name, "bbox": {"min": min, "max": max}});
    let measure = json!({"bodies": [
        side("A Side L", json!([-300.0, -280.0, 100.0]), json!([-282.0, 274.0, 720.0])),
        side("A Side R", json!([282.0, -280.0, 100.0]), json!([300.0, 274.0, 720.0]))]});
    let square = json!([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]);
    let was = json!({"width": 600, "depth": 560, "height": 720});
    let (left, right) = sides_as_built(&measure, "A", &square, &was, &was).unwrap();
    assert_eq!(
        left,
        [-300.0, -280.0, 100.0, -282.0, 274.0, 720.0],
        "{left:?}"
    );
    assert_eq!(
        right,
        [282.0, -280.0, 100.0, 300.0, 274.0, 720.0],
        "{right:?}"
    );
    // 80 mm taller and 40 mm deeper: the top rises 80, the depth grows 20 each way
    let more = json!({"width": 600, "depth": 600, "height": 800});
    let (left, _) = sides_as_built(&measure, "A", &square, &more, &was).unwrap();
    assert_eq!(
        left,
        [-300.0, -300.0, 100.0, -282.0, 294.0, 800.0],
        "{left:?}"
    );
}

#[test]
fn a_cabinet_remembers_its_hidden_sides_only_when_the_method_needs_them() {
    // The hidden sides it was built with are in its metadata, so Apply settings knows what it
    // built (#305). A cabinet with another joinery remembers none.
    let remembered = |stored: Value| {
        let mut called: Vec<(String, Value)> = Vec::new();
        let mut run = |command: &str, args: Value| {
            called.push((command.to_string(), args));
            Ok(match command {
                "storage.get" => stored.clone(),
                _ => json!({}),
            })
        };
        execute("cabinet", &json!({"name": "A"}), &mut run).unwrap();
        let set = (called.iter())
            .find(|c| c.0 == "component.metadata.set")
            .unwrap();
        set.1["values"][edit::KEY]["params"].clone()
    };
    // the default joinery: no hidden sides
    let params = remembered(json!({}));
    assert!(params.get("_hidden").is_none(), "{params}");
    // Screws on hidden sides: the sides it was built with
    let params = remembered(json!({"document": {"settings": {"screw_hidden": true}}}));
    assert_eq!(params["_hidden"], json!({"left": false, "right": false}));
}

#[test]
fn apply_settings_as_made_does_not_work_the_hidden_sides_out_first() {
    // As they were made, every cabinet is built again anyway: the hidden sides are not worked
    // out to decide whether it is (#305), so the neighbour's metadata is not read before the
    // cabinet is built (it is read after, to make the link again).
    let mut called: Vec<(String, Value)> = Vec::new();
    let mut run = |command: &str, args: Value| {
        called.push((command.to_string(), args));
        Ok(match command {
            "document.inspect" => json!({"params": []}),
            "inspect.measure" => json!({"bodies": [{"name": "A Side L"}]}),
            "component.list" => json!({"components": [
                {"id": 0, "occurrences": []},
                {"id": 1, "name": "A", "occurrences": [{"id": 11, "parent": 0}]},
                {"id": 2, "name": "B", "occurrences": [{"id": 22, "parent": 0}]}]}),
            // B is held to A: it stands against A's right side
            "joint.list" => json!({"joints": [{"name": "B link", "a": 11, "b": 22}]}),
            "component.metadata" => json!({"metadata": {edit::KEY: {
                "entry": "cabinet",
                "params": {"name": "A", "joints": "pocket", "screw_hidden": true}}}}),
            _ => json!({}),
        })
    };
    let _ = execute(
        "rebuild",
        &json!({"with": "made", "selection": ["A Side L"]}),
        &mut run,
    );
    // the rebuild itself reads the neighbour's metadata, to make the link again: what must
    // not happen is a read before the run starts rebuilding
    let started = called
        .iter()
        .position(|(c, _)| c == "_progress")
        .expect("the run reported no progress: it failed before it started");
    let before = called[..started].iter();
    assert_eq!(
        before
            .filter(|(c, a)| c == "component.metadata" && a["component"] == "B")
            .count(),
        0,
        "{called:?}"
    );
}

#[test]
fn edit_works_the_hidden_sides_out_even_when_nothing_changed() {
    // The neighbour that hid A's right side has gone. An Edit with every field as it is shown
    // still builds A again: the sides changed, so its right side goes back to pocket screws
    // (#305, #361).
    let side = |name: &str, x: f64| json!({"name": name, "bbox": {"min": [x, -280, 0], "max": [x + 18.0, 280, 720]}});
    // A's own sides: no board of another cabinet anywhere now
    let measure = json!({"bodies": [side("A Side L", -300.0), side("A Side R", 282.0)]});
    let mut called: Vec<String> = Vec::new();
    let mut run = |command: &str, _: Value| {
        called.push(command.to_string());
        Ok(match command {
            "document.inspect" => json!({"selection": [{"name": "A Side L"}], "params": []}),
            "inspect.measure" => measure.clone(),
            "component.metadata" => json!({"metadata": {edit::KEY: {"entry": "cabinet",
                "params": {"name": "A", "doors": 0, "shelves": 0, "drawers": 0, "width": 600,
                    "height": 720, "depth": 560, "shelf_pins": false,
                    "fronts": "overlay", "handles": "none",
                    "joints": "pocket", "screw_hidden": true,
                    "_hidden": {"left": false, "right": true}}}}}),
            "component.list" => json!({"components": [
                {"id": 0, "occurrences": []},
                {"id": 1, "name": "A", "occurrences": [{"id": 2, "parent": 0,
                    "transform": [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]}]}]}),
            "joint.list" => json!({"joints": []}),
            _ => json!({}),
        })
    };
    // the dialog as its hook opens it: A's values, nothing changed
    let dialog = json!({"doors": 0, "shelves": 0, "drawers": 0, "width": 600, "height": 720,
        "depth": 560, "shelf_pins": false, "fronts": "overlay", "handles": "none"});
    let reply = execute("edit", &dialog, &mut run).unwrap();
    assert_eq!(reply["edited"], true, "{reply}");
    assert_eq!(reply["changed"], json!(["hidden"]), "{reply}");
}

#[test]
fn apply_settings_measures_every_cabinets_boards_when_screws_on_hidden_sides_is_in_use() {
    // The touching rule reads the world's boxes, so the measure covers every cabinet when a
    // cabinet is built with Screws on hidden sides: with the settings the stored one says (it is
    // design-wide), as they were made each cabinet's own does (#305).
    let measured_with = |stored: Value, with: &str| -> Vec<Value> {
        let mut asked: Vec<Value> = Vec::new();
        let mut run = |command: &str, args: Value| {
            Ok(match command {
                "storage.get" => stored.clone(),
                "document.inspect" => json!({"params": []}),
                "inspect.measure" => match args.get("names_only") {
                    Some(_) => json!({"bodies": [{"name": "A Side L"}, {"name": "B Side L"}]}),
                    None => {
                        // the first measure of the run: the later ones are the rebuild's own
                        if asked.is_empty() {
                            asked = args["bodies"].as_array().cloned().unwrap_or_default();
                        }
                        json!({"bodies": []})
                    }
                },
                "component.list" => json!({"components": [
                    {"id": 0, "occurrences": []},
                    {"id": 1, "name": "A", "occurrences": [{"id": 11, "parent": 0}]},
                    {"id": 2, "name": "B", "occurrences": [{"id": 22, "parent": 0}]}]}),
                "joint.list" => json!({"joints": []}),
                "component.metadata" => json!({"metadata": {edit::KEY: {
                    "entry": "cabinet",
                    "params": {"name": "A", "joints": "pocket", "screw_hidden": true}}}}),
                _ => json!({}),
            })
        };
        let _ = execute(
            "rebuild",
            &json!({"with": with, "selection": ["A Side L"]}),
            &mut run,
        );
        asked
    };
    // as they were made: A screws hidden sides, so every cabinet's boards are measured
    assert_eq!(
        measured_with(json!({}), "made"),
        vec![json!("A Side L"), json!("B Side L")]
    );
    // with the settings: the stored one is design-wide, and it is off, so only the cabinet
    // built again is measured
    let stored = json!({"document": {"settings": {"joints": "pocket"}}});
    assert_eq!(measured_with(stored, "settings"), vec![json!("A Side L")]);
    // ticked there: every cabinet is measured
    let stored = json!({"document": {"settings": {"screw_hidden": true}}});
    assert_eq!(
        measured_with(stored, "settings"),
        vec![json!("A Side L"), json!("B Side L")]
    );
}

/// A run over the user's saved lists (#416): `_user_get` from `saved`, `_user_set` into it,
/// `_form` kept in `forms`.
fn own_run<'a>(
    saved: &'a mut serde_json::Map<String, Value>,
    forms: &'a mut Vec<Value>,
) -> impl FnMut(&str, Value) -> Result<Value, String> + 'a {
    move |command: &str, args: Value| {
        let key = args["key"].as_str().unwrap_or("").to_string();
        Ok(match command {
            "_user_get" => saved.get(&key).cloned().unwrap_or(Value::Null),
            "_user_set" => {
                saved.insert(key, args["value"].clone());
                Value::Null
            }
            "_form" => {
                forms.push(args);
                Value::Null
            }
            _ => json!({}),
        })
    }
}

#[test]
fn own_materials_and_hardware_are_saved_edited_and_removed_for_the_user() {
    let (mut saved, mut forms) = (serde_json::Map::new(), Vec::new());
    let mut run = own_run(&mut saved, &mut forms);
    let walnut = json!({"name": "Walnut", "thickness": 19.0, "sheet_length": 2500.0,
        "sheet_width": 1250.0, "price": 180.0, "grain": true});
    let reply = execute("material-item", &walnut, &mut run).unwrap();
    assert_eq!(reply["saved"], "Walnut 19");
    let hinge = json!({"type": "Hinge", "maker": "Blum", "article": "71B3550", "price": 3.2});
    execute("hardware-item", &hinge, &mut run).unwrap();
    // Edit opens the item's own dialog filled in
    execute(
        "materials",
        &json!({"item": "Walnut 19", "action": "edit"}),
        &mut run,
    )
    .unwrap();
    // New: the dialog hides Action, so Run has none and opens the empty item dialog
    execute("hardware", &json!({"item": "new"}), &mut run).unwrap();
    // the hook lists New, Woodwork's boards (#496) and the saved items
    let listed = dialog("materials", &json!({}), &mut run).unwrap();
    assert_eq!(listed["item"]["choices"][1]["const"], "Birch plywood 18");
    assert_eq!(listed["item"]["choices"][4]["const"], "Walnut 19");
    // Copy: the same values, as a new item named `<name> copy`; Woodwork's own opens too
    execute(
        "hardware",
        &json!({"item": "Hinge", "action": "copy"}),
        &mut run,
    )
    .unwrap();
    execute(
        "hardware",
        &json!({"item": "Knob", "action": "edit"}),
        &mut run,
    )
    .unwrap();
    execute(
        "materials",
        &json!({"item": "MDF 18", "action": "copy"}),
        &mut run,
    )
    .unwrap();
    // Remove takes it away; an unknown one is refused
    execute(
        "materials",
        &json!({"item": "Walnut 19", "action": "remove"}),
        &mut run,
    )
    .unwrap();
    let no = execute(
        "materials",
        &json!({"item": "Oak 19", "action": "remove"}),
        &mut run,
    );
    assert!(no.unwrap_err().starts_with("nothing saved as `Oak 19`"));
    drop(run);
    assert_eq!(
        forms[0],
        json!({"entry": "material-item", "params": {"name": "Walnut", "thickness": 19.0,
            "sheet_length": 2500.0, "sheet_width": 1250.0, "price": 180.0, "grain": true,
            "color": "#c9b08a", "store": "", "link": ""}})
    );
    assert_eq!(forms[1], json!({"entry": "hardware-item", "params": {}}));
    assert_eq!(forms[2]["params"]["name"], "Hinge copy");
    assert_eq!(forms[2]["params"]["article"], "71B3550");
    assert_eq!(forms[3]["params"]["name"], "Knob");
    assert_eq!(forms[3]["params"]["screw_d"], 5.0);
    assert_eq!(forms[4]["params"]["name"], "MDF copy");
    assert_eq!(saved["materials"], json!([]));
    assert_eq!(saved["hardware"][0]["article"], "71B3550");
}

#[test]
fn the_material_lists_name_the_users_own_boards() {
    let mut saved = serde_json::Map::new();
    saved.insert(
        "materials".into(),
        json!([{"name": "Walnut", "thickness": 19.0}]),
    );
    let mut forms = Vec::new();
    let mut run = own_run(&mut saved, &mut forms);
    let reply = dialog("material", &json!({"material": "Cherry"}), &mut run).unwrap();
    let consts: Vec<Value> = (reply["material"]["choices"].as_array().unwrap().iter())
        .map(|c| c["const"].clone())
        .collect();
    // no None in Material; the value it has kept though no longer saved
    assert_eq!(
        consts,
        [
            json!("Birch plywood"),
            json!("MDF"),
            json!("White melamine"),
            json!("Oak"),
            json!("Walnut"),
            json!("Cherry")
        ]
    );
}

/// A rebuild of A beside B, bolted by the entry `extras`, with an 8 mm Connector bolt saved
/// since: the reply and every command.
fn rebuilt_with_a_new_bolt_item(extras: Value) -> (Value, Vec<(String, Value)>) {
    let had = "B Side L connector hole 1 to A Side R".to_string();
    let mut called = Vec::new();
    let reply;
    {
        let mut app = beside_another(
            &mut called,
            extras.clone(),
            vec![had],
            true,
            false,
            bolted_boards(),
            bolted_boards(),
            [0.0; 3],
            false,
            None,
        );
        let mut run = |command: &str, args: Value| match command {
            "_user_get" if args["key"] == "hardware" => Ok(json!([
                {"type": "Connector bolt", "name": "M5", "bolt_hole": 8.0}])),
            _ => app(command, args),
        };
        let about = json!({"metadata": {edit::KEY: {"entry": "cabinet",
            "params": {"name": "A", "shelves": 0, "doors": 0}, "extras": extras}}});
        let design = json!({"params": [{"name": "A_thickness", "value": 18.0}], "sketches": []});
        let measure = json!({"bodies": bolted_boards()});
        let params = json!({"name": "A", "shelves": 0, "doors": 0});
        reply = rebuild(
            "A", &about, "cabinet", &params, None, &design, &measure, false, &mut run,
        )
        .unwrap();
    }
    (reply, called)
}

/// The bolt holes' diameters a rebuild cut.
fn bolt_diameters(called: &[(String, Value)]) -> Vec<Value> {
    (called.iter())
        .filter(|(c, a)| {
            c == "solid.cylinder"
                && a["name"]
                    .as_str()
                    .unwrap_or("")
                    .contains(" connector bolt ")
        })
        .map(|(_, a)| a["diameter"].clone())
        .collect()
}

/// The Connector bolt the last `_put_blob` noted in the Edit file's items.
fn noted_bolt(called: &[(String, Value)]) -> Value {
    (called.iter().rfind(|(c, _)| c == "_put_blob"))
        .map(|(_, a)| a["data"]["items"]["bolt"].clone())
        .unwrap_or_default()
}

#[test]
fn rebuild_keeps_bolts_drilled_before_the_connector_bolt_item_changed() {
    // #502 R1-F1: bolted with Woodwork's 9 mm bolt (an entry of before, with no `bolt`), then
    // an 8 mm one saved: the rebuild finds B's 9 mm holes, keeps the entry and cuts 9 mm; the
    // Edit file notes no bolt, so the cut list keeps Woodwork's words
    let extras = json!([{"entry": "bolts", "params": {"cabinets": ["A", "B"]}}]);
    let (reply, called) = rebuilt_with_a_new_bolt_item(extras);
    assert!(reply["extras_dropped"].is_null(), "{reply}");
    let d = bolt_diameters(&called);
    assert!(!d.is_empty() && d.iter().all(|d| d == "9 mm"), "{d:?}");
    assert!(noted_bolt(&called).is_null());
    // bolted with a 9 mm bolt of yours: its sizes and name, not the 8 mm saved since
    let mine = json!({"type": "Connector bolt", "name": "My M6", "bolt_hole": 9.0});
    let extras = json!([{"entry": "bolts", "params": {"cabinets": ["A", "B"], "bolt": mine}}]);
    let (reply, called) = rebuilt_with_a_new_bolt_item(extras);
    assert!(reply["extras_dropped"].is_null(), "{reply}");
    assert!(bolt_diameters(&called).iter().all(|d| d == "9 mm"));
    assert_eq!(
        noted_bolt(&called),
        json!({"type": "Connector bolt", "name": "My M6"})
    );
}

/// Base `Bench` under A and B side by side (`on_bench`'s, B 600 mm right of A), run again by
/// name with an 8 mm Connector bolt saved and `bolt` remembered in Bench's metadata: every
/// command and the run's result.
fn bench_bolted(bolt: Value) -> (Vec<(String, Value)>, Result<Value, String>) {
    let side = |name: &str, x: f64| json!({"name": name, "bbox": {"min": [x, -280, 170], "max": [x + 18.0, 280, 890]}});
    let square = json!([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 170, 1]]);
    let occurrence = |id: i64, name: &str, oid: i64, grounded: bool| {
        json!({"id": id, "name": name,
            "occurrences": [{"id": oid, "parent": 0, "transform": square, "grounded": grounded}]})
    };
    let components = json!([
        occurrence(1, "A", 7, false),
        occurrence(4, "B", 8, false),
        occurrence(2, "Bench", 3, true)
    ]);
    let mut called = Vec::new();
    let result;
    {
        let mut inner = on_bench(true, &mut called);
        let mut run = |command: &str, args: Value| match command {
            "_user_get" if args["key"] == "hardware" => Ok(json!([
                {"type": "Connector bolt", "name": "M5", "bolt_hole": 8.0, "counterbore": 16.0}])),
            "document.inspect" => Ok(json!({"selection": [], "params": [], "sketches": [],
                "bodies": [{"name": "A Side L"}, {"name": "A Side R"}, {"name": "B Side L"},
                    {"name": "B Side R"}]})),
            "inspect.measure" => Ok(json!({"bodies": [side("A Side L", 0.0),
                side("A Side R", 582.0), side("B Side L", 600.0), side("B Side R", 1182.0)]})),
            "component.metadata" if args["component"] == "Bench" => Ok(
                json!({"metadata": {edit::KEY: {"entry": "base", "params": {"name": "Bench"},
                    "cabinets": ["A", "B"], "bolt": bolt}}}),
            ),
            "component.metadata" => {
                let name = args["component"].clone();
                Ok(json!({"metadata": {edit::KEY: {"entry": "cabinet",
                    "params": {"name": name, "doors": 1},
                    "link": {"to": "Bench", "place": "base"}}}}))
            }
            "component.list" => Ok(json!({"components": components})),
            "joint.list" => Ok(json!({"joints": []})),
            _ => inner(command, args),
        };
        result = execute("base", &json!({"name": "Bench"}), &mut run);
    }
    (called, result)
}

#[test]
fn a_base_run_again_drills_the_bolt_it_remembers() {
    // #502 R2-F1: Bench bolted with Woodwork's 9 mm bolt, an 8 mm one saved since: run again by
    // name it drills 9 mm holes and 20 mm counterbores, and remembers Woodwork's bolt again
    let woodworks = json!({"type": "Connector bolt", "name": "Connector bolt, M6",
        "bolt_hole": 9.0, "counterbore": 20.0, "counterbore_depth": 6.0});
    let (called, result) = bench_bolted(woodworks.clone());
    let cut = |what: &str| -> Vec<Value> {
        (called.iter())
            .filter(|(c, a)| {
                c == "solid.cylinder" && a["name"].as_str().unwrap_or("").contains(what)
            })
            .map(|(_, a)| a["diameter"].clone())
            .collect()
    };
    let (bolts, bores) = (cut(" connector bolt "), cut(" connector counterbore "));
    assert!(!bolts.is_empty(), "{result:?} {called:?}");
    assert!(bolts.iter().all(|d| d == "9 mm"), "{bolts:?}");
    assert!(bores.iter().all(|d| d == "20 mm"), "{bores:?}");
    let remembered = called
        .iter()
        .rfind(|(c, a)| c == "component.metadata.set" && a["values"][edit::KEY]["entry"] == "base");
    let remembered = remembered.map(|(_, a)| a["values"][edit::KEY]["bolt"].clone());
    assert_eq!(remembered, Some(woodworks));
    // a base of before #502 remembers none: it was drilled with Woodwork's, as it is again
    let (called, _) = bench_bolted(Value::Null);
    let bolts: Vec<&Value> = (called.iter())
        .filter(|(c, a)| {
            c == "solid.cylinder"
                && a["name"]
                    .as_str()
                    .unwrap_or("")
                    .contains(" connector bolt ")
        })
        .map(|(_, a)| &a["diameter"])
        .collect();
    assert!(
        !bolts.is_empty() && bolts.iter().all(|d| *d == "9 mm"),
        "{bolts:?}"
    );
}

#[test]
fn a_joint_names_its_sides_by_the_copies_made_for_them() {
    // #504: a copy's `_as` keeps the occurrence it was given; a joint's `_a` and `_b` take it
    let run_with = |commands: Commands| {
        let mut called: Vec<(String, Value)> = Vec::new();
        let mut next = 40;
        let mut run = |command: &str, args: Value| {
            called.push((command.to_string(), args.clone()));
            Ok(match command {
                "component.list" => json!({"active": 0, "components": [{"name": "Untitled"},
                    {"name": hardware::HOME, "occurrences": [{"id": 4}]},
                    {"name": "HW hinge link 19.03 h16"}]}),
                "occurrence.copy" => {
                    next += 1;
                    json!({"occurrence": next})
                }
                _ => json!({}),
            })
        };
        let made = component(
            (commands, json!({"name": "A"})),
            &json!({"material": "none"}),
            "",
            &mut run,
        );
        (made.map(|_| ()), called)
    };
    let copy = |name: &str| {
        let args = json!({"component": "HW hinge link 19.03 h16", "parent": "A",
            "_matrix": [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0]], "_as": name});
        ("occurrence.copy", args)
    };
    let joint = (
        "joint.as_built",
        json!({"type": "pin_slot", "_a": "L1", "_b": "L2"}),
    );
    let (made, called) = run_with(vec![copy("L1"), copy("L2"), joint.clone()]);
    made.unwrap();
    let sent = called.iter().find(|c| c.0 == "joint.as_built").unwrap();
    assert_eq!(sent.1, json!({"type": "pin_slot", "a": 41, "b": 42}));
    let copied = called.iter().find(|c| c.0 == "occurrence.copy").unwrap();
    assert!(copied.1.get("_as").is_none() && copied.1.get("_matrix").is_none());
    // a name no copy was made for is refused, and the joint is not sent
    let (made, called) = run_with(vec![copy("L1"), joint]);
    assert_eq!(made.unwrap_err(), "L2: its model copy was not made");
    assert!(!called.iter().any(|c| c.0 == "joint.as_built"));
}
