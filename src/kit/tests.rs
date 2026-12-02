use super::*;

#[test]
fn a_matched_cabinet_points_at_the_runs_shared_parameters() {
    let design = json!({"params": [
        {"name": "Base_1_height", "value": 900.0, "expression": "Tall - 100 mm"},
        {"name": "Base_1_depth", "value": 400.0, "expression": "400 mm"},
        {"name": "Base_1_thickness", "value": 19.0, "expression": "19 mm"},
        {"name": "Base_1_width", "value": 800.0, "expression": "800 mm"},
    ]});
    let link = matched("Base 1", &design).unwrap();
    // the first match makes the run's parameter, with Base 1's expression, and points Base 1 at it
    assert_eq!(
        link["setup"][0],
        json!(["parameters.add", {"name": "Run_Base_1_height",
        "expression": "Tall - 100 mm", "comment": "shared by the cabinets matched to Base 1"}])
    );
    assert_eq!(
        link["setup"][1],
        json!(["parameters.change",
        {"name": "Base_1_height", "expression": "Run_Base_1_height"}])
    );
    assert_eq!(link["setup"].as_array().unwrap().len(), 6); // height, depth, thickness
                                                            // the dialog's own height and plinth are ignored: Base 1 has no plinth
    let p = json!({"name": "B", "height": 720, "plinth": 100, "_match": link});
    let (commands, summary) = crate::cabinet::build(&p).unwrap();
    let expression = |name: &str| {
        let found = commands.iter().find(|c| c.1["name"] == name);
        found.map(|c| c.1["expression"].clone())
    };
    assert_eq!(expression("B_height"), Some(json!("Run_Base_1_height")));
    assert_eq!(
        expression("B_thickness"),
        Some(json!("Run_Base_1_thickness"))
    );
    assert_eq!(expression("B_width"), Some(json!("600 mm")));
    assert_eq!(expression("B_plinth"), None);
    assert_eq!(summary["size"]["height"], 900.0);
    assert!(matched("Base 2", &design).is_err());
    // a cabinet already in a run shares it: nothing made, the same parameters
    let design = json!({"params": [
        {"name": "Run_Base_1_height", "value": 900.0, "expression": "900 mm"},
        {"name": "B_height", "value": 900.0, "expression": "Run_Base_1_height"},
        // a size of its own (Edit gave it a number): a run of its own for that size
        {"name": "B_depth", "value": 300.0, "expression": "300 mm"},
    ]});
    let link = matched("B", &design).unwrap();
    assert_eq!(
        link["names"],
        json!({"height": "Run_Base_1_height", "depth": "Run_B_depth"})
    );
    assert_eq!(link["setup"].as_array().unwrap().len(), 2);
}

#[test]
fn a_run_does_not_hang_on_the_first_cabinets_own_parameters() {
    // A_depth over A's own height: the run takes the value, so A's height changed alone, or
    // A deleted, leaves the run's depth as it was; a design-wide name (Tall) is kept.
    let design = json!({"params": [
        {"name": "A_height", "value": 900.0, "expression": "Tall"},
        {"name": "A_depth", "value": 600.0, "expression": "A_height - 300 mm"},
        {"name": "A_thickness", "value": 18.0, "expression": "18 mm"},
        {"name": "BA_thick", "value": 1.0, "expression": "1 mm"},
    ]});
    let link = matched("A", &design).unwrap();
    let added = |name: &str| {
        let all = link["setup"].as_array().unwrap();
        let found = all
            .iter()
            .find(|s| s[0] == "parameters.add" && s[1]["name"] == name);
        found.map(|s| s[1]["expression"].clone())
    };
    assert_eq!(added("Run_A_height"), Some(json!("Tall")));
    assert_eq!(added("Run_A_depth"), Some(json!("600 mm")));
    assert!(
        names_own("2 * A_height", "A", &design) && !names_own("BA_height + Tall", "A", &design)
    );
}

#[test]
fn a_run_over_a_sketchs_dimension_keeps_the_expression() {
    // #345: a sketch named "Cabinet plan" and a cabinet named "Cabinet": the line's dimension
    // is `Cabinet_plan_l1`, which starts with the cabinet's prefix. It is the sketch's, not the
    // cabinet's: the run takes the expression, so the run follows the line.
    let added = |design: &Value, name: &str| {
        let link = matched("Cabinet", design).unwrap();
        link["setup"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s[0] == "parameters.add" && s[1]["name"] == name)
            .map(|s| s[1]["expression"].clone())
    };
    let design = json!({"params": [
        {"name": "Cabinet_plan_l1", "value": 910.0, "expression": "910 mm", "model": true},
        {"name": "Cabinet_height", "value": 910.0, "expression": "Cabinet_plan_l1", "model": false},
        {"name": "Cabinet_depth", "value": 560.0, "expression": "560 mm", "model": false},
        {"name": "Cabinet_thickness", "value": 18.0, "expression": "18 mm", "model": false},
    ]});
    assert_eq!(
        added(&design, "Run_Cabinet_height"),
        Some(json!("Cabinet_plan_l1"))
    );
    // the app's `model` flag dropped (a future app that renames it): the name is the cabinet's
    // own and the run takes the value — today's behaviour, and nothing says so (`names_own`'s
    // `ponytail:`)
    let design = json!({"params": [
        {"name": "Cabinet_plan_l1", "value": 910.0, "expression": "910 mm"},
        {"name": "Cabinet_height", "value": 910.0, "expression": "Cabinet_plan_l1"},
        {"name": "Cabinet_depth", "value": 560.0, "expression": "560 mm"},
        {"name": "Cabinet_thickness", "value": 18.0, "expression": "18 mm"},
    ]});
    assert_eq!(added(&design, "Run_Cabinet_height"), Some(json!("910 mm")));
}

