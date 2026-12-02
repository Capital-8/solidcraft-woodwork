use super::*;

fn body(name: &str, min: [f64; 3], max: [f64; 3]) -> Value {
    json!({"name": name, "bbox": {"min": min, "max": max}})
}

/// A box cabinet against the back wall at y = 0, facing -Y, 560 deep, from x to x + width.
fn base(name: &str, x: f64, width: f64, height: f64) -> Vec<Value> {
    let side = |s: &str, x0: f64| {
        body(
            &format!("{name} {s}"),
            [x0, -560.0, 0.0],
            [x0 + 18.0, 0.0, height],
        )
    };
    vec![
        side("Side L", x),
        side("Side R", x + width - 18.0),
        body(
            &format!("{name} Back"),
            [x, -6.0, 0.0],
            [x + width, 0.0, height],
        ),
        body(
            &format!("{name} Door"),
            [x, -580.0, 0.0],
            [x + width, -560.0, height],
        ),
    ]
}

/// A box cabinet against the left wall at x = 0, facing +X, from y - width to y.
fn left_wall(name: &str, y: f64, width: f64) -> Vec<Value> {
    let side = |s: &str, y0: f64| {
        body(
            &format!("{name} {s}"),
            [0.0, y0, 0.0],
            [560.0, y0 + 18.0, 720.0],
        )
    };
    vec![
        side("Side L", y - width),
        side("Side R", y - 18.0),
        body(
            &format!("{name} Back"),
            [0.0, y - width, 0.0],
            [6.0, y, 720.0],
        ),
    ]
}

/// A corner cabinet for a left corner (the walls at x = 0 and y = 0), 1000 along the back wall
/// and `ret` along the left one; its return's end panel `end` long (a diagonal one's differs).
fn corner(name: &str, ret: f64, end: f64) -> Vec<Value> {
    vec![
        body(
            &format!("{name} Side L"),
            [0.0, -ret, 0.0],
            [end, -ret + 18.0, 720.0],
        ),
        body(
            &format!("{name} Side R"),
            [982.0, -560.0, 0.0],
            [1000.0, 0.0, 720.0],
        ),
        body(
            &format!("{name} Back"),
            [0.0, -6.0, 0.0],
            [1000.0, 0.0, 720.0],
        ),
        body(
            &format!("{name} Back return"),
            [0.0, -ret, 0.0],
            [6.0, 0.0, 720.0],
        ),
    ]
}

fn measure(cabinets: Vec<Vec<Value>>) -> Value {
    json!({"bodies": cabinets.concat()})
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

fn named<'a>(commands: &'a Commands, name: &str) -> &'a Value {
    &commands.iter().find(|c| c.1["name"] == name).unwrap().1
}

fn refused(p: Value, cabinets: &[&str], m: &Value) -> String {
    build(&p, &names(cabinets), m).err().unwrap()
}

/// The kitchen corner: K in the left corner, A and (after a 600 gap) B along the back wall,
/// C along the left wall.
fn kitchen() -> Value {
    measure(vec![
        corner("K", 1000.0, 560.0),
        base("A", 1000.0, 600.0, 720.0),
        base("B", 2200.0, 600.0, 720.0),
        left_wall("C", -1000.0, 600.0),
    ])
}

#[test]
fn a_straight_run_with_a_gap_is_one_piece() {
    let m = measure(vec![
        base("A", 0.0, 600.0, 720.0),
        base("B", 1200.0, 600.0, 720.0),
    ]);
    let p = json!({"left_overhang": 10, "right_overhang": 20});
    let (commands, summary) = build(&p, &names(&["B", "A"]), &m).unwrap();
    // spanning the gap, the back on the wall, 40 past the carcass front, on top
    let top = named(&commands, "Worktop");
    assert_eq!(top["corner"], json!(["-10 mm", "-600 mm", "720 mm"]));
    assert_eq!(
        [&top["length"], &top["width"], &top["height"]],
        [&json!("1830 mm"), &json!("600 mm"), &json!("38 mm")]
    );
    assert_eq!(top["operation"], "new");
    assert_eq!(summary["bodies"], json!(["Worktop"]));
    assert_eq!(summary["pieces"][0]["length"], 1830.0);
    // one history folder
    let group = &commands.last().unwrap().1;
    assert_eq!(group["features"], json!(["Worktop"]));
}

#[test]
fn inches() {
    let m = measure(vec![base("A", 0.0, 600.0, 720.0)]);
    let p = json!({"units": "in", "thickness": 1.5, "front_overhang": 1, "name": "Top"});
    let (commands, _) = build(&p, &names(&["A"]), &m).unwrap();
    let top = named(&commands, "Top");
    assert_eq!(top["height"], "38.1 mm");
    assert_eq!(top["width"], "585.4 mm");
}

#[test]
fn every_size_and_position_carries_its_unit() {
    // Every length sent to the app carries its unit: a bare number is read in the design's unit,
    // so an inch design would read it as inches (#323).
    let m = measure(vec![base("A", 0.0, 600.0, 720.0)]);
    let (commands, _) = build(&json!({}), &names(&["A"]), &m).unwrap();
    let top = named(&commands, "Worktop");
    assert_eq!(top["corner"], json!(["0 mm", "-600 mm", "720 mm"]));
    // the cut-out's box too
    let p = json!({"cutout": "plain", "cutout_length": 300, "cutout_x": 300});
    let (commands, _) = build(&p, &names(&["A"]), &m).unwrap();
    let cut = named(&commands, "Worktop cut-out");
    assert_eq!(cut["corner"], json!(["150 mm", "-500 mm", "720 mm"]));
    // a mitred piece's outline
    let (commands, _) = build(
        &json!({"joint": "mitre"}),
        &names(&["K", "A", "B", "C"]),
        &kitchen(),
    )
    .unwrap();
    let sketch =
        commands.iter().find(|c| c.0 == "sketch.create").unwrap().1["plane"]["origin"].clone();
    assert_eq!(sketch, json!(["0 mm", "0 mm", "720 mm"]));
    let points = commands.iter().find(|c| c.0 == "sketch.line").unwrap().1["points"].clone();
    assert_eq!(
        points,
        json!([
            ["0 mm", "0 mm"],
            ["2800 mm", "0 mm"],
            ["2800 mm", "-600 mm"],
            ["600 mm", "-600 mm"]
        ])
    );
}

#[test]
fn an_l_with_a_butt_joint() {
    let p = json!({"left_overhang": 10, "right_overhang": 20});
    let (commands, summary) = build(&p, &names(&["A", "B", "C", "K"]), &kitchen()).unwrap();
    // the back run is longer: it passes through to the left wall, and is piece 1
    let one = named(&commands, "Worktop 1");
    assert_eq!(one["corner"], json!(["0 mm", "-600 mm", "720 mm"]));
    assert_eq!(one["length"], "2820 mm");
    // the left run stops at its front edge, and overhangs at its free end, its left
    let two = named(&commands, "Worktop 2");
    assert_eq!(two["corner"], json!(["0 mm", "-1610 mm", "720 mm"]));
    assert_eq!(
        [&two["length"], &two["width"]],
        [&json!("600 mm"), &json!("1010 mm")]
    );
    assert_eq!(summary["bodies"], json!(["Worktop 1", "Worktop 2"]));
    assert_eq!(summary["joint"], "butt");
}

#[test]
fn a_back_overhang_moves_the_back_edge_past_the_wall() {
    let m = measure(vec![base("A", 0.0, 600.0, 720.0)]);
    let p = json!({"back_overhang": 50});
    let (commands, summary) = build(&p, &names(&["A"]), &m).unwrap();
    let top = named(&commands, "Worktop");
    assert_eq!(top["corner"], json!(["0 mm", "-600 mm", "720 mm"]));
    assert_eq!(top["width"], "650 mm");
    assert_eq!(summary["pieces"][0]["depth"], 650.0);
    // an L: both runs past their walls, the corner still closed
    let (pieces, _) = plan(
        &kitchen(),
        &names(&["A", "C", "K"]),
        "butt",
        [40.0, 0.0, 0.0, 50.0],
    )
    .unwrap();
    assert_eq!(
        pieces[0].outline(),
        [
            [-50.0, 50.0],
            [1600.0, 50.0],
            [1600.0, -600.0],
            [-50.0, -600.0]
        ]
    );
    assert_eq!(
        pieces[1].outline(),
        [
            [-50.0, -1600.0],
            [-50.0, -600.0],
            [600.0, -600.0],
            [600.0, -1600.0]
        ]
    );
    let (pieces, _) = plan(
        &kitchen(),
        &names(&["A", "C", "K"]),
        "mitre",
        [40.0, 0.0, 0.0, 50.0],
    )
    .unwrap();
    assert_eq!(pieces[0].outline()[0], [-50.0, 50.0]);
    assert_eq!(pieces[1].outline()[1], [-50.0, 50.0]);
}

#[test]
fn an_l_with_a_mitre() {
    let p = json!({"joint": "mitre"});
    let (commands, summary) = build(&p, &names(&["K", "A", "B", "C"]), &kitchen()).unwrap();
    // both to the walls, cut from the inner corner (600, -600) to the outer one (0, 0)
    let lines: Vec<&Value> = (commands.iter())
        .filter(|c| c.0 == "sketch.line")
        .map(|c| &c.1["points"])
        .collect();
    assert_eq!(
        lines,
        [
            &json!([
                ["0 mm", "0 mm"],
                ["2800 mm", "0 mm"],
                ["2800 mm", "-600 mm"],
                ["600 mm", "-600 mm"]
            ]),
            &json!([
                ["0 mm", "-1600 mm"],
                ["0 mm", "0 mm"],
                ["600 mm", "-600 mm"],
                ["600 mm", "-1600 mm"]
            ])
        ]
    );
    let one = named(&commands, "Worktop 1");
    assert_eq!(one["sketch"], "Worktop 1 outline");
    assert_eq!(one["distance"], "38 mm");
    assert_eq!(one["operation"], "new");
    // bought at its whole length
    assert_eq!(summary["pieces"][0]["length"], 2800.0);
    assert_eq!(summary["pieces"][1]["length"], 1600.0);
    let group = &commands.last().unwrap().1;
    assert_eq!(
        group["features"],
        json!([
            "Worktop 1 outline",
            "Worktop 1",
            "Worktop 2 outline",
            "Worktop 2"
        ])
    );
}

#[test]
fn a_mitre_between_unequal_depths() {
    // C 400 deep: the cut goes from (0, 0) to where the two front edges meet, (440, -600)
    let mut c = left_wall("C", -1000.0, 600.0);
    for b in &mut c {
        b["bbox"]["max"][0] = json!(b["bbox"]["max"][0].as_f64().unwrap().min(400.0));
    }
    let m = measure(vec![base("A", 0.0, 1000.0, 720.0), c]);
    let p = json!({"joint": "mitre"});
    let (pieces, _) = plan(&m, &names(&["A", "C"]), "mitre", [40.0, 0.0, 0.0, 0.0]).unwrap();
    assert_eq!(pieces[0].outline()[3], [440.0, -600.0]);
    assert_eq!(pieces[1].outline()[2], [440.0, -600.0]);
    assert!(build(&p, &names(&["A", "C"]), &m).is_ok());
}