#[test]
fn width_from_a_line_is_an_expression_over_its_dimension() {
    let p = json!({"name": "B", "width": 1150, "_line": {"width": "Wall_l1 - 50 mm"}});
    let (commands, summary) = crate::cabinet::build(&p).unwrap();
    let found = commands.iter().find(|c| c.1["name"] == "B_width");
    assert_eq!(
        found.map(|c| c.1["expression"].clone()),
        Some(json!("Wall_l1 - 50 mm"))
    );
    assert_eq!(summary["size"]["width"], 1150.0);
}

#[test]
fn a_rebuilt_size_from_a_line_keeps_its_expression() {
    // Apply settings in an inch design: the line's width read again, rounded to 1e-6 in, is
    // 1e-5 mm off the parameter already over the line's dimension: left as it is
    let line = json!({"width": "Wall_l1 - 2 in"});
    let p = json!({"name": "B", "units": "in", "width": 45.244094, "_line": line,
        "_existing": {"width": 1149.2}});
    let commands = crate::cabinet::build(&p).unwrap().0;
    assert!(
        !commands.iter().any(|c| c.1["name"] == "B_width"),
        "{commands:?}"
    );
    // a line read longer (an undimensioned one): the line's expression, not a number
    let p = json!({"name": "B", "units": "in", "width": 50, "_line": line,
        "_existing": {"width": 1149.2}});
    let commands = crate::cabinet::build(&p).unwrap().0;
    let change = commands.iter().find(|c| c.1["name"] == "B_width").unwrap();
    assert_eq!(change.1["expression"], "Wall_l1 - 2 in");
}

#[test]
fn a_rebuilt_height_of_a_run_keeps_its_expression() {
    // A base with Keep overall height lowers the height (#303): a cabinet of a run keeps
    // following its run (#332), so its height stays an expression over the run's shared
    // parameter, less what the base took off, and not a plain number.
    let design = json!({"params": [
        {"name": "Run_A_height", "value": 910.0, "expression": "Top_l1"},
        {"name": "B_height", "value": 910.0, "expression": "Run_A_height"},
    ]});
    let remembered = json!({"entry": "cabinet", "params": {"name": "B", "base_lift": 208}});
    let (_, mut params) = crate::edit::merge(&remembered, &json!({}), &design).unwrap();
    // the base lowered the height by the lift (208 mm)
    params["height"] = json!(702);
    let commands = crate::cabinet::build(&params).unwrap().0;
    let change = commands.iter().find(|c| c.1["name"] == "B_height").unwrap();
    assert_eq!(change.1["expression"], "Run_A_height - 208 mm");
    // the base is gone: the cabinet gets its height back, and rejoins the run
    let design = json!({"params": [
        {"name": "Run_A_height", "value": 910.0, "expression": "Top_l1"},
        {"name": "B_height", "value": 702.0, "expression": "Run_A_height - 208 mm"},
    ]});
    let remembered = json!({"entry": "cabinet", "params": {"name": "B", "base_lift": 208}});
    let (_, mut params) = crate::edit::merge(&remembered, &json!({}), &design).unwrap();
    params["base_lift"] = json!(0);
    params["height"] = json!(910);
    let commands = crate::cabinet::build(&params).unwrap().0;
    let change = commands.iter().find(|c| c.1["name"] == "B_height").unwrap();
    assert_eq!(change.1["expression"], "Run_A_height");
    // a size of its own (the user gave it a value): out of the run, a plain number as before
    let design = json!({"params": [
        {"name": "B_height", "value": 700.0, "expression": "700 mm"},
    ]});
    let remembered = json!({"entry": "cabinet", "params": {"name": "B"}});
    let (_, mut params) = crate::edit::merge(&remembered, &json!({}), &design).unwrap();
    params["height"] = json!(492);
    let commands = crate::cabinet::build(&params).unwrap().0;
    let change = commands.iter().find(|c| c.1["name"] == "B_height").unwrap();
    assert_eq!(change.1["expression"], "492 mm");
}