#[test]
fn a_diagonal_corner_cabinet_gets_the_same_square_l() {
    // its return's end is 460 deep: that leg is as deep as its end panel
    let m = measure(vec![corner("K", 900.0, 460.0)]);
    let (pieces, top) = plan(&m, &names(&["K"]), "butt", [40.0, 0.0, 0.0, 0.0]).unwrap();
    assert_eq!(top, 720.0);
    assert_eq!(
        pieces[0].outline(),
        [[0.0, 0.0], [1000.0, 0.0], [1000.0, -600.0], [0.0, -600.0]]
    );
    assert_eq!(
        pieces[1].outline(),
        [
            [0.0, -900.0],
            [0.0, -600.0],
            [500.0, -600.0],
            [500.0, -900.0]
        ]
    );
}

#[test]
fn a_u() {
    // a right corner cabinet mirrored at x = 3000
    let mut right = corner("R", 1000.0, 560.0);
    for b in &mut right {
        let (lo, hi) = (
            b["bbox"]["min"][0].as_f64().unwrap(),
            b["bbox"]["max"][0].as_f64().unwrap(),
        );
        b["bbox"]["min"][0] = json!(3000.0 - hi);
        b["bbox"]["max"][0] = json!(3000.0 - lo);
    }
    let m = measure(vec![
        corner("K", 1000.0, 560.0),
        base("A", 1000.0, 1000.0, 720.0),
        right,
    ]);
    let (pieces, _) = plan(&m, &names(&["K", "A", "R"]), "butt", [40.0, 0.0, 0.0, 0.0]).unwrap();
    assert_eq!(pieces.len(), 3);
    assert_eq!(pieces[0].outline()[0], [0.0, 0.0]);
    assert_eq!(pieces[0].outline()[1], [3000.0, 0.0]);
    // both returns stop at the back piece's front edge
    assert_eq!(pieces[1].outline()[1][1], -600.0);
    assert_eq!(pieces[2].outline()[0][1], -600.0);
}

#[test]
fn refusals() {
    let m = kitchen();
    let high = measure(vec![
        base("A", 0.0, 600.0, 720.0),
        base("H", 600.0, 600.0, 900.0),
    ]);
    assert!(refused(json!({}), &["A", "H"], &high).contains("`H` is not as high as `A`"));
    // facing each other across the room
    // turned half round: x and y mirrored
    let mut facing = base("F", 0.0, 600.0, 720.0);
    for b in &mut facing {
        for (i, about) in [(0, 600.0), (1, -3000.0)] {
            let (lo, hi) = (
                b["bbox"]["min"][i].as_f64().unwrap(),
                b["bbox"]["max"][i].as_f64().unwrap(),
            );
            b["bbox"]["min"][i] = json!(about - hi);
            b["bbox"]["max"][i] = json!(about - lo);
        }
    }
    let galley = measure(vec![base("A", 0.0, 600.0, 720.0), facing.clone()]);
    let why = refused(json!({}), &["A", "F"], &galley);
    assert!(
        why.contains("face opposite ways: make one worktop per run"),
        "{why}"
    );
    // the same way, against another wall
    let mut ahead = base("G", 1000.0, 600.0, 720.0);
    for b in &mut ahead {
        b["bbox"]["min"][1] = json!(b["bbox"]["min"][1].as_f64().unwrap() - 1000.0);
        b["bbox"]["max"][1] = json!(b["bbox"]["max"][1].as_f64().unwrap() - 1000.0);
    }
    let two = measure(vec![base("A", 0.0, 600.0, 720.0), ahead]);
    let why = refused(json!({}), &["A", "G"], &two);
    assert!(why.contains("do not stand against the same wall"), "{why}");
    // a run whose wall is in the middle of the back run, not at its end
    let mut middle = left_wall("C", -1000.0, 600.0);
    for b in &mut middle {
        for end in ["min", "max"] {
            b["bbox"][end][0] = json!(b["bbox"][end][0].as_f64().unwrap() + 1000.0);
        }
    }
    let apart = measure(vec![base("A", 0.0, 2000.0, 720.0), middle]);
    let why = refused(json!({}), &["A", "C"], &apart);
    assert!(why.contains("do not meet in a corner"), "{why}");
    // turned off a quarter turn: a side does not fill its box
    let mut turned = base("T", 0.0, 600.0, 720.0);
    turned[0]["volume_mm3"] = json!(1000.0);
    let why = refused(json!({}), &["T"], &measure(vec![turned]));
    assert!(why.contains("turned off a quarter turn"), "{why}");
    let why = refused(json!({"name": "A Top"}), &["A"], &m);
    assert!(
        why.contains("would read as a part of the cabinet `A`"),
        "{why}"
    );
    assert!(refused(json!({}), &[], &m).contains("select the cabinets"));
    assert!(refused(json!({"joint": "dovetail"}), &["A"], &m).contains("joint must be"));
    assert!(refused(json!({"thickness": 0}), &["A"], &m).contains("thickness"));
    // overhangs that eat a piece
    let why = refused(json!({"left_overhang": -700}), &["A"], &m);
    assert!(why.contains("must not be negative"), "{why}");
}

#[test]
fn dog_hole_grid() {
    // 1000 long: centres 70 in at least, 96 apart, centred
    assert_eq!(grid(0.0, 1000.0, 70.0, 96.0), Some((9, 116.0)));
    assert_eq!(grid(0.0, 140.0, 70.0, 96.0), Some((1, 70.0)));
    assert_eq!(grid(0.0, 139.0, 70.0, 96.0), None);
    assert_eq!(grid(100.0, 300.0, 10.0, 96.0), Some((2, 152.0)));
}

#[test]
fn dog_holes_all_over_the_first_piece() {
    let m = measure(vec![base("A", 0.0, 1000.0, 720.0)]);
    let p = json!({"dog_holes": "all", "front_overhang": 40});
    let (commands, summary) = build(&p, &names(&["A"]), &m).unwrap();
    // 9 along, 5 across (600 deep: room for 460 between the margins), the first at the front left
    let hole = named(&commands, "Worktop dog hole");
    assert_eq!(hole["base"], json!(["116 mm", "-492 mm", "720 mm"]));
    assert_eq!(
        [&hole["diameter"], &hole["operation"]],
        [&json!("20 mm"), &json!("cut")]
    );
    assert_eq!(hole["targets"], json!(["Worktop"]));
    let pattern = named(&commands, "Worktop dog holes");
    assert_eq!(pattern["features"], json!(["Worktop dog hole"]));
    assert_eq!(
        [&pattern["count1"], &pattern["count2"]],
        [&json!(9), &json!(5)]
    );
    assert_eq!(
        [&pattern["dir1"], &pattern["dir2"]],
        [&json!([1.0, 0.0, 0]), &json!([0.0, 1.0, 0])]
    );
    assert_eq!(pattern["spacing1"], "96 mm");
    assert_eq!(summary["dog_holes"], 45);
}

#[test]
fn dog_holes_in_a_zone() {
    let m = measure(vec![base("A", 0.0, 1000.0, 720.0)]);
    let zone = json!({"dog_holes": "zone", "zone_x": 100, "zone_y": 100, "zone_length": 200, "zone_width": 20});
    let (commands, summary) = build(&zone, &names(&["A"]), &m).unwrap();
    // two holes along, one row: a pattern one way only
    assert_eq!(
        named(&commands, "Worktop dog hole")["base"],
        json!(["152 mm", "-490 mm", "720 mm"])
    );
    let pattern = named(&commands, "Worktop dog holes");
    assert_eq!(pattern["count1"], 2);
    assert!(pattern.get("dir2").is_none());
    assert_eq!(summary["dog_holes"], 2);
    let too_big = json!({"dog_holes": "zone", "zone_x": 500, "zone_length": 600});
    assert!(refused(too_big, &["A"], &m).contains("zone does not fit"));
    let tiny = json!({"dog_holes": "zone", "zone_length": 10});
    assert!(refused(tiny, &["A"], &m).contains("no room for a dog hole"));
}

#[test]
fn a_rebated_cut_out() {
    let m = measure(vec![base("A", 0.0, 1000.0, 720.0)]);
    let p = json!({"cutout": "rebated", "cutout_length": 300, "cutout_width": 200, "cutout_x": 500, "cutout_y": 300, "rebate_width": 10, "rebate_depth": 8});
    let (commands, _) = build(&p, &names(&["A"]), &m).unwrap();
    let rebate = named(&commands, "Worktop rebate");
    assert_eq!(rebate["corner"], json!(["340 mm", "-410 mm", "750 mm"]));
    assert_eq!(
        [&rebate["length"], &rebate["width"], &rebate["height"]],
        [&json!("320 mm"), &json!("220 mm"), &json!("8 mm")]
    );
    let opening = named(&commands, "Worktop cut-out");
    assert_eq!(opening["corner"], json!(["350 mm", "-400 mm", "720 mm"]));
    assert_eq!(
        [&opening["length"], &opening["height"]],
        [&json!("300 mm"), &json!("38 mm")]
    );
    assert_eq!(opening["targets"], json!(["Worktop"]));
    // a plain one has no rebate
    let plain = json!({"cutout": "plain"});
    let (commands, _) = build(&plain, &names(&["A"]), &m).unwrap();
    assert!(!commands.iter().any(|c| c.1["name"] == "Worktop rebate"));
    // too near the edge with its rebate, or too deep a rebate
    let off = json!({"cutout": "rebated", "cutout_y": 105, "cutout_width": 200});
    assert!(refused(off, &["A"], &m).contains("cut-out does not fit"));
    assert!(
        refused(json!({"cutout": "plain", "cutout_x": 900}), &["A"], &m).contains("does not fit")
    );
    assert!(
        refused(json!({"cutout": "rebated", "rebate_depth": 38}), &["A"], &m).contains("rebate")
    );
}

#[test]
fn a_cut_out_must_miss_a_mitred_end() {
    // piece 1 of the mitred L is cut away in front of x = 600 at the corner
    let p = json!({"joint": "mitre", "cutout": "plain", "cutout_length": 200, "cutout_width": 200, "cutout_x": 150, "cutout_y": 150});
    assert!(refused(p, &["K", "A", "B", "C"], &kitchen()).contains("does not fit"));
    let p = json!({"joint": "mitre", "cutout": "plain", "cutout_length": 200, "cutout_width": 200, "cutout_x": 750, "cutout_y": 150});
    assert!(build(&p, &names(&["K", "A", "B", "C"]), &kitchen()).is_ok());
}

#[test]
fn pieces_of_a_worktop() {
    assert!(piece_of("Worktop", "Worktop"));
    assert!(piece_of("Worktop 2", "Worktop"));
    assert!(!piece_of("Worktop return", "Worktop"));
    assert!(!piece_of("Worktop ", "Worktop"));
    assert!(!piece_of("Worktops", "Worktop"));
    // its tool's parts go with it, so a run again does not take them for a name clash
    assert!(piece_of("Worktop Tool shelf", "Worktop"));
    assert!(piece_of("Worktop Tool batten R", "Worktop"));
    assert!(!piece_of("Worktop Tool", "Worktop"));
}

#[test]
fn a_piece_belongs_to_the_longest_name_first() {
    let components = ["Worktop", "Base 1", "Worktop 2"];
    assert_eq!(owners("Worktop 2", &components), ["Worktop 2", "Worktop"]);
    assert_eq!(owners("Worktop 1", &components), ["Worktop"]);
    assert!(owners("Base 1 Top", &components).is_empty());
}

const TOOL: &str = r#"{"tool": "benchtop", "tool_width": 640, "tool_depth": 540, "tool_height": 300, "tool_x": 600, "tool_y": 320, "tool_clearance": 3}"#;

fn tool(more: Value) -> Value {
    let mut p: Value = serde_json::from_str(TOOL).unwrap();
    for (k, v) in more.as_object().unwrap() {
        p[k] = v.clone();
    }
    p
}

#[test]
fn a_benchtop_tool_on_a_shelf_in_the_cabinet_below() {
    // A from x 0 to 1000, sides 18, back 6 thick at the wall, no bottom: the floor is z 0
    let m = measure(vec![base("A", 0.0, 1000.0, 720.0)]);
    let (commands, summary) = build(&tool(json!({})), &names(&["A"]), &m).unwrap();
    // the opening: 646 x 546 through the top, its middle 600 in and 320 from the front edge,
    // behind the door
    let opening = named(&commands, "Worktop tool opening");
    assert_eq!(opening["corner"], json!(["277 mm", "-553 mm", "720 mm"]));
    assert_eq!(
        [&opening["length"], &opening["width"], &opening["height"]],
        [&json!("646 mm"), &json!("546 mm"), &json!("38 mm")]
    );
    assert_eq!(opening["targets"], json!(["Worktop"]));
    // the shelf between the sides' inner faces, from the back to the sides' front, its top
    // 300 under the top surface (758)
    let shelf = named(&commands, "Worktop Tool shelf");
    assert_eq!(shelf["corner"], json!(["18 mm", "-560 mm", "440 mm"]));
    assert_eq!(
        [&shelf["length"], &shelf["width"], &shelf["height"]],
        [&json!("964 mm"), &json!("554 mm"), &json!("18 mm")]
    );
    assert_eq!(shelf["body_name"], "Worktop Tool shelf");
    // a batten under it against each side
    let l = named(&commands, "Worktop Tool batten L");
    let r = named(&commands, "Worktop Tool batten R");
    assert_eq!(l["corner"], json!(["18 mm", "-560 mm", "400 mm"]));
    assert_eq!(r["corner"], json!(["964 mm", "-560 mm", "400 mm"]));
    assert_eq!(
        [&r["length"], &r["width"], &r["height"]],
        [&json!("18 mm"), &json!("554 mm"), &json!("40 mm")]
    );
    assert_eq!(
        summary["bodies"],
        json!([
            "Worktop",
            "Worktop Tool shelf",
            "Worktop Tool batten L",
            "Worktop Tool batten R"
        ])
    );
    assert_eq!(summary["tool"]["cabinet"], "A");
    assert_eq!(summary["tool"]["shelf_z"], 458.0);
    // no top in the test cabinet: nothing of it to cut; the tool's space for lib.rs
    assert_eq!(summary["tool"]["cut"]["targets"], json!([]));
    assert_eq!(summary["tool"]["cut"]["min"], json!([277.0, -553.0, 458.0]));
    assert_eq!(summary["tool"]["cut"]["max"], json!([923.0, -7.0, 720.0]));
    // in its history folder
    let group = &commands.last().unwrap().1;
    assert!(group["features"]
        .as_array()
        .unwrap()
        .contains(&json!("Worktop Tool shelf")));
    // no bolt spacing: no bolt holes
    assert_eq!(summary["tool"]["bolt_holes"], 0);
    // none asked for: no tool
    let (commands, summary) = build(&json!({}), &names(&["A"]), &m).unwrap();
    assert!(!commands.iter().any(|c| c.1["name"] == "Worktop Tool shelf"));
    assert!(summary.get("tool").is_none());
}

#[test]
fn a_side_wing_carries_the_top_on_past_an_end_on_two_legs() {
    // A from x 0 to 1000: a 600 mm wing past its right end, as deep and thick as the top
    let m = measure(vec![base("A", 0.0, 1000.0, 720.0)]);
    let p = json!({"wing": "right", "wing_length": 600});
    let (commands, summary) = build(&p, &names(&["A"]), &m).unwrap();
    let top = named(&commands, "Worktop");
    let wing = named(&commands, "Worktop Wing");
    assert_eq!(wing["corner"], json!(["1000 mm", "-600 mm", "720 mm"]));
    assert_eq!(
        [&wing["length"], &wing["width"], &wing["height"]],
        [&json!("600 mm"), &top["width"], &top["height"]]
    );
    // two 40 mm legs, 30 in from the free end and the edges, from the floor to its underside
    let leg = named(&commands, "Worktop Wing Leg 1");
    assert_eq!(leg["corner"], json!(["1530 mm", "-570 mm", "0 mm"]));
    assert_eq!(
        [&leg["length"], &leg["height"]],
        [&json!("40 mm"), &json!("720 mm")]
    );
    assert!(commands.iter().any(|c| c.1["name"] == "Worktop Wing Leg 2"));
    let bodies = summary["bodies"].as_array().unwrap();
    assert!(
        bodies.contains(&json!("Worktop Wing")) && bodies.contains(&json!("Worktop Wing Leg 2"))
    );
    // made again with the worktop: its parts are the worktop's
    assert!(piece_of("Worktop Wing", "Worktop") && piece_of("Worktop Wing Leg 1", "Worktop"));
    // on the left end it reaches back from x 0
    let (commands, _) = build(
        &json!({"wing": "left", "wing_length": 300}),
        &names(&["A"]),
        &m,
    )
    .unwrap();
    assert_eq!(named(&commands, "Worktop Wing")["corner"][0], "-300 mm");
    assert!(build(&json!({"wing": "up"}), &names(&["A"]), &m).is_err());
    // too short for its legs: refused, 70 mm is enough
    let short = build(
        &json!({"wing": "right", "wing_length": 4}),
        &names(&["A"]),
        &m,
    );
    assert!(short.unwrap_err().contains("at least 70 mm"));
    assert!(build(
        &json!({"wing": "right", "wing_length": 70}),
        &names(&["A"]),
        &m
    )
    .is_ok());
}

#[test]
fn a_fold_down_wing_hangs_on_a_hinge_at_the_ends_lower_edge() {
    // A from x 0 to 1000, front at y 0 facing -Y: the wing in a component of its own, no legs
    let m = measure(vec![base("A", 0.0, 1000.0, 720.0)]);
    let p = json!({"wing": "right", "wing_length": 400, "wing_support": "fold"});
    let (commands, summary) = build(&p, &names(&["A"]), &m).unwrap();
    let at = |command: &str, name: &str| {
        (commands.iter())
            .position(|c| c.0 == command && c.1["name"] == name)
            .unwrap()
    };
    let wing = at("solid.box", "Worktop Wing");
    assert!(at("component.create", "Worktop Wing") < wing);
    assert_eq!(commands[wing].1["length"], "400 mm");
    assert!(!commands.iter().any(|c| c.1["name"] == "Worktop Wing Leg 1"));
    // the hinge along the depth at the end's lower edge, made back in the worktop's component
    let hinge = &commands[at("joint.as_built", "Worktop Wing hinge")];
    assert!(commands[..at("joint.as_built", "Worktop Wing hinge")]
        .iter()
        .rev()
        .find(|c| c.0 == "component.activate")
        .is_some_and(|c| c.1["component"] == "Worktop"));
    assert_eq!(hinge.1["a"], "Worktop:1");
    assert_eq!(hinge.1["b"], "Worktop Wing:1");
    let point = &hinge.1["at"]["point"];
    assert_eq!(point, &json!([1000.0, -600.0, 720.0]));
    assert_eq!(hinge.1["at"]["z"], json!([0, 1, 0]));
    assert!(commands.iter().any(|c| c.0 == "joint.limits"
        && c.1["joint"] == "Worktop Wing hinge"
        && c.1["max"] == 90));
    let bodies = summary["bodies"].as_array().unwrap();
    assert!(bodies.contains(&json!("Worktop Wing")));
    // on the left end the axis points the other way, so it too folds down; any length will do
    let p = json!({"wing": "left", "wing_length": 50, "wing_support": "fold"});
    let (commands, _) = build(&p, &names(&["A"]), &m).unwrap();
    let hinge = (commands.iter()).find(|c| c.0 == "joint.as_built").unwrap();
    assert_eq!(hinge.1["at"]["z"], json!([0, -1, 0]));
    assert_eq!(hinge.1["at"]["point"][0], 0.0);
    assert!(build(
        &json!({"wing": "right", "wing_support": "rope"}),
        &names(&["A"]),
        &m
    )
    .is_err());
}

#[test]
fn bolt_holes_for_the_tools_feet_go_through_its_shelf() {
    // the tool's middle at (600, -280): four 8 mm holes 400 apart across, 300 front to back
    let m = measure(vec![base("A", 0.0, 1000.0, 720.0)]);
    let p = tool(json!({"bolt_x": 400, "bolt_y": 300}));
    let (commands, summary) = build(&p, &names(&["A"]), &m).unwrap();
    let holes: Vec<&Value> = (commands.iter())
        .filter(|c| {
            c.1["name"]
                .as_str()
                .is_some_and(|n| n.starts_with("Worktop Tool bolt hole"))
        })
        .map(|c| &c.1)
        .collect();
    let bases: Vec<&Value> = holes.iter().map(|h| &h["base"]).collect();
    assert_eq!(
        bases,
        [
            &json!(["400 mm", "-430 mm", "440 mm"]),
            &json!(["400 mm", "-130 mm", "440 mm"]),
            &json!(["800 mm", "-430 mm", "440 mm"]),
            &json!(["800 mm", "-130 mm", "440 mm"])
        ]
    );
    assert!(holes
        .iter()
        .all(|h| h["targets"] == json!(["Worktop Tool shelf"])
            && h["diameter"] == "8 mm"
            && h["height"] == "18 mm"
            && h["operation"] == "cut"));
    assert_eq!(summary["tool"]["bolt_holes"], 4);
    // one spacing 0: a pair; holes off the shelf (it is 964 wide) are refused
    let pair = build(&tool(json!({"bolt_x": 400})), &names(&["A"]), &m).unwrap();
    assert_eq!(pair.1["tool"]["bolt_holes"], 2);
    let off = build(&tool(json!({"bolt_x": 1200})), &names(&["A"]), &m).unwrap_err();
    assert!(off.contains("off its shelf"), "{off}");
}

#[test]
fn the_tool_shelf_stops_at_a_grooved_back_or_the_wall() {
    // a back set in between the sides, 18 from the wall; a tool shallow enough to clear it
    let mut a = base("A", 0.0, 1000.0, 720.0);
    a[2]["bbox"] = json!({"min": [18.0, -24.0, 0.0], "max": [982.0, -18.0, 720.0]});
    let p = tool(json!({"tool_depth": 500}));
    let (commands, _) = build(&p, &names(&["A"]), &measure(vec![a])).unwrap();
    assert_eq!(named(&commands, "Worktop Tool shelf")["width"], "536 mm");
    // no back: to the sides' back edge
    let mut a = base("A", 0.0, 1000.0, 720.0);
    a.remove(2);
    let (commands, _) = build(&tool(json!({})), &names(&["A"]), &measure(vec![a])).unwrap();
    assert_eq!(named(&commands, "Worktop Tool shelf")["width"], "560 mm");
}