#[test]
fn the_group_a_height_follows_is_recognised() {
    // `edit::merge` restores the run's shared parameter the height follows (#332): the
    // parameter itself, or the parameter less what a base took off.
    let run = |expression: &str, lift: f64| {
        let design = json!({"params": [
            {"name": "Run_A_height", "value": 910.0, "expression": "Top_l1"},
            {"name": "B_height", "value": 702.0, "expression": expression},
        ]});
        let remembered = json!({"entry": "cabinet", "params": {"name": "B", "base_lift": lift}});
        let (_, params) = crate::edit::merge(&remembered, &json!({}), &design).unwrap();
        params["_run"].clone()
    };
    assert_eq!(run("Run_A_height", 0.0), json!({"height": "Run_A_height"}));
    assert_eq!(
        run("Run_A_height - 208 mm", 208.0),
        json!({"height": "Run_A_height"})
    );
    // another lift (the base's is another), another expression: not the run's
    assert_eq!(run("Run_A_height - 208 mm", 170.0), json!(null));
    assert_eq!(run("Run_A_height - 208 in", 208.0), json!(null));
    assert_eq!(run("Top_l1 - 208 mm", 208.0), json!(null));
    assert_eq!(run("700 mm", 0.0), json!(null));
    // the height given another value (Edit): the cabinet leaves the run, as it does today
    let design = json!({"params": [
        {"name": "Run_A_height", "value": 910.0, "expression": "Top_l1"},
        {"name": "B_height", "value": 910.0, "expression": "Run_A_height"},
    ]});
    let remembered = json!({"entry": "cabinet", "params": {"name": "B"}});
    let (_, params) = crate::edit::merge(&remembered, &json!({"height": 800}), &design).unwrap();
    assert_eq!(params["_run"], json!(null));
    let (_, params) = crate::edit::merge(&remembered, &json!({"height": 910}), &design).unwrap();
    assert_eq!(params["_run"], json!({"height": "Run_A_height"}));
}

#[test]
fn a_match_after_a_base_joins_the_run_lowered_by_its_lift() {
    // #347: a base with Keep overall height took 170 mm off A and B (both `Run_A_height -
    // 170 mm`). C matched to either joins the run, lowered by the same lift (C stands beside
    // them at the base's level): no second group, nothing repointed.
    let design = json!({"params": [
        {"name": "Run_A_height", "value": 900.0, "expression": "900 mm"},
        {"name": "A_height", "value": 730.0, "expression": "Run_A_height - 170 mm"},
        {"name": "B_height", "value": 730.0, "expression": "Run_A_height - 170 mm"},
    ]});
    for cabinet in ["A", "B"] {
        let link = matched(cabinet, &design).unwrap();
        assert_eq!(
            link["names"],
            json!({"height": "Run_A_height"}),
            "{cabinet}"
        );
        assert_eq!(link["values"], json!({"height": 730.0}), "{cabinet}");
        assert_eq!(link["lift"], json!(170.0), "{cabinet}");
        assert_eq!(link["setup"], json!([]), "{cabinet}");
    }
    // the run's owner, whose height a line gives and a base took out of the run: C joins the
    // run named after it, not a run of its own
    let design = json!({"params": [
        {"name": "Run_A_height", "value": 910.0, "expression": "Top_l1"},
        {"name": "A_height", "value": 702.0, "expression": "Top_l1 - 208 mm"},
    ]});
    let link = matched("A", &design).unwrap();
    assert_eq!(link["names"], json!({"height": "Run_A_height"}));
    assert_eq!(link["setup"], json!([]));
    assert_eq!(link["lift"], json!(208.0));
}

#[test]
fn a_size_other_than_the_height_keeps_an_offset_over_the_run() {
    // Only the height joins its run less a lift (#347): a depth the user wrote as an offset
    // over the run (`Run_A_depth - 50 mm`) gets a run of its own with that expression, not
    // `Run_A_depth` (600 where the cabinet is 550).
    let design = json!({"params": [
        {"name": "Run_A_height", "value": 900.0, "expression": "900 mm"},
        {"name": "Run_A_depth", "value": 600.0, "expression": "600 mm"},
        {"name": "B_height", "value": 900.0, "expression": "Run_A_height"},
        {"name": "B_depth", "value": 550.0, "expression": "Run_A_depth - 50 mm"},
    ]});
    let link = matched("B", &design).unwrap();
    assert_eq!(
        link["names"],
        json!({"height": "Run_A_height", "depth": "Run_B_depth"})
    );
    assert_eq!(link["setup"][0][1]["expression"], "Run_A_depth - 50 mm");
    assert_eq!(link["lift"], json!(0.0));
}