#[test]
fn what_a_tool_refuses() {
    let m = measure(vec![base("A", 0.0, 1000.0, 720.0)]);
    let why = refused(tool(json!({"tool_height": 20})), &["A"], &m);
    assert!(why.contains("above the worktop's underside"), "{why}");
    // as thick as the worktop is still fine: the shelf right under it
    assert!(build(&tool(json!({"tool_height": 38})), &names(&["A"]), &m).is_ok());
    // 758 - 750 - 18 - 40 is under the floor
    let why = refused(tool(json!({"tool_height": 750})), &["A"], &m);
    assert!(why.contains("below the cabinet's bottom"), "{why}");
    assert!(build(&tool(json!({"tool_height": 700})), &names(&["A"]), &m).is_ok());
    // with a bottom board whose top is at 100, the floor is there
    let mut a = base("A", 0.0, 1000.0, 720.0);
    a.push(body("A Bottom", [18.0, -560.0, 82.0], [982.0, 0.0, 100.0]));
    let why = refused(tool(json!({"tool_height": 650})), &["A"], &measure(vec![a]));
    assert!(why.contains("below the cabinet's bottom"), "{why}");
    // off the piece
    let why = refused(tool(json!({"tool_x": 100})), &["A"], &m);
    assert!(why.contains("the tool's opening does not fit"), "{why}");
    let why = refused(tool(json!({"tool_width": 0})), &["A"], &m);
    assert!(why.contains("more than 0"), "{why}");
    // across the joint of two cabinets
    let two = measure(vec![
        base("A", 0.0, 600.0, 720.0),
        base("B", 600.0, 600.0, 720.0),
    ]);
    let between = "the tool's opening must lie between the sides of one cabinet";
    assert_eq!(refused(tool(json!({})), &["A", "B"], &two), between);
    // in B alone it is fine
    let p = tool(json!({"tool_x": 900, "tool_width": 400}));
    let (_, summary) = build(&p, &names(&["A", "B"]), &two).unwrap();
    assert_eq!(summary["tool"]["cabinet"], "B");
    // in the front overhang, not over the carcass
    let p = tool(json!({"tool_depth": 20, "tool_y": 15}));
    assert_eq!(refused(p, &["A"], &m), between);
    // a corner cabinet's return side does not count as a side across the run
    let p = tool(json!({"tool_x": 750, "tool_width": 200, "tool_depth": 200}));
    let k = measure(vec![corner("K", 1000.0, 560.0)]);
    assert_eq!(refused(p, &["K"], &k), between);
}

#[test]
fn the_cabinets_top_and_rails_get_the_opening_and_a_shelf_is_in_the_way() {
    let mut a = base("A", 0.0, 1000.0, 720.0);
    a.push(body("A Top", [18.0, -560.0, 702.0], [982.0, 0.0, 720.0]));
    a.push(body(
        "A Rail front",
        [18.0, -560.0, 702.0],
        [982.0, -460.0, 720.0],
    ));
    a.push(body("A Bottom", [18.0, -560.0, 0.0], [982.0, 0.0, 18.0]));
    // a shelf under the tool's shelf is not in its way
    a.push(body(
        "A Shelf 2",
        [18.0, -560.0, 200.0],
        [982.0, -6.0, 218.0],
    ));
    let m = measure(vec![a.clone()]);
    let (_, summary) = build(&tool(json!({})), &names(&["A"]), &m).unwrap();
    assert_eq!(
        summary["tool"]["cut"]["targets"],
        json!(["A Top", "A Rail front"])
    );
    // a shelf between the tool's shelf and the worktop is
    a.push(body(
        "A Shelf 1",
        [18.0, -560.0, 500.0],
        [982.0, -6.0, 518.0],
    ));
    let why = refused(tool(json!({})), &["A"], &measure(vec![a]));
    assert_eq!(
        why,
        "`A Shelf 1` is in the tool's way: make the cabinet without it"
    );
    // the door in front, if the opening reaches over it
    let m = measure(vec![base("A", 0.0, 1000.0, 720.0)]);
    let p = tool(json!({"tool_y": 290, "tool_depth": 570}));
    assert!(refused(p, &["A"], &m).contains("`A Door` is in the tool's way"));
}

#[test]
fn a_world_box_in_a_cabinets_own_frame() {
    let world = [[100.0, -500.0, 700.0], [300.0, -100.0, 720.0]];
    // on the origin, square: as it is
    let square = json!([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0]]);
    assert_eq!(
        local(world, &square),
        ([100.0, -500.0, 700.0], [200.0, 400.0, 20.0])
    );
    // moved 1000 along X and turned a quarter (its X along the world's Y)
    let turned = json!([[0, -1, 0, 1000], [1, 0, 0, 0], [0, 0, 1, 0]]);
    assert_eq!(
        local(world, &turned),
        ([-500.0, 700.0, 700.0], [400.0, 200.0, 20.0])
    );
}

#[test]
fn nothing_of_the_cabinet_where_the_shelf_and_battens_go() {
    let a = base("A", 0.0, 1000.0, 720.0);
    // a shelf of the cabinet at batten height (the tool's shelf from 440 to 458, battens 400 up)
    let mut shelf = a.clone();
    shelf.push(body(
        "A Shelf 1",
        [18.0, -560.0, 410.0],
        [982.0, -6.0, 428.0],
    ));
    let why = refused(tool(json!({})), &["A"], &measure(vec![shelf]));
    assert_eq!(
        why,
        "`A Shelf 1` is in the tool's way: make the cabinet without it"
    );
    // a divider beside the opening, in the shelf's way
    let mut divider = a.clone();
    divider.push(body(
        "A Divider 1",
        [100.0, -560.0, 18.0],
        [118.0, -6.0, 702.0],
    ));
    let why = refused(tool(json!({})), &["A"], &measure(vec![divider]));
    assert_eq!(
        why,
        "`A Divider 1` is in the tool's way: make the cabinet without it"
    );
    // just under the battens is fine
    let mut low = a;
    low.push(body(
        "A Shelf 1",
        [18.0, -560.0, 382.0],
        [982.0, -6.0, 400.0],
    ));
    assert!(build(&tool(json!({})), &names(&["A"]), &measure(vec![low])).is_ok());
}

#[test]
fn the_tools_opening_must_stop_at_the_cabinets_back() {
    let m = measure(vec![base("A", 0.0, 1000.0, 720.0)]);
    // the back's front face is 594 from the worktop's front edge: the opening to 594 is fine
    assert!(build(&tool(json!({"tool_y": 321})), &names(&["A"]), &m).is_ok());
    let why = refused(tool(json!({"tool_y": 322})), &["A"], &m);
    assert_eq!(why, "the tool's opening reaches over the cabinet's back");
}

/// A box cabinet over the plan box x0, y0, x1, y1 facing `front` (a unit axis), `height` high:
/// its sides on the left and right as seen from the front, its back opposite the front.
fn facing(name: &str, plan: [f64; 4], front: V, height: f64) -> Vec<Value> {
    let [x0, y0, x1, y1] = plan;
    // the edge of the plan box towards a direction, `t` thick
    let slab = |d: V, t: f64| -> ([f64; 3], [f64; 3]) {
        let (mut lo, mut hi) = ([x0, y0, 0.0], [x1, y1, height]);
        match d {
            [x, _] if x > 0.5 => lo[0] = x1 - t,
            [x, _] if x < -0.5 => hi[0] = x0 + t,
            [_, y] if y > 0.5 => lo[1] = y1 - t,
            _ => hi[1] = y0 + t,
        }
        (lo, hi)
    };
    let left = [front[1], -front[0]];
    let parts = [
        ("Side L", left, 18.0),
        ("Side R", left.map(|v| -v), 18.0),
        ("Back", front.map(|v| -v), 6.0),
    ];
    parts
        .iter()
        .map(|&(part, d, t)| {
            let (lo, hi) = slab(d, t);
            body(&format!("{name} {part}"), lo, hi)
        })
        .collect()
}

/// The mobile bench: A and the lower saw cabinet S facing -Y, C behind them facing +Y, back to
/// back on y = 0, and E across their right end facing +X.
fn bench() -> Value {
    measure(vec![
        facing("A", [0.0, -560.0, 600.0, 0.0], [0.0, -1.0], 720.0),
        facing("S", [600.0, -560.0, 1200.0, 0.0], [0.0, -1.0], 600.0),
        vec![body("S Top", [618.0, -560.0, 582.0], [1182.0, -6.0, 600.0])],
        facing("C", [0.0, 0.0, 1200.0, 560.0], [0.0, 1.0], 720.0),
        facing("E", [1200.0, -560.0, 1760.0, 560.0], [1.0, 0.0], 720.0),
    ])
}

#[test]
fn an_island_is_one_top_over_back_to_back_runs_and_a_turned_end() {
    let m = bench();
    // runs refuse it, and point at the island
    let err = refused(json!({}), &["A", "S", "C", "E"], &m);
    assert!(err.contains("Layout: Island or bench"), "{err}");
    let err = refused(json!({}), &["A", "C", "E"], &m);
    assert!(err.contains("do not meet in a corner"), "{err}");
    assert!(err.contains("Layout: Island or bench"), "{err}");
    // deep enough stock for one piece
    let p =
        json!({"layout": "island", "back_overhang": 40, "left_overhang": 20, "stock_depth": 1200});
    let (commands, summary) = build(&p, &names(&["A", "S", "C", "E"]), &m).unwrap();
    let top = named(&commands, "Worktop");
    // the rectangle round them all, 40 past the front and the back, on the highest top
    assert_eq!(top["corner"], json!(["-20 mm", "-600 mm", "720 mm"]));
    assert_eq!(
        [&top["length"], &top["width"]],
        [&json!("1780 mm"), &json!("1200 mm")]
    );
    assert_eq!(summary["layout"], "island");
    assert_eq!(summary["not_under_top"], json!(["S"]));
    assert!(summary.get("uncovered").is_none(), "{summary}");
}

#[test]
fn an_islands_front_is_the_way_the_first_cabinet_faces() {
    let piece = island(&bench(), &names(&["C", "A"]), [40.0, 0.0, 0.0, 0.0])
        .unwrap()
        .piece;
    // C faces +Y: its left is +X, so the piece runs from x = 1200 to 0, front edge at y = 600
    assert_eq!(
        piece.outline(),
        [
            [1200.0, -560.0],
            [0.0, -560.0],
            [0.0, 600.0],
            [1200.0, 600.0]
        ]
    );
    let piece = island(&bench(), &names(&["E"]), [0.0; 4]).unwrap().piece;
    assert_eq!(piece.length(), 1120.0);
    assert_eq!(piece.depth, 560.0);
}

#[test]
fn an_island_over_scattered_cabinets_is_refused() {
    let m = measure(vec![
        base("A", 0.0, 600.0, 720.0),
        facing("F", [2000.0, -2560.0, 2600.0, -2000.0], [0.0, -1.0], 720.0),
    ]);
    let err = refused(json!({"layout": "island"}), &["A", "F"], &m);
    assert!(err.contains("less than half"), "{err}");
    // a gap is bridged and said
    let m = measure(vec![
        base("A", 0.0, 600.0, 720.0),
        base("B", 1000.0, 600.0, 720.0),
    ]);
    let (_, summary) = build(&json!({"layout": "island"}), &names(&["A", "B"]), &m).unwrap();
    assert_eq!(summary["uncovered"], 0.25);
}