#[test]
fn a_run_with_a_subtraction_of_the_users_own_keeps_its_members() {
    // The user wrote the run's parameter themselves (`Top_l1 - 50 mm`): the base's lift is not
    // in it, so the member stays in the run, and the base lowers it as it lowers any other
    // (#354).
    let design = json!({"params": [
        {"name": "Run_A_height", "value": 850.0, "expression": "Top_l1 - 50 mm"},
    ]});
    // the group's parameter on its own, and the base took 170 mm off: in the run
    assert_eq!(
        group("Run_A_height", &design, 170.0),
        Some("Run_A_height".to_string())
    );
    // the user's subtraction as big as the base's lift: the member stays in the run
    let design = json!({"params": [
        {"name": "Run_A_height", "value": 1030.0, "expression": "Top_l1 - 170 mm"},
    ]});
    assert_eq!(
        group("Run_A_height", &design, 170.0),
        Some("Run_A_height".to_string())
    );
    // no base under it: the member is in the run whatever the group's parameter says
    assert_eq!(
        group("Run_A_height", &design, 0.0),
        Some("Run_A_height".to_string())
    );
}

#[test]
fn a_size_from_a_line_without_a_dimension_keeps_the_numbers_value() {
    // A line with no driving dimension (an edge, or a sketch line nobody dimensioned) gives no
    // expression to follow: the size is the number the line is read at (#332). The run's
    // expression must not take its place: the size would stop following the line.
    // The line is read by `along_line`, as the flow reads it (merge, then the line, then the
    // build): a `_line` written by hand would make this test pass with or without the fix.
    let sketch = json!({
        "name": "Wall line",
        "curves": [{"id": "l1", "type": "line", "start": "l1.start", "end": "l1.end"}],
        "points": [{"id": "l1.start", "world": [0.0, 0.0, 0.0]},
                   {"id": "l1.end", "world": [950.0, 0.0, 0.0]}],
    });
    let mut read = |_: &str, _: Value| Ok(sketch.clone());
    // the run the cabinet is in, and the height the design has now
    let design = json!({
        "params": [
            {"name": "Run_A_height", "value": 900.0, "expression": "900 mm"},
            {"name": "A_height", "value": 730.0, "expression": "Run_A_height"},
        ],
        "sketches": [{"id": 1}, {"id": 2}],
    });
    let line = json!([{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}]);
    let tall = json!([{"type": "external_sketch_curve", "sketch": 2, "id": "l1"}]);
    let remembered = json!({"entry": "cabinet", "params": {"name": "A", "base_lift": 170,
                                                          "line": line, "height_line": tall}});
    let (_, mut params) = crate::edit::merge(&remembered, &json!({}), &design).unwrap();
    // the run it is in: its height follows the run's shared parameter
    assert_eq!(params["_run"], json!({"height": "Run_A_height"}));
    // the line read again: 950 mm, the base's 170 mm off it
    crate::along_line(&mut params, &design, &mut read).unwrap();
    assert_eq!(params["height"], json!(780.0));
    // the number the line is read at is the size's expression: the run's must not take its place
    let commands = crate::cabinet::build(&params).unwrap().0;
    let change = commands.iter().find(|c| c.1["name"] == "A_height").unwrap();
    assert_eq!(change.1["expression"], "780 mm");
}

#[test]
fn an_inch_design_keeps_its_run_after_an_edit() {
    // The Edit dialog shows the height rounded to 1e-4 of the cabinet's unit, so the run's
    // parameter is compared with that rounding: the design's height and the dialog's are the
    // same size (#332).
    let design = json!({"params": [
        {"name": "Run_A_height", "value": 900.00074, "expression": "900.0007 in"},
        {"name": "B_height", "value": 730.00074, "expression": "Run_A_height - 170 mm"},
    ]});
    let remembered =
        json!({"entry": "cabinet", "params": {"name": "B", "units": "in", "base_lift": 170}});
    // the height as the dialog shows it: 28.7402 in
    let (_, params) =
        crate::edit::merge(&remembered, &json!({"height": 28.7402}), &design).unwrap();
    assert_eq!(params["_run"], json!({"height": "Run_A_height"}));
    // a height of its own: the cabinet leaves the run
    let (_, params) = crate::edit::merge(&remembered, &json!({"height": 30.0}), &design).unwrap();
    assert_eq!(params["_run"], json!(null));
}

#[test]
fn a_matched_plinth_takes_the_set_back_when_there_is_one() {
    let design = json!({"params": [
        {"name": "A_height", "value": 900.0}, {"name": "A_plinth", "value": 100.0},
        {"name": "A_depth", "value": 560.0}, {"name": "A_thickness", "value": 18.0},
        {"name": "A_plinth_setback", "value": 80.0},
    ]});
    let p = json!({"name": "B", "plinth_setback": 30, "_match": matched("A", &design).unwrap()});
    let expression = |commands: &crate::Commands, name: &str| {
        let found = commands.iter().find(|c| c.1["name"] == name);
        found.map(|c| c.1["expression"].clone())
    };
    let commands = crate::cabinet::build(&p).unwrap().0;
    assert_eq!(
        expression(&commands, "B_plinth_setback"),
        Some(json!("Run_A_plinth_setback"))
    );
    // without one (on legs, or older) the dialog's
    let design = json!({"params": [
        {"name": "A_height", "value": 900.0}, {"name": "A_plinth", "value": 100.0},
        {"name": "A_depth", "value": 560.0}, {"name": "A_thickness", "value": 18.0},
    ]});
    let p = json!({"name": "B", "plinth_setback": 30, "_match": matched("A", &design).unwrap()});
    let commands = crate::cabinet::build(&p).unwrap().0;
    assert_eq!(
        expression(&commands, "B_plinth_setback"),
        Some(json!("30 mm"))
    );
}

#[test]
fn a_taken_name_gets_the_next_free_number() {
    let design = json!({"params": [
        {"name": "Cabinet_width"}, {"name": "Cabinet_2_width"}, {"name": "Base_1_width"},
    ]});
    assert_eq!(free_name("Cabinet", &design), "Cabinet 3");
    assert_eq!(free_name("Base 1", &design), "Base 2");
    assert_eq!(free_name("Base_1", &design), "Base_1 2"); // same parameters as Base 1
    assert_eq!(free_name(" Tall ", &design), "Tall");
}

#[test]
fn a_cabinet_built_again_keeps_its_parameters() {
    // `_existing` has the parameters the design already holds, in mm.
    let p = json!({"name": "A", "units": "in", "_existing": {"width": 609.6, "plinth": 100.0}});
    let kit = Kit::new(&p).unwrap();
    assert_eq!(kit.parameter("width", 609.6, "w"), "A_width"); // as it is: left alone
    kit.parameter("plinth", 127.0, "p"); // another value: changed, not added again
    kit.parameter("depth", 508.0, "d"); // new: added
    let (commands, _) = kit.finish(vec![], [0.0; 3]);
    let made: Vec<_> = commands
        .iter()
        .filter(|c| c.0.starts_with("parameters."))
        .collect();
    assert_eq!(made.len(), 2);
    assert_eq!(made[0].0, "parameters.change");
    assert_eq!(made[0].1, json!({"name": "A_plinth", "expression": "5 in"}));
    assert_eq!(made[1].0, "parameters.add");
    assert_eq!(made[1].1["name"], "A_depth");
}

#[test]
fn a_board_gets_its_name_written_on_it() {
    let kit = Kit::new(&json!({"name": "A", "labels": true})).unwrap();
    kit.centre("A_width", "A_depth");
    // a side stands in YZ, a top lies in XY, a door stands in XZ; a cut and a board that is
    // not flat along the axes get nothing
    kit.panel(
        "Side L",
        ["0 mm", "0 mm", "0 mm"],
        ["A_thickness", "A_depth", "A_height"],
        None,
    );
    kit.panel(
        "Top",
        ["0 mm", "0 mm", "A_height - A_thickness"],
        ["A_width", "A_depth", "A_thickness"],
        None,
    );
    kit.panel(
        "Door",
        ["2 mm", "-20 mm", "2 mm"],
        ["A_width - 4 mm", "A_thickness", "A_height - 4 mm"],
        None,
    );
    kit.panel(
        "Groove",
        ["0 mm", "0 mm", "0 mm"],
        ["A_width", "A_back_thickness", "A_height"],
        Some(&[]),
    );
    kit.panel(
        "Box",
        ["0 mm", "0 mm", "0 mm"],
        ["A_width", "12 mm", "100 mm"],
        None,
    );
    let (commands, _) = kit.finish(vec![], [0.0; 3]);
    let sketch = |name: &str| &commands.iter().find(|c| c.1["name"] == name).unwrap().1["plane"];
    let labels: Vec<_> = commands.iter().filter(|c| c.0 == "sketch.text").collect();
    assert_eq!(labels.len(), 3);
    assert_eq!(labels[0].1["text"], "A Side L");
    // in the middle of the face, by the board's own expressions, so it stays there
    let side = sketch("A Side L label");
    assert_eq!(
        side["origin"],
        json!([
            "0 mm - A_width/2",
            "0 mm - A_depth/2 + (A_depth) / 2",
            "0 mm + (A_height) / 2"
        ])
    );
    assert_eq!(side["x_dir"], json!([0, -1, 0])); // read from the left
    let top = sketch("A Top label");
    assert_eq!(top["origin"][2], "A_height - A_thickness + A_thickness"); // on its upper face
    assert_eq!(top["y_dir"], json!([0, 1, 0])); // read from above
    let door = sketch("A Door label");
    assert_eq!(door["origin"][1], "-20 mm - A_depth/2"); // on its front face
    assert_eq!(door["y_dir"], json!([0, 0, 1])); // read from the front
                                                 // the sketches sit in the cabinet's history folder, between its boards
    let group = &commands.last().unwrap().1["features"];
    assert!(group.as_array().unwrap().contains(&json!("A Top label")));
    // and without the field there are none
    let plain = Kit::new(&json!({"name": "A"})).unwrap();
    plain.panel(
        "Top",
        ["0 mm"; 3],
        ["A_width", "A_depth", "A_thickness"],
        None,
    );
    assert!(plain
        .finish(vec![], [0.0; 3])
        .0
        .iter()
        .all(|c| c.0 != "sketch.text"));
}