#[test]
fn an_l_corner_cabinet_covers_only_its_legs() {
    // 1000 x 1000 with 560-deep legs: 440 x 440 of its box is open
    let found = island(
        &measure(vec![corner("K", 1000.0, 560.0)]),
        &names(&["K"]),
        [0.0; 4],
    )
    .unwrap();
    assert_eq!(found.uncovered, round(440.0 * 440.0 / 1e6));
}

#[test]
fn a_split_island_is_jointed_on_the_back_to_back_line() {
    // 1200 deep in 610 mm oak stock: the joint on the line where A and S meet C, at y = 0
    let p = json!({"layout": "island", "back_overhang": 40});
    let (commands, summary) = build(&p, &names(&["A", "S", "C", "E"]), &bench()).unwrap();
    let (one, two) = (named(&commands, "Worktop 1"), named(&commands, "Worktop 2"));
    assert_eq!(one["corner"], json!(["0 mm", "-600 mm", "720 mm"]));
    assert_eq!(two["corner"], json!(["0 mm", "0 mm", "720 mm"]));
    for piece in [one, two] {
        assert_eq!(
            [&piece["length"], &piece["width"]],
            [&json!("1760 mm"), &json!("600 mm")]
        );
    }
    assert_eq!(summary["bodies"], json!(["Worktop 1", "Worktop 2"]));
    // in plywood it fits one sheet less its trim
    let p = json!({"layout": "island", "back_overhang": 40, "material": "Birch plywood", "_sheet": [2420, 1200]});
    let (_, summary) = build(&p, &names(&["A", "S", "C", "E"]), &bench()).unwrap();
    assert_eq!(summary["bodies"], json!(["Worktop"]));
    // a long top in short stock: cut on cabinet edges along it too, front strips first
    let p = json!({"layout": "island", "back_overhang": 40, "stock_length": 1300});
    let (_, summary) = build(&p, &names(&["A", "S", "C", "E"]), &bench()).unwrap();
    let lengths: Vec<&Value> = (summary["pieces"].as_array().unwrap().iter())
        .map(|p| &p["length"])
        .collect();
    assert_eq!(
        lengths,
        [&json!(1200.0), &json!(560.0), &json!(1200.0), &json!(560.0)]
    );
}

#[test]
fn joints_prefer_cabinet_edges_and_keep_clear_of_openings() {
    // the furthest edge within reach
    assert_eq!(
        joints(0.0, 1200.0, 610.0, &[40.0, 600.0, 1160.0], &[]),
        Ok(vec![600.0])
    );
    // no edge: at the stock's length, and on from there
    assert_eq!(
        joints(0.0, 2500.0, 1000.0, &[], &[]),
        Ok(vec![1000.0, 2000.0])
    );
    // pulled back out of an opening
    assert_eq!(
        joints(0.0, 1500.0, 1000.0, &[], &[(900.0, 1100.0)]),
        Ok(vec![900.0])
    );
    // an edge under the opening is skipped for one before it
    assert_eq!(
        joints(0.0, 1500.0, 1000.0, &[500.0, 950.0], &[(900.0, 1100.0)]),
        Ok(vec![500.0])
    );
    // an opening wider than the stock reaches from the start: no way through
    let err = joints(0.0, 1500.0, 600.0, &[], &[(-10.0, 700.0)]).unwrap_err();
    assert!(err.contains("move it"), "{err}");
    // split into pieces with the openings kept clear by 50 mm
    let whole = island(
        &bench(),
        &names(&["A", "S", "C", "E"]),
        [40.0, 0.0, 0.0, 40.0],
    )
    .unwrap();
    let pieces = split(
        &whole.piece,
        &whole.edges,
        [3000.0, 610.0],
        &[[100.0, 560.0, 400.0, 700.0]],
    )
    .unwrap();
    // the back-to-back line (600) is under the opening (510 to 750 with its clearance), the
    // carcass front (40) too near: cut where the clearance starts
    assert_eq!(pieces[0].depth, 510.0);
}

/// The bench's island in oak, with more fields.
fn bench_top(more: Value) -> Result<(Commands, Value), String> {
    let mut p = json!({"layout": "island", "back_overhang": 40});
    for (k, v) in more.as_object().unwrap() {
        p[k] = v.clone();
    }
    build(&p, &names(&["A", "S", "C", "E"]), &bench())
}

#[test]
fn a_cut_out_on_a_split_island_goes_through_every_piece_and_moves_the_joint() {
    // over the back-to-back line (y 600 on the top): the joint moves in front of it
    let (commands, summary) = bench_top(json!({
        "cutout": "plain", "cutout_x": 300, "cutout_y": 600, "cutout_length": 300, "cutout_width": 200
    }))
    .unwrap();
    let depths: Vec<&Value> = (summary["pieces"].as_array().unwrap().iter())
        .map(|p| &p["depth"])
        .collect();
    assert_eq!(depths, [&json!(450.0), &json!(610.0), &json!(140.0)]);
    let cut = named(&commands, "Worktop cut-out");
    assert_eq!(
        cut["targets"],
        json!(["Worktop 1", "Worktop 2", "Worktop 3"])
    );
    assert_eq!(cut["corner"], json!(["150 mm", "-100 mm", "720 mm"]));
}

#[test]
fn dog_holes_on_a_split_island_are_one_grid_clear_of_the_joint() {
    let (commands, summary) = bench_top(json!({"dog_holes": "all"})).unwrap();
    let one = named(&commands, "Worktop 1 dog hole");
    let two = named(&commands, "Worktop 2 dog hole");
    assert_eq!(one["targets"], json!(["Worktop 1"]));
    assert_eq!(two["targets"], json!(["Worktop 2"]));
    // the same columns
    assert_eq!(one["base"][0], two["base"][0]);
    let rows = |n: &str| named(&commands, n)["count2"].as_u64().unwrap();
    let cols = named(&commands, "Worktop 1 dog holes")["count1"]
        .as_u64()
        .unwrap();
    // 12 rows on the whole top's grid; the 70 mm either side of the joint at y = 0 take none
    let (y1, y2) = (
        one["base"][1]
            .as_str()
            .unwrap()
            .trim_end_matches(" mm")
            .parse::<f64>()
            .unwrap(),
        two["base"][1]
            .as_str()
            .unwrap()
            .trim_end_matches(" mm")
            .parse::<f64>()
            .unwrap(),
    );
    assert!(
        y1 + (rows("Worktop 1 dog holes") - 1) as f64 * 96.0 <= -70.0,
        "{y1}"
    );
    assert!(y2 >= 70.0, "{y2}");
    assert_eq!(
        summary["dog_holes"],
        json!(cols * (rows("Worktop 1 dog holes") + rows("Worktop 2 dog holes")))
    );
}

#[test]
fn a_tool_in_a_cabinet_turned_across_the_island() {
    // E faces +X, x 1200 to 1760, y -560 to 560: on the top (from x 0, y -600) its inside is
    // x 1206 (its back) to 1760, y 58 to 1142 between its sides; the battens stand along the top's length
    let more = json!({"tool": "benchtop", "tool_x": 1450, "tool_y": 600, "tool_width": 300,
                      "tool_depth": 400, "stock_depth": 1200});
    let (commands, summary) = bench_top(more).unwrap();
    assert_eq!(summary["tool"]["cabinet"], "E");
    let shelf = named(&commands, "Worktop Tool shelf");
    assert_eq!(shelf["corner"][0], "1206 mm");
    assert_eq!(
        [&shelf["length"], &shelf["width"]],
        [&json!("554 mm"), &json!("1084 mm")]
    );
    let l = named(&commands, "Worktop Tool batten L");
    assert_eq!(
        [&l["length"], &l["width"]],
        [&json!("554 mm"), &json!("18 mm")]
    );
}

#[test]
fn a_tool_in_the_lower_cabinet_on_a_shelf_on_its_top_or_refused() {
    // S is 600 high under a top at 720, 38 thick: 758 at the surface
    let tool = |h: f64| {
        json!({"tool": "benchtop", "tool_x": 900, "tool_y": 300, "tool_width": 400,
               "tool_depth": 300, "tool_height": h})
    };
    let (_, summary) = bench_top(tool(300.0)).unwrap();
    assert_eq!(summary["tool"]["cabinet"], "S");
    assert_eq!(summary["tool"]["shelf_z"], 458.0);
    assert_eq!(summary["tool"]["bodies"].as_array().unwrap().len(), 3);
    // on S's own top: no shelf
    let (commands, summary) = bench_top(tool(158.0)).unwrap();
    assert_eq!(summary["tool"]["bodies"], json!([]));
    assert!(!commands.iter().any(|c| c.1["name"] == "Worktop Tool shelf"));
    let opening = named(&commands, "Worktop tool opening");
    assert_eq!(opening["targets"], json!(["Worktop 1", "Worktop 2"]));
    // standing above it
    let err = bench_top(tool(100.0)).unwrap_err();
    assert!(
        err.contains("make `S` 58 mm higher, or Tool height 158 mm"),
        "{err}"
    );
    // rails instead of a top panel: nothing to stand on
    let mut rails = bench();
    let all = rails["bodies"].as_array_mut().unwrap();
    all.retain(|b| b["name"] != "S Top");
    let p = json!({"layout": "island", "back_overhang": 40});
    let mut p2 = tool(158.0);
    for (k, v) in p.as_object().unwrap() {
        p2[k] = v.clone();
    }
    let err = build(&p2, &names(&["A", "S", "C", "E"]), &rails).unwrap_err();
    assert!(err.contains("no top panel"), "{err}");
    let mut bolted = tool(158.0);
    bolted["bolt_x"] = json!(100);
    assert!(bench_top(bolted)
        .unwrap_err()
        .contains("no shelf to bolt it to"));
}

#[test]
fn a_side_wing_on_an_island_needs_one_piece_front_to_back() {
    let err = bench_top(json!({"wing": "right"})).unwrap_err();
    assert!(err.contains("one piece front to back"), "{err}");
    let (commands, _) = bench_top(json!({"wing": "right", "stock_depth": 1200})).unwrap();
    let wing = named(&commands, "Worktop Wing");
    assert_eq!(wing["corner"], json!(["1760 mm", "-600 mm", "720 mm"]));
}

#[test]
fn a_side_wing_on_a_kitchen_l_with_unequal_depths() {
    // the return 400 deep: the wing goes on piece 1's free end whatever the other's depth
    let mut c = left_wall("C", -1000.0, 600.0);
    for b in &mut c {
        b["bbox"]["max"][0] = json!(b["bbox"]["max"][0].as_f64().unwrap().min(400.0));
    }
    let m = measure(vec![base("A", 0.0, 1000.0, 720.0), c]);
    let p = json!({"wing": "right", "wing_length": 400});
    let (commands, _) = build(&p, &names(&["A", "C"]), &m).unwrap();
    assert!(commands.iter().any(|c| c.1["name"] == "Worktop Wing"));
}