#[test]
fn a_cabinet_prefix_is_never_the_hardwares() {
    assert_eq!(prefix("HW cup"), "c_HW_cup");
    assert_eq!(prefix("HWB"), "HWB");
    assert_eq!(prefix("1 Base"), "c_1_Base");
}

#[test]
fn a_parameter_value_is_found_in_the_reply_text() {
    let reply = r#"{"params": [{"expression": "C_width", "name": "D_width", "unit": "mm", "value": 600.0},
        {"comment": "", "name": "C_width", "unit": "mm", "value": 450.5}, {"name": "C_height", "value": 7.2e2}]}"#;
    assert_eq!(param_value(reply, "C_width"), Some(450.5));
    assert_eq!(param_value(reply, "D_width"), Some(600.0));
    assert_eq!(param_value(reply, "C_height"), Some(720.0));
    assert_eq!(param_value(reply, "C_depth"), None);
}

#[test]
fn holes_drilled_into_a_board_are_cut_by_one_combine_at_the_end() {
    let kit = Kit::new(&json!({"name": "A"})).unwrap();
    let cylinder = |name: &str| ("solid.cylinder", json!({"name": name, "body_name": name}));
    for (board, tool) in [("A Side L", "h1"), ("A Door", "c1"), ("A Side L", "h2")] {
        kit.push(cylinder(tool));
        kit.drill(board.into(), tool.into());
    }
    let last = vec![("solid.pattern.rectangular", json!({"name": "pins"}))];
    let (commands, _) = kit.finish(last, [0.0; 3]);
    // two holes: one combine, after everything else but the history folder
    let combines: Vec<&Value> = (commands.iter())
        .filter(|c| c.0 == "solid.combine")
        .map(|c| &c.1)
        .collect();
    assert_eq!(combines.len(), 1);
    assert_eq!(combines[0]["target"], "A Side L");
    assert_eq!(combines[0]["tools"], json!(["h1", "h2"]));
    assert_eq!(combines[0]["name"], "A Side L holes");
    assert_eq!(commands[commands.len() - 2].0, "solid.combine");
    // one hole: cut where it is made, into its own board only
    let c1 = &commands.iter().find(|c| c.1["name"] == "c1").unwrap().1;
    assert_eq!(
        (&c1["operation"], &c1["targets"]),
        (&json!("cut"), &json!(["A Door"]))
    );
    assert!(c1.get("body_name").is_none());
    assert!(commands
        .iter()
        .find(|c| c.1["name"] == "h1")
        .unwrap()
        .1
        .get("operation")
        .is_none());
}

#[test]
fn a_rebuilt_height_keeps_the_users_own_expression() {
    // #346: a base with Keep overall height lowers the height (#303): the cabinet keeps the
    // expression the user wrote, less what the base took off, and not a plain number.
    let design = json!({"params": [
        {"name": "Tall", "value": 1000.0, "expression": "1000 mm"},
        {"name": "A_height", "value": 900.0, "expression": "Tall - 100 mm"},
    ]});
    let remembered = json!({"entry": "cabinet", "params": {"name": "A"}});
    let (_, mut params) = crate::edit::merge(&remembered, &json!({}), &design).unwrap();
    // the base with Keep overall height took 170 mm off the height (`base::fitted`)
    assert!(crate::base::fitted(&mut params, 170.0, true));
    let commands = crate::cabinet::build(&params).unwrap().0;
    let change = commands.iter().find(|c| c.1["name"] == "A_height").unwrap();
    assert_eq!(change.1["expression"], "Tall - 100 mm - 170 mm");
}

#[test]
fn a_height_keeps_the_users_own_expression_when_the_base_goes() {
    // #346: the base is gone: the height gets its lift back, and the expression the user
    // wrote, with the term the plugin wrote taken off again.
    let design = json!({"params": [
        {"name": "Tall", "value": 1000.0, "expression": "1000 mm"},
        {"name": "A_height", "value": 730.0, "expression": "Tall - 100 mm - 170 mm"},
    ]});
    let remembered = json!({"entry": "cabinet", "params": {"name": "A", "base_lift": 170}});
    let (_, mut params) = crate::edit::merge(&remembered, &json!({}), &design).unwrap();
    // the base is gone (`fitted` with lift 0, as `lib.rs` does)
    assert!(crate::base::fitted(&mut params, 0.0, false));
    let commands = crate::cabinet::build(&params).unwrap().0;
    let change = commands.iter().find(|c| c.1["name"] == "A_height").unwrap();
    assert_eq!(change.1["expression"], "Tall - 100 mm");
}

#[test]
fn a_height_whose_expression_the_app_rewrote_keeps_the_height_the_base_asks_for() {
    // #346: the expression the design has was rewritten — the terms folded into one (`Tall
    // - 100 mm - 170 mm` as `Tall - 270 mm`) — so the plugin's own term cannot be told from
    // the user's own: the expression is derived from the height the cabinet was made with, so
    // the height the base asks for is 720 and not 550.
    let design = json!({"params": [
        {"name": "Tall", "value": 1000.0, "expression": "1000 mm"},
        {"name": "A_height", "value": 730.0, "expression": "Tall - 270 mm"},
    ]});
    let remembered = json!({"entry": "cabinet", "params": {"name": "A", "base_lift": 170}});
    let (_, mut params) = crate::edit::merge(&remembered, &json!({}), &design).unwrap();
    // the base lifts by 180 now (`base::fitted`)
    assert!(crate::base::fitted(&mut params, 180.0, true));
    assert_eq!(params["height"], json!(720.0));
    let commands = crate::cabinet::build(&params).unwrap().0;
    let change = commands.iter().find(|c| c.1["name"] == "A_height").unwrap();
    assert_eq!(change.1["expression"], "Tall - 100 mm - 180 mm");
}

#[test]
fn the_expression_a_height_follows_is_derived_when_the_plugin_term_is_not_in_it() {
    // #346: the plugin's own term is not in the expression the design has: the expression was
    // rewritten, so the term the plugin wrote is in the user's own. The expression is derived
    // from the height the cabinet was made with: the height the design has, plus the lift the
    // base took off.
    // the terms folded into one: `Tall - 100 mm - 170 mm` came back as `Tall - 270 mm`
    assert_eq!(derived("Tall - 270 mm", 170.0), "Tall - 100 mm");
    // the user's own term is in the middle: the last term is the folded one
    assert_eq!(
        derived("Tall - 100 mm - 270 mm", 170.0),
        "Tall - 100 mm - 100 mm"
    );
    // the user's own term is added: the folded term is one too (`Tall + 300 mm - 170 mm`)
    assert_eq!(derived("Tall + 130 mm", 170.0), "Tall + 300 mm");
    // no term at all: the lift is one of its own
    assert_eq!(derived("Tall", 170.0), "Tall + 170 mm");
    // no lift: the expression is the user's own, as it is
    assert_eq!(derived("Tall - 270 mm", 0.0), "Tall - 270 mm");
    // a term in inches: the lift is in mm
    assert_eq!(derived("Tall - 3 in", 170.0), "Tall + 3.692913 in");
    // the last term is not a length the plugin can read (`Tall + Offset`): the lift is a term
    // of its own, so the expression is still worth the height without the base
    assert_eq!(derived("Tall + Offset", 170.0), "Tall + Offset + 170 mm");
    // a number without a unit: the app reads it in the design's unit, and the lift is in mm
    assert_eq!(derived("Tall + 10", 170.0), "Tall + 10 + 170 mm");
}

#[test]
fn a_height_whose_last_term_the_plugin_cannot_read_keeps_the_height_the_base_asks_for() {
    // #346, CodeRabbit: the cabinet is on a base already (the remembered lift is 170) and its
    // expression is live, with no term the plugin can read (`Tall + Offset`). When the lift
    // changes the expression must be worth the height the base asks for, not one old lift
    // short: 730 + 170 - 180 = 720.
    let design = json!({"params": [
        {"name": "Tall", "value": 1000.0, "expression": "1000 mm"},
        {"name": "Offset", "value": -270.0, "expression": "-270 mm"},
        {"name": "A_height", "value": 730.0, "expression": "Tall + Offset"},
    ]});
    let remembered = json!({"entry": "cabinet", "params": {"name": "A", "base_lift": 170}});
    let (_, mut params) = crate::edit::merge(&remembered, &json!({}), &design).unwrap();
    // the base lifts by 180 now (`base::fitted`)
    assert!(crate::base::fitted(&mut params, 180.0, true));
    assert_eq!(params["height"], json!(720.0));
    let commands = crate::cabinet::build(&params).unwrap().0;
    let change = commands.iter().find(|c| c.1["name"] == "A_height").unwrap();
    assert_eq!(change.1["expression"], "Tall + Offset + 170 mm - 180 mm");
}

#[test]
fn a_height_whose_last_term_the_plugin_cannot_read_gets_its_lift_back() {
    // #346, CodeRabbit: the same expression with the base gone: the plugin's term is taken off
    // again, so the height is the one the design has plus the lift, 730 + 170 = 900.
    let design = json!({"params": [
        {"name": "Tall", "value": 1000.0, "expression": "1000 mm"},
        {"name": "Offset", "value": -270.0, "expression": "-270 mm"},
        {"name": "A_height", "value": 730.0, "expression": "Tall + Offset"},
    ]});
    let remembered = json!({"entry": "cabinet", "params": {"name": "A", "base_lift": 170}});
    let (_, mut params) = crate::edit::merge(&remembered, &json!({}), &design).unwrap();
    // the base is gone (`fitted` with lift 0, as `lib.rs` does)
    assert!(crate::base::fitted(&mut params, 0.0, false));
    assert_eq!(params["height"], json!(900.0));
    let commands = crate::cabinet::build(&params).unwrap().0;
    let change = commands.iter().find(|c| c.1["name"] == "A_height").unwrap();
    assert_eq!(change.1["expression"], "Tall + Offset + 170 mm");
}