#[test]
fn dog_hole_places_carry_their_unit() {
    let (commands, _) = bench_top(json!({"dog_holes": "all"})).unwrap();
    let base = &named(&commands, "Worktop 1 dog hole")["base"];
    assert!(
        base.as_array()
            .unwrap()
            .iter()
            .all(|v| v.as_str().is_some_and(|t| t.ends_with(" mm"))),
        "{base}"
    );
}

#[test]
fn a_piece_belongs_to_the_longest_worktop_file() {
    let files = ["worktop/Worktop.json", "worktop/Worktop_2.json"];
    assert_eq!(file_owner("Worktop 2", &files), Some(files[1]));
    assert_eq!(file_owner("Worktop 1", &files), Some(files[0]));
    assert_eq!(file_owner("Worktop Wing Leg 2", &files), Some(files[0]));
    assert_eq!(file_owner("Worktops", &files), None);
}

#[test]
fn a_worktops_file_keeps_the_dialogs_fields_and_hints_the_name() {
    assert_eq!(file("Bench top"), "worktop/Bench_top.json");
    assert_eq!(file("Bench top"), file("Bench-top"));
    let params = json!({"name": "Bench top", "left_overhang": 25, "selection": [1], "material": "Oak",
        "thickness": 38, "stock_length": 3000, "stock_depth": 610, "_sheet": [1, 2]});
    let kept = kept(&params);
    // the material, thickness and stock are its dialog's since #397
    assert_eq!(
        kept,
        json!({"name": "Bench top", "left_overhang": 25, "material": "Oak", "thickness": 38,
               "stock_length": 3000, "stock_depth": 610})
    );
    let reply = fields(&kept);
    assert_eq!(reply["left_overhang"]["default"], 25);
    assert_eq!(reply["name"]["default"], "Bench top");
    assert_eq!(reply["name"]["hint"], "Editing Bench top");
}

/// One cabinet 2420 wide against the wall: with a 640 front overhang the top is 2420 x 1200,
/// the plan's example, built as a torsion box (#380) of 18 mm boards.
fn torsion(more: Value) -> (Value, Value) {
    let mut p = json!({
        "construction": "torsion", "material": "Birch plywood", "front_overhang": 640,
        "compartments": 6, "compartments_y": 3,
        "_cabinet": {"units": "mm", "thickness": 18, "joints": "dowels", "joints_inner": "dowels"},
    });
    for (k, v) in more.as_object().unwrap() {
        p[k] = v.clone();
    }
    (p, measure(vec![base("A", 0.0, 2420.0, 720.0)]))
}

#[test]
fn rib_positions_from_the_frame_inward() {
    // along: 6 compartments evenly, or with dog holes each rib midway between two rows
    let along = |n, holes| ribs("Compartments along", 2420.0, 18.0, n, holes);
    let even = along(6, None).unwrap();
    assert_eq!(
        even,
        [409.333333, 809.666667, 1210.0, 1610.333333, 2010.666667]
    );
    let dogs = along(6, Some((106.0, 96.0))).unwrap();
    assert_eq!(dogs, [442.0, 826.0, 1210.0, 1594.0, 1978.0]);
    // across the same: 3 compartments on 1200, or with the hole rows from 72
    let across = |holes| ribs("Compartments across", 1200.0, 18.0, 3, holes);
    assert_eq!(across(None).unwrap(), [403.0, 797.0]);
    assert_eq!(across(Some((72.0, 96.0))).unwrap(), [408.0, 792.0]);
    // refused, naming the way: a cell under three boards, two ribs in one gap
    assert_eq!(
        along(40, None).unwrap_err(),
        "Compartments along: a cell would be under 54 mm; choose fewer than 40"
    );
    assert_eq!(
        ribs("Compartments across", 1200.0, 18.0, 13, Some((72.0, 96.0))).unwrap_err(),
        "Compartments across: two ribs would share a gap between dog holes; choose fewer than 13"
    );
    // every hole in an open cell, 29 mm clear of the ribs' faces
    for hole in (0..24).map(|i| 106.0 + 96.0 * i as f64) {
        for &rib in &dogs {
            assert!(
                (hole - rib).abs() - 10.0 - 9.0 >= 29.0 - 1e-9,
                "{hole} {rib}"
            );
        }
    }
}

#[test]
fn a_torsion_box_is_a_cabinet_where_the_top_would_be() {
    let (p, m) = torsion(json!({}));
    let (commands, summary) = build(&p, &names(&["A"]), &m).unwrap();
    // its own component, the cabinet's commands in it, then back to the worktop's
    let made = named(&commands, "Worktop box");
    assert_eq!(made["grounded"], false);
    named(&commands, "Worktop box Divider 5");
    // 2 skins, 4 frame boards, 5 ribs along, 2 across in each of the 6 cells (384 apart)
    assert_eq!(summary["bodies"].as_array().unwrap().len(), 2 + 4 + 5 + 2);
    assert_eq!(summary["thickness"], 120.0);
    assert_eq!(summary["construction"], "torsion");
    assert_eq!(
        summary["ribs"][0]["along"],
        json!([409.333333, 809.666667, 1210.0, 1610.333333, 2010.666667])
    );
    assert_eq!(summary["ribs"][0]["across"], json!([403.0, 797.0]));
    // moved last, made with its holes: centred on the piece, its underside on the cabinets
    let moved = &commands
        .iter()
        .find(|c| c.0 == "occurrence.move")
        .unwrap()
        .1;
    assert_eq!(moved["_component"], "Worktop box");
    assert_eq!(moved["matrix"][0], json!([1.0, 0.0, 0, "1210 mm"]));
    assert_eq!(moved["matrix"][1], json!([0.0, 1.0, 0, "-600 mm"]));
    assert_eq!(moved["matrix"][2], json!([0, 0, 1, "720 mm"]));
    assert!(
        commands
            .iter()
            .rposition(|c| c.0 == "occurrence.move")
            .unwrap()
            > commands.iter().rposition(|c| c.0 == "solid.box").unwrap()
    );
    // within one run
    assert!(commands.len() <= LIMIT, "{}", commands.len());
    // the cabinet takes Woodwork settings' joinery and boards
    named(&commands, "Worktop box joint Side L Front dowels");
    assert_eq!(
        named(&commands, "Worktop_box_thickness")["expression"],
        "18 mm"
    );
}

#[test]
fn dog_holes_go_through_the_top_skin_between_the_ribs() {
    let (p, m) = torsion(json!({"dog_holes": "all"}));
    let (commands, summary) = build(&p, &names(&["A"]), &m).unwrap();
    let hole = named(&commands, "Worktop dog hole");
    assert_eq!(hole["targets"], json!(["Worktop box Top"]));
    assert_eq!(hole["height"], "18 mm");
    // in the box's frame: from its middle, at the top skin's underside
    assert_eq!(hole["base"], json!(["-1104 mm", "-528 mm", "102 mm"]));
    assert_eq!(summary["dog_holes"], 288);
    assert_eq!(
        summary["ribs"][0]["along"],
        json!([442.0, 826.0, 1210.0, 1594.0, 1978.0])
    );
    assert_eq!(summary["ribs"][0]["across"], json!([408.0, 792.0]));
    // cut in the box's component, before it is moved
    let at = |c: &str, n: &str| {
        commands
            .iter()
            .position(|x| x.0 == c && x.1.to_string().contains(n))
            .unwrap()
    };
    assert!(at("component.activate", "Worktop box") < at("solid.cylinder", "Worktop dog hole"));
    assert!(at("solid.cylinder", "Worktop dog hole") < at("occurrence.move", "Worktop box"));
}

#[test]
fn a_cut_out_goes_through_the_top_skin_only() {
    let (p, m) = torsion(json!({"cutout": "rebated", "cutout_x": 1000, "cutout_y": 600}));
    let (commands, _) = build(&p, &names(&["A"]), &m).unwrap();
    let cut = named(&commands, "Worktop cut-out");
    assert_eq!(cut["targets"], json!(["Worktop box Top"]));
    assert_eq!(
        (cut["height"].as_str(), cut["corner"][2].as_str()),
        (Some("18 mm"), Some("102 mm"))
    );
    let rebate = named(&commands, "Worktop rebate");
    assert_eq!(rebate["corner"][2], "110 mm");
    // a ledge deeper than the skin
    let (p, m) = torsion(json!({"cutout": "rebated", "rebate_depth": 20}));
    assert!(refused(p, &["A"], &m).starts_with("the rebate must be"));
}

#[test]
fn a_tool_goes_through_the_box_lined_with_boards() {
    let mut more: Value = serde_json::from_str(TOOL).unwrap();
    more["tool_x"] = json!(1200);
    more["tool_y"] = json!(850);
    let (p, _) = torsion(more);
    // the cabinet under it, 900 deep inside, its sides 1200 apart round the tool
    let mut cabinet = base("A", 0.0, 2420.0, 900.0);
    cabinet.retain(|b| b["name"] != "A Door");
    let m = measure(vec![cabinet]);
    let (commands, summary) = build(&p, &names(&["A"]), &m).unwrap();
    let opening = named(&commands, "Worktop box tool opening");
    assert_eq!(
        opening["targets"],
        json!(["Worktop box Top", "Worktop box Bottom"])
    );
    assert_eq!(opening["height"], "120 mm");
    let ribs = named(&commands, "Worktop box tool opening ribs");
    let cut: Vec<&str> = ribs["targets"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t.as_str())
        .collect();
    assert!(
        cut.contains(&"Worktop box Divider 3") && cut.contains(&"Worktop box Cross divider 2"),
        "{cut:?}"
    );
    // the ribs cut the whole height, in case they reach into the skins
    assert_eq!(
        (ribs["corner"][2].as_str(), ribs["height"].as_str()),
        (Some("0 mm"), Some("120 mm"))
    );
    let lining = named(&commands, "Worktop box Tool lining front");
    assert_eq!(lining["height"], "84 mm");
    assert!(summary["bodies"]
        .as_array()
        .unwrap()
        .contains(&json!("Worktop box Tool lining R")));
}

#[test]
fn a_torsion_box_refuses() {
    let (p, m) = torsion(json!({"box_height": 70}));
    assert_eq!(
        refused(p, &["A"], &m),
        "Box height: at least 76 mm for 18 mm boards"
    );
    let (p, m) = torsion(json!({"compartments": 40}));
    assert_eq!(
        refused(p, &["A"], &m),
        "Compartments along: a cell would be under 54 mm; choose fewer than 40"
    );
    let (p, m) = torsion(json!({"compartments": 30, "dog_holes": "all"}));
    assert_eq!(
        refused(p, &["A"], &m),
        "Compartments along: two ribs would share a gap between dog holes; choose fewer than 30"
    );
    let (p, m) = torsion(json!({"openings": "front", "opening_margin": 40}));
    assert_eq!(
        refused(p, &["A"], &m),
        "Opening margin: the slots would be under 20 mm high; make it smaller or Box height higher"
    );
    let (p, m) = torsion(json!({"openings": "front", "box_height": 600, "opening_margin": 185}));
    assert_eq!(
        refused(p, &["A"], &m),
        "Opening margin: the slots would be under 20 mm long; make it smaller or Compartments along fewer"
    );
    let (p, m) = torsion(json!({"compartments_y": 30}));
    assert_eq!(
        refused(p, &["A"], &m),
        "Compartments across: a cell would be under 54 mm; choose fewer than 30"
    );
    let (p, m) = torsion(json!({"material": "Oak"}));
    assert_eq!(
        refused(p, &["A"], &m),
        "a torsion box is made of sheet: choose Birch plywood, MDF or White melamine as Material"
    );
    let (p, m) = torsion(json!({"right_overhang": 100}));
    assert_eq!(
        refused(p, &["A"], &m),
        "a torsion box skin can't be bigger than the sheet (2420 x 1200 mm) yet: make the top smaller, or Solid"
    );
    let (p, m) = torsion(json!({"wing": "left"}));
    assert!(refused(p, &["A"], &m).contains("no side wing"));
    // a mitred corner
    let mut p = torsion(json!({"joint": "mitre", "front_overhang": 40})).0;
    p["_sheet"] = json!([5000, 5000]);
    assert_eq!(
        refused(p, &["K", "A", "C"], &kitchen()),
        "a torsion box needs square ends: choose Corner joint Butt"
    );
    let mut p = torsion(json!({})).0;
    p["_cabinet"]["joints"] = json!("finger");
    assert!(refused(p, &["A"], &torsion(json!({})).1)
        .starts_with("a torsion box takes no finger joints yet"));
    let (p, m) = torsion(json!({"name": "Workbench top with a long name, 38 ch"}));
    let err = refused(p, &["A"], &m);
    assert!(
        err.starts_with("name: at most 36 characters for a torsion box"),
        "{err}"
    );
    let (p, m) = torsion(json!({"dog_holes": "zone", "zone_x": 10, "zone_y": 100}));
    assert!(refused(p, &["A"], &m)
        .starts_with("the dog hole zone must be inside the torsion box's frame"));
    // so many ribs that the box is past one run: the spacing that fits named
    let (p, m) = torsion(json!({"compartments": 33, "compartments_y": 16}));
    let err = refused(p, &["A"], &m);
    assert!(
        err.starts_with("too many ribs for one run: Compartments along "),
        "{err}"
    );
    // too many joints for one run: the spacing that fits named
    let mut p = torsion(json!({"compartments": 20, "compartments_y": 16})).0;
    p["_cabinet"]["joints"] = json!("cam");
    p["_cabinet"]["joints_inner"] = json!("cam");
    let err = refused(p, &["A"], &torsion(json!({})).1);
    assert!(
        err.starts_with("too many ribs for one run: Compartments along "),
        "{err}"
    );
}

#[test]
fn a_torsion_box_made_again_keeps_its_parameters() {
    let (mut p, m) = torsion(json!({}));
    p["_params"] = json!([
        {"name": "Worktop_box_width", "value": 2420.0},
        {"name": "Worktop_box_divider_1", "value": 400.0},
        {"name": "Other_width", "value": 600.0},
    ]);
    let (commands, _) = build(&p, &names(&["A"]), &m).unwrap();
    // the same value: left as it is; another: changed, not added again
    assert!(commands.iter().all(|c| c.1["name"] != "Worktop_box_width"));
    let pitch = named(&commands, "Worktop_box_divider_1");
    assert_eq!(pitch["expression"], "409.333333 mm");
    assert!(commands
        .iter()
        .any(|c| c.0 == "parameters.change" && c.1["name"] == "Worktop_box_divider_1"));
}

#[test]
fn a_torsion_box_board_is_a_piece_of_its_worktop() {
    for body in [
        "Worktop box Top",
        "Worktop box Side L",
        "Worktop 2 box Divider 3",
        "Worktop box Cross divider 2.1",
        "Worktop box Tool lining front",
    ] {
        assert!(piece_of(body, "Worktop"), "{body}");
    }
    assert!(!piece_of("Worktop box", "Worktop"));
    assert!(!piece_of("Worktop Top", "Worktop"));
    assert!(!piece_of("Worktop box Cross divider", "Worktop"));
    let files = ["worktop/Worktop.json", "worktop/Bench.json"];
    assert_eq!(file_owner("Worktop box Divider 3", &files), Some(files[0]));
    assert_eq!(
        file_owner("Bench 2 box Cross divider 1.4", &files),
        Some(files[1])
    );
    // a worktop made again over its old box is not refused as named like a cabinet
    let (p, mut m) = torsion(json!({}));
    m["bodies"]
        .as_array_mut()
        .unwrap()
        .push(body("Worktop box Side L", [0.0; 3], [1.0; 3]));
    assert!(build(&p, &names(&["A"]), &m).is_ok());
}

#[test]
fn a_torsion_box_in_inches() {
    // the dialog's inch defaults: 4.75 in high, ribs 7.5 in apart; the box's sizes in mm
    let (mut p, m) = torsion(json!({"units": "in", "box_height": 4.75,
                                    "front_overhang": 25.196850393700785}));
    p["thickness"] = json!(1.5);
    let (commands, summary) = build(&p, &names(&["A"]), &m).unwrap();
    assert_eq!(summary["thickness"], 120.65);
    assert_eq!(summary["ribs"][0]["across"], json!([403.0, 797.0]));
    assert_eq!(
        named(&commands, "Worktop_box_height")["expression"],
        "120.65 mm"
    );
}

#[test]
fn a_remembered_rib_spacing_along_gives_the_compartments() {
    // a top made before Compartments: 200 mm apart over 2420 is 12 compartments
    let (mut p, m) = torsion(json!({"rib_spacing_x": 200}));
    p.as_object_mut().unwrap().remove("compartments");
    let (_, summary) = build(&p, &names(&["A"]), &m).unwrap();
    assert_eq!(summary["ribs"][0]["along"].as_array().unwrap().len(), 11);
}

#[test]
fn a_worktops_stock_and_its_boards_own_materials() {
    // the stock it was made with, in mm (#397); none saved before
    assert_eq!(
        stock(&json!({"stock_length": 3600, "stock_depth": 650})),
        Some([3600.0, 650.0])
    );
    assert_eq!(
        stock(&json!({"units": "in", "stock_length": 120, "stock_depth": 24})),
        Some([3048.0, 609.6])
    );
    assert_eq!(stock(&json!({"name": "Old"})), None);
    // the boards given another material than most of them: kept when it is made again
    let measure = json!({"bodies": [
        {"name": "W box Top", "material": "Birch plywood"},
        {"name": "W box Bottom", "material": "Birch plywood"},
        {"name": "W box Front", "material": "MDF"},
        {"name": "W box Back", "material": "Default"},
    ]});
    let front = vec![("MDF".to_string(), vec!["W box Front".to_string()])];
    assert_eq!(own_materials(&measure, "Birch plywood"), front);
    // by what the worktop remembers, not by how many: a one-board worktop changed alone
    let one = json!({"bodies": [{"name": "W", "material": "MDF"}]});
    assert_eq!(
        own_materials(&one, "Oak"),
        vec![("MDF".to_string(), vec!["W".to_string()])]
    );
    // its material changed in the dialog: the old boards are all its old one, nothing kept
    let all_oak =
        json!({"bodies": [{"name": "W 1", "material": "Oak"}, {"name": "W 2", "material": "Oak"}]});
    assert!(own_materials(&all_oak, "Oak").is_empty());
}

#[test]
fn every_openings_choice_builds_in_one_run() {
    for choice in OPENINGS {
        let (p, m) = torsion(json!({"dog_holes": "all", "openings": choice}));
        let (commands, _) = build(&p, &names(&["A"]), &m).unwrap();
        // the 2420 x 1200 example: 125 to 133 commands, 113 All round
        assert!(commands.len() <= 133, "{choice}: {}", commands.len());
        let sent = commands
            .iter()
            .find(|c| c.1["name"] == "Worktop_box_opening_margin");
        assert_eq!(sent.is_some(), choice != "none", "{choice}");
    }
    // the cabinet takes the short names spelt out
    let (p, m) = torsion(json!({"openings": "fs"}));
    let (commands, _) = build(&p, &names(&["A"]), &m).unwrap();
    assert!(commands
        .iter()
        .any(|c| c.1["name"] == "Worktop box Side slot 1"));
    // a margin that would cut the boards through, and side slots too short
    let (p, m) = torsion(json!({"openings": "all", "opening_margin": 3}));
    assert_eq!(
        refused(p, &["A"], &m),
        "Opening margin: at least 5 mm, or a slot would cut its boards through to their edges"
    );
    let (p, m) = torsion(json!({"openings": "sides", "compartments_y": 16}));
    assert_eq!(
        refused(p, &["A"], &m),
        "Opening margin: the side slots would be under 20 mm long; make it smaller or Compartments across fewer"
    );
}

#[test]
fn a_remembered_rib_spacing_across_gives_the_compartments_across() {
    // a top made before Compartments across: 200 mm apart over 1200 is 6 compartments
    let (mut p, m) = torsion(json!({"rib_spacing_y": 200}));
    p.as_object_mut().unwrap().remove("compartments_y");
    let (_, summary) = build(&p, &names(&["A"]), &m).unwrap();
    assert_eq!(summary["ribs"][0]["across"].as_array().unwrap().len(), 5);
}

#[test]
fn dog_holes_of_another_size_and_spacing() {
    // ribs between rows 128 mm apart: the nearest midway line on that grid, from 100
    let along = ribs("Compartments along", 2420.0, 18.0, 6, Some((100.0, 128.0))).unwrap();
    assert_eq!(along, [420.0, 804.0, 1188.0, 1572.0, 1956.0]);
    for rib in &along {
        assert_eq!((rib - 100.0 - 64.0) % 128.0, 0.0, "{rib}");
    }
    // a 3/4 in hole on a 4 in grid: the cuts and their pattern take them
    let (p, m) = torsion(json!({"dog_holes": "all", "dog_d": 19.05, "dog_spacing": 101.6}));
    let (commands, summary) = build(&p, &names(&["A"]), &m).unwrap();
    let hole = named(&commands, "Worktop dog hole");
    assert_eq!(hole["diameter"], "19.05 mm");
    assert_eq!(
        named(&commands, "Worktop dog holes")["spacing1"],
        "101.6 mm"
    );
    // every rib midway between two columns of holes: the first column from the box's middle
    let first = 1210.0
        + hole["base"][0]
            .as_str()
            .unwrap()
            .trim_end_matches(" mm")
            .parse::<f64>()
            .unwrap();
    for rib in summary["ribs"][0]["along"].as_array().unwrap() {
        let gaps = (rib.as_f64().unwrap() - first - 50.8) / 101.6;
        assert!((gaps - gaps.round()).abs() < 1e-6, "{rib}");
    }
    // refused: a hole under 5 mm, a spacing under the hole and 10 mm, and one the ribs can't
    // stand between
    let (p, m) = torsion(json!({"dog_holes": "all", "dog_d": 4}));
    assert_eq!(refused(p, &["A"], &m), "Dog hole diameter: at least 5 mm");
    let (p, m) = torsion(json!({"dog_holes": "all", "dog_spacing": 79}));
    assert_eq!(
        refused(p, &["A"], &m),
        "Dog hole spacing: at least 80 mm (3 in)"
    );
    let (p, m) = torsion(json!({"dog_holes": "all", "dog_d": 75, "dog_spacing": 82}));
    assert_eq!(
        refused(p, &["A"], &m),
        "Dog hole spacing: at least the diameter and 10 mm (85 mm)"
    );
    let (p, m) = torsion(json!({"dog_holes": "all", "dog_d": 60, "dog_spacing": 85}));
    assert_eq!(
        refused(p, &["A"], &m),
        "Dog hole spacing: at least 88 mm for a torsion box's ribs to stand clear between the rows"
    );
    // 3 in in an inch design
    let mut inch = torsion(
        json!({"dog_holes": "all", "units": "in", "dog_spacing": 3, "dog_d": 0.75,
                                  "box_height": 4.75, "front_overhang": 25.196850393700785}),
    )
    .0;
    inch["thickness"] = json!(1.5);
    assert!(build(&inch, &names(&["A"]), &torsion(json!({})).1).is_ok());
    // a solid top takes 80 mm, and one made before has 20 on 96
    let mut solid = torsion(json!({"dog_holes": "all", "dog_spacing": 80})).0;
    solid["construction"] = json!("solid");
    solid["material"] = json!("Oak");
    assert!(build(&solid, &names(&["A"]), &torsion(json!({})).1).is_ok());
    let (p, m) = torsion(json!({"dog_holes": "all"}));
    let (commands, _) = build(&p, &names(&["A"]), &m).unwrap();
    assert_eq!(named(&commands, "Worktop dog hole")["diameter"], "20 mm");
}