#[test]
fn a_height_with_no_expression_of_its_own_keeps_its_number() {
    // #346: the plugin does not invent an expression where the user wrote none: a plain
    // height stays a plain number, as it did before.
    let design = json!({"params": [
        {"name": "A_height", "value": 900.0, "expression": "900 mm"},
    ]});
    let remembered = json!({"entry": "cabinet", "params": {"name": "A"}});
    let (_, mut params) = crate::edit::merge(&remembered, &json!({}), &design).unwrap();
    assert!(crate::base::fitted(&mut params, 170.0, true));
    let commands = crate::cabinet::build(&params).unwrap().0;
    let change = commands.iter().find(|c| c.1["name"] == "A_height").unwrap();
    assert_eq!(change.1["expression"], "730 mm");
}

#[test]
fn the_expression_a_height_follows_of_its_own_is_recognised() {
    // #346: `kit::own` reads the expression the user wrote: the plugin's own term (the number
    // the base took off) is taken off again, and a plain length and the run's vocabulary are
    // refused (the run's case is `group`'s).
    assert_eq!(own("Tall - 100 mm", 170.0), Some("Tall - 100 mm".into()));
    assert_eq!(
        own("Tall - 100 mm - 170 mm", 170.0),
        Some("Tall - 100 mm".into())
    );
    // another lift: the term is not the plugin's, so the expression is kept whole
    assert_eq!(
        own("Tall - 100 mm - 208 mm", 170.0),
        Some("Tall - 100 mm - 208 mm".into())
    );
    // a plain length: nothing to keep
    assert_eq!(own("900 mm", 170.0), None);
    assert_eq!(own("900", 170.0), None);
    // the run's shared parameter: `group`'s case, not the user's
    assert_eq!(own("Run_A_height", 170.0), None);
}

#[test]
fn an_expression_over_the_runs_parameter_is_the_users_own() {
    // #346: the run's vocabulary is the shared parameter's name (`Run_A_height`): that is the
    // run's, not the user's. An expression over it is the user's own, like any other
    // expression over a parameter of the design.
    assert_eq!(own("Run_A_height", 170.0), None);
    assert_eq!(
        own("Run_A_height + 100 mm", 170.0),
        Some("Run_A_height + 100 mm".into())
    );
    // the run's own form, less the lift a base took off: `group`'s case
    assert_eq!(own("Run_A_height - 170 mm", 170.0), None);
}

#[test]
fn a_rebuilt_height_keeps_an_expression_over_the_runs_parameter() {
    // #346: the height follows the run's shared parameter plus what the user wrote over it:
    // the base takes the lift off the expression, and the cabinet keeps following the run.
    let design = json!({"params": [
        {"name": "Run_A_height", "value": 900.0, "expression": "900 mm"},
        {"name": "B_height", "value": 1000.0, "expression": "Run_A_height + 100 mm"},
    ]});
    let remembered = json!({"entry": "cabinet", "params": {"name": "B"}});
    let (_, mut params) = crate::edit::merge(&remembered, &json!({}), &design).unwrap();
    // the base with Keep overall height took 170 mm off the height (`base::fitted`)
    assert!(crate::base::fitted(&mut params, 170.0, true));
    let commands = crate::cabinet::build(&params).unwrap().0;
    let change = commands.iter().find(|c| c.1["name"] == "B_height").unwrap();
    assert_eq!(change.1["expression"], "Run_A_height + 100 mm - 170 mm");
}

#[test]
fn a_height_given_another_value_is_not_the_users_own_expression() {
    // #346: the user's new value wins: a height the Edit gave another value is a plain number,
    // as it was before, and the expression the user wrote is not kept.
    let design = json!({"params": [
        {"name": "Tall", "value": 1000.0, "expression": "1000 mm"},
        {"name": "A_height", "value": 900.0, "expression": "Tall - 100 mm"},
    ]});
    let remembered = json!({"entry": "cabinet", "params": {"name": "A"}});
    let (_, mut params) =
        crate::edit::merge(&remembered, &json!({"height": 800}), &design).unwrap();
    assert!(crate::base::fitted(&mut params, 170.0, true));
    let commands = crate::cabinet::build(&params).unwrap().0;
    let change = commands.iter().find(|c| c.1["name"] == "A_height").unwrap();
    assert_eq!(change.1["expression"], "630 mm");
}