/// The value of an app expression (`Worktop_box_width/2 - 9 mm`, `max(2, ceil(...))`) in mm,
/// the parameters' from their `parameters.add`.
fn value(expr: &str, params: &std::collections::HashMap<String, String>) -> f64 {
    struct P<'a> {
        s: &'a [u8],
        i: usize,
        params: &'a std::collections::HashMap<String, String>,
    }
    impl P<'_> {
        fn ws(&mut self) {
            while self.i < self.s.len() && self.s[self.i] == b' ' {
                self.i += 1;
            }
        }
        fn sum(&mut self) -> f64 {
            let mut v = self.product();
            loop {
                self.ws();
                match self.s.get(self.i) {
                    Some(b'+') => {
                        self.i += 1;
                        v += self.product();
                    }
                    Some(b'-') => {
                        self.i += 1;
                        v -= self.product();
                    }
                    _ => return v,
                }
            }
        }
        fn product(&mut self) -> f64 {
            let mut v = self.atom();
            loop {
                self.ws();
                match self.s.get(self.i) {
                    Some(b'*') => {
                        self.i += 1;
                        v *= self.atom();
                    }
                    Some(b'/') => {
                        self.i += 1;
                        v /= self.atom();
                    }
                    _ => return v,
                }
            }
        }
        fn atom(&mut self) -> f64 {
            self.ws();
            let c = self.s[self.i];
            if c == b'-' {
                self.i += 1;
                return -self.atom();
            }
            if c == b'(' {
                self.i += 1;
                let v = self.sum();
                self.ws();
                self.i += 1;
                return v;
            }
            let start = self.i;
            if c.is_ascii_digit() || c == b'.' {
                while self.i < self.s.len()
                    && (self.s[self.i].is_ascii_digit() || self.s[self.i] == b'.')
                {
                    self.i += 1;
                }
                let v: f64 = std::str::from_utf8(&self.s[start..self.i])
                    .unwrap()
                    .parse()
                    .unwrap();
                self.ws();
                if self.s[self.i..].starts_with(b"mm") {
                    self.i += 2;
                }
                return v;
            }
            while self.i < self.s.len()
                && (self.s[self.i].is_ascii_alphanumeric() || self.s[self.i] == b'_')
            {
                self.i += 1;
            }
            let word = std::str::from_utf8(&self.s[start..self.i])
                .unwrap()
                .to_string();
            self.ws();
            if self.s.get(self.i) == Some(&b'(') {
                self.i += 1;
                let mut args = vec![self.sum()];
                self.ws();
                while self.s[self.i] == b',' {
                    self.i += 1;
                    args.push(self.sum());
                    self.ws();
                }
                self.i += 1;
                return match word.as_str() {
                    "max" => args.iter().cloned().fold(f64::MIN, f64::max),
                    "min" => args.iter().cloned().fold(f64::MAX, f64::min),
                    "ceil" => args[0].ceil(),
                    "floor" => args[0].floor(),
                    _ => panic!("{word}"),
                };
            }
            let e = self
                .params
                .get(&word)
                .unwrap_or_else(|| panic!("no {word}"));
            value(e, self.params)
        }
    }
    let mut p = P {
        s: expr.as_bytes(),
        i: 0,
        params,
    };
    p.sum()
}

#[test]
fn fasteners_stay_on_the_ribs_and_clear_of_the_holes_and_slots() {
    let (p, m) = torsion(json!({"dog_holes": "all", "openings": "all"}));
    let (commands, summary) = build(&p, &names(&["A"]), &m).unwrap();
    let params: std::collections::HashMap<String, String> = (commands.iter())
        .filter(|c| c.0.starts_with("parameters."))
        .map(|c| {
            (
                c.1["name"].as_str().unwrap().to_string(),
                c.1["expression"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let num = |v: &Value| value(v.as_str().unwrap(), &params);
    let (t, (w, d), high) = (18.0, (2420.0, 1200.0), 120.0);
    // every fastener hole: its axis from base along axis, as points, and its radius
    let mut holes: Vec<(String, Vec<[f64; 3]>, f64)> = Vec::new();
    for (_, a) in commands.iter().filter(|c| c.0 == "solid.cylinder") {
        let name = a["name"].as_str().unwrap();
        if !name.contains(" joint ") {
            continue;
        }
        let base = [num(&a["base"][0]), num(&a["base"][1]), num(&a["base"][2])];
        let axis = [0, 1, 2].map(|i| a["axis"][i].as_f64().unwrap());
        let (h, r) = (num(&a["height"]), num(&a["diameter"]) / 2.0);
        // its copies, if a pattern repeats it
        let pattern = (commands.iter()).find(|c| {
            c.0 == "solid.pattern.rectangular"
                && c.1["features"].as_array().unwrap().contains(&json!(name))
        });
        let (count, step, dir) = match pattern {
            Some((_, p)) => (
                p["count1"]
                    .as_str()
                    .map_or_else(|| p["count1"].as_f64().unwrap(), |c| value(c, &params))
                    as usize,
                num(&p["spacing1"]),
                [0, 1, 2].map(|i| p["dir1"][i].as_f64().unwrap()),
            ),
            None => (1, 0.0, [0.0; 3]),
        };
        for k in 0..count {
            let at = [0, 1, 2].map(|i| base[i] + dir[i] * step * k as f64);
            let points = (0..=10)
                .map(|s| [0, 1, 2].map(|i| at[i] + axis[i] * h * s as f64 / 10.0))
                .collect();
            holes.push((name.to_string(), points, r));
        }
    }
    assert!(holes.len() > 40, "{}", holes.len());
    // the box's frame: x from -1210, y from -600, z from 0
    let (along, across) = (&summary["ribs"][0]["along"], &summary["ribs"][0]["across"]);
    let ribs_x: Vec<f64> = along
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap() - w / 2.0)
        .collect();
    let ribs_y: Vec<f64> = across
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap() - d / 2.0)
        .collect();
    for (name, points, _) in &holes {
        // a skin's fastener into a rib is on its centreline
        if name.contains("joint Top Divider") || name.contains("joint Bottom Divider") {
            assert!(
                ribs_x.iter().any(|x| (points[0][0] - x).abs() < 1e-6),
                "{name} {:?}",
                points[0]
            );
        }
        if name.contains("joint Top Cross divider") || name.contains("joint Bottom Cross divider") {
            assert!(
                ribs_y.iter().any(|y| (points[0][1] - y).abs() < 1e-6),
                "{name} {:?}",
                points[0]
            );
        }
    }
    // no hole in a slot: the slots' boxes (front and back through the depth, sides through
    // the width), from the tunnels' cuts
    let slots: Vec<([f64; 3], [f64; 3])> = (commands.iter())
        .filter(|c| c.0 == "solid.box" && c.1["name"].as_str().unwrap().contains("lot "))
        .flat_map(|(_, a)| {
            let lo = [
                num(&a["corner"][0]),
                num(&a["corner"][1]),
                num(&a["corner"][2]),
            ];
            let size = [num(&a["length"]), num(&a["width"]), num(&a["height"])];
            let h = size[2];
            // the slot with its round ends, as a box that long; its copies
            let name = a["name"].as_str().unwrap().to_string();
            let pattern = (commands.iter())
                .find(|c| {
                    c.0 == "solid.pattern.rectangular"
                        && c.1["features"].as_array().unwrap().contains(&json!(name))
                })
                .map(|(_, p)| {
                    (
                        p["count1"].as_u64().unwrap() as usize,
                        num(&p["spacing1"]),
                        [0, 1, 2].map(|i| p["dir1"][i].as_f64().unwrap()),
                    )
                });
            let (count, step, dir) = pattern.unwrap_or((1, 0.0, [0.0; 3]));
            let along = if size[0] < size[1] { 0 } else { 1 };
            (0..count)
                .map(move |k| {
                    let mut a = [0, 1, 2].map(|i| lo[i] + dir[i] * step * k as f64);
                    let mut b = [0, 1, 2].map(|i| a[i] + size[i]);
                    a[along] -= h / 2.0;
                    b[along] += h / 2.0;
                    (a, b)
                })
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(!slots.is_empty());
    for (name, points, r) in &holes {
        for (a, b) in &slots {
            let inside = points
                .iter()
                .any(|p| (0..3).all(|i| p[i] > a[i] - r + 1e-6 && p[i] < b[i] + r - 1e-6));
            assert!(!inside, "{name} meets a slot {a:?} {b:?}");
        }
    }
    // no hole meets a dog hole (through the top skin, 20 mm on the 96 mm grid)
    let dog = named(&commands, "Worktop dog hole");
    let (x0, y0) = (num(&dog["base"][0]), num(&dog["base"][1]));
    for (name, points, r) in &holes {
        for p in points.iter().filter(|p| p[2] > high - t - 1e-6) {
            let (dx, dy) = ((p[0] - x0).rem_euclid(96.0), (p[1] - y0).rem_euclid(96.0));
            let (dx, dy) = (dx.min(96.0 - dx), dy.min(96.0 - dy));
            assert!(
                (dx * dx + dy * dy).sqrt() > 10.0 + r,
                "{name} meets a dog hole at {p:?}"
            );
        }
    }
}

#[test]
fn every_joinery_fits_the_example_in_one_run() {
    // the default 2420 x 1200 top with dog holes, every Openings choice, every method: the
    // egg-crate's alike rib joints are one cut a stretch and patterns (screws: 191 at most)
    for method in [
        "dowels",
        "screws",
        "confirmat",
        "pocket",
        "cam",
        "biscuit",
        "dado",
    ] {
        for choice in OPENINGS {
            let (mut p, m) = torsion(json!({"dog_holes": "all", "openings": choice}));
            p["_cabinet"]["joints"] = json!(method);
            p["_cabinet"]["joints_inner"] = json!(method);
            let built = build(&p, &names(&["A"]), &m);
            assert!(built.is_ok(), "{method} {choice}: {:?}", built.err());
        }
    }
}
