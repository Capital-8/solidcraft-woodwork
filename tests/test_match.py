"""Match selected: a new cabinet takes and follows the selected one's sizes."""
from helpers import *


def test_match_selected(approval):
    # Match selected: B takes A's height, depth, thickness and plinth, and the run's shared
    # parameters (`Run_A_height`, ...) size all three afterwards.
    # The corner cabinet too. In an inch design, with B's own sizes given in inches.
    a = {"name": "A", "height": 900, "depth": 400, "thickness": 19, "plinth": 100}
    results = cli([{"command": "document.units", "params": {"units": "in"}},
                   plugin(approval, "cabinet", a),
                   select("A Top"),
                   plugin(approval, "cabinet", {"name": "B", "units": "in", "width": 20, "doors": 1,
                                                "match": "selected", "place": "right"}),
                   select("B Top"),
                   plugin(approval, "corner", {"name": "K", "match": "selected", "place": "right"}),
                   {"command": "inspect.measure", "params": {}},
                   {"command": "parameters.change", "params": {"changes": {"Run_A_height": "800 mm", "Run_A_plinth": "150 mm"}}},
                   {"command": "inspect.measure", "params": {}},
                   {"command": "document.inspect", "params": {"bodies": False, "timeline": True}}])
    box = boxes(results[6])
    assert box["B Side L"] == [300, -200, 0, 319, 200, 900], box["B Side L"]
    assert box["B Bottom"][2] == 100 and box["B Side R"][3] == 808, (box["B Bottom"], box["B Side R"])
    assert box["K Side L"][5] == 900 and box["K Bottom"][2] == 100, (box["K Side L"], box["K Bottom"])
    box = boxes(results[8])
    for cabinet in "ABK":
        assert box[f"{cabinet} Side L"][5] == 800 and box[f"{cabinet} Bottom"][2] == 150, cabinet
    assert not [f["name"] for f in results[9]["timeline"] if f["warning"]]


def test_match_follows_what_is_picked(approval):
    # The Cabinet hook gives Match selected Yes when a cabinet is picked and hides it otherwise.
    # A script that leaves `match` out gets that: B, with A's top selected, is matched. One that
    # says `selected` with nothing picked or selected is not refused: C is made unmatched.
    b = plugin(approval, "cabinet", {"name": "B", "place": "right"})
    del b["params"]["params"]["match"]
    results = cli([plugin(approval, "cabinet", {"name": "A", "height": 900}), select("A Top"), b,
                   plugin(approval, "cabinet", {"name": "C", "match": "selected", "place": "origin"}),
                   {"command": "document.inspect", "params": {"bodies": False, "timeline": False}}])
    params = {p["name"]: p.get("expression") for p in results[4]["params"]}
    assert params["B_height"] == params["A_height"] == "Run_A_height", params["B_height"]
    assert params["C_height"] != "Run_A_height", params["C_height"]


def test_a_run_shares_its_sizes_and_survives_a_deleted_cabinet(approval):
    # Shared groups (#137): B matched to A and C matched to B all point at A's run
    # (`Run_A_height`), not at each other. A deleted, with its parameters, breaks nothing:
    # the run's height still sizes B and C. Changing B's own parameter takes only B out.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "height": 900}), select("A Top"),
        plugin(approval, "cabinet", {"name": "B", "match": "selected", "place": "right"}), select("B Top"),
        plugin(approval, "cabinet", {"name": "C", "match": "selected", "place": "right"}),
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}},
        {"command": "component.delete", "params": {"component": "A"}},
        {"command": "parameters.delete", "params": {"name": "A_height"}},
        {"command": "parameters.change", "params": {"changes": {"Run_A_height": "800 mm", "B_height": "700 mm"}}},
        MEASURE])
    params = {p["name"]: p.get("expression") for p in results[5]["params"]}
    assert params["A_height"] == params["B_height"] == params["C_height"] == "Run_A_height", params
    assert params["Run_A_height"] == "900 mm", params["Run_A_height"]
    box = boxes(results[9])
    assert box["C Side L"][5] == 800 and box["B Side L"][5] == 700, (box["C Side L"], box["B Side L"])


def test_a_matched_cabinet_keeps_following_the_line_over_a_base(approval):
    # #332: A along a 910 mm line with Height from line, B matched to it, a worktop over both
    # and a base under them with Keep overall height: B's height keeps the run's expression (the
    # run's parameter less what the base took off), so the line moved to 950 grows both, and the
    # worktop is made again on their equal tops.
    along = {"place": "line", "line": [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}],
             "height_line": [{"type": "external_sketch_curve", "sketch": 2, "id": "l1"}], "depth": 400}
    results = designed(approval, NONE, [
        {"command": "sketch.create", "params": {"plane": "XY", "name": "Floor"}},
        {"command": "sketch.line", "params": {"points": [[200, 500], [1400, 500]]}},
        {"command": "sketch.finish", "params": {}},
        {"command": "sketch.create", "params": {"plane": "XY", "name": "Top"}},
        {"command": "sketch.line", "params": {"points": [[0, 2000], [910, 2000]]}},
        {"command": "sketch.dimension", "params": {"entities": ["l1"], "value": "910 mm"}},
        {"command": "sketch.finish", "params": {}},
        plugin(approval, "cabinet", {**along, "name": "A", "width": 600, "shelves": 0, "doors": 0}),
        select("A Top"),
        plugin(approval, "cabinet", {"name": "B", "match": "selected", "place": "right",
                                     "shelves": 0, "doors": 0}),
        pick("A Side L", "B Side L"), plugin(approval, "worktop", {"front_overhang": 0}),
        pick("A Side L", "B Side L"),
        plugin(approval, "base", {"name": "Bench", "under": "casters", "keep_height": "yes"}),
        MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}},
        {"command": "parameters.change", "params": {"name": "Top_l1", "expression": "950 mm"}},
        MEASURE,
        plugin(approval, "rebuild", {}), MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}}])
    params = {p["name"]: p.get("expression") for p in results[15]["params"]}
    # the base took 208 mm off (100 casters, 70 frame, 38 worktop): the matched cabinet keeps
    # the run's parameter, the line cabinet the line's
    assert params["Run_A_height"] == "Top_l1", params["Run_A_height"]
    assert params["A_height"] == "Top_l1 - 208 mm", params["A_height"]
    assert params["B_height"] == "Run_A_height - 208 mm", params["B_height"]
    box = boxes(results[14])
    assert box["A Side L"][5] == box["B Side L"][5] == 872, (box["A Side L"], box["B Side L"])
    # the line moved: both grow, the matched one with the line cabinet
    box = boxes(results[19])
    assert box["A Side L"][5] == box["B Side L"][5] == 912, (box["A Side L"], box["B Side L"])
    assert box["Worktop"][2] == 912, box["Worktop"]


def test_a_matched_cabinet_over_a_base_keeps_its_run(approval):
    # #332 without a line: A, 900 tall, B matched to it, a base under both with Keep overall
    # height: both heights keep the run's parameter less the lift, so the run is not orphaned
    # and the two tops stay equal.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "height": 900, "width": 600, "shelves": 0, "doors": 0}),
        select("A Top"),
        plugin(approval, "cabinet", {"name": "B", "match": "selected", "place": "right",
                                     "shelves": 0, "doors": 0}),
        pick("A Side L", "B Side L"),
        plugin(approval, "base", {"name": "Bench", "under": "casters", "keep_height": "yes"}),
        MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}}])
    params = {p["name"]: p.get("expression") for p in results[6]["params"]}
    assert params["Run_A_height"] == "900 mm", params["Run_A_height"]
    assert params["A_height"] == "Run_A_height - 170 mm", params["A_height"]
    assert params["B_height"] == "Run_A_height - 170 mm", params["B_height"]
    box = boxes(results[5])
    assert box["A Side L"][5] == box["B Side L"][5] == 900, (box["A Side L"], box["B Side L"])


def test_a_matched_cabinet_keeps_a_subtraction_the_user_wrote(approval):
    # #354: the user wrote the run's parameter themselves (`Tall - 100 mm`): the base's lift is
    # not in it, so the member stays in the run, and the base lowers it as it lowers any other.
    # The height keeps its expression, so the cabinet follows `Tall` again.
    results = designed(approval, NONE, [
        {"command": "parameters.add", "params": {"name": "Tall", "expression": "1200 mm"}},
        plugin(approval, "cabinet", {"name": "A", "height": 900, "width": 600, "shelves": 0, "doors": 0}),
        pick("A Side L"),
        plugin(approval, "base", {"name": "Bench", "under": "casters", "keep_height": "yes"}),
        {"command": "parameters.change", "params": {"name": "A_height", "expression": "Tall - 100 mm"}},
        select("A Top"),
        plugin(approval, "cabinet", {"name": "B", "match": "selected", "place": "right",
                                     "shelves": 0, "doors": 0}),
        pick(),
        plugin(approval, "base", {"name": "Bench", "under": "casters", "caster_height": 110,
                                  "keep_height": "yes"}),
        MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}},
        {"command": "parameters.change", "params": {"name": "Tall", "expression": "1400 mm"}},
        MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}}])
    params = {p["name"]: (p["value"], p.get("expression")) for p in results[10]["params"]}
    # the group's parameter is the user's own subtraction: the base's lift is not in it
    assert params["Run_A_height"] == (1100.0, "Tall - 100 mm"), params["Run_A_height"]
    # the member stays in the run: the base lowers it, and its expression says so
    assert params["A_height"] == (920.0, "Run_A_height - 180 mm"), params["A_height"]
    box = boxes(results[9])
    assert box["A Side L"][5] - box["A Side L"][2] == 920, box["A Side L"]
    # `Tall` moved: the cabinet follows it again
    params = {p["name"]: (p["value"], p.get("expression")) for p in results[13]["params"]}
    assert params["A_height"] == (1120.0, "Run_A_height - 180 mm"), params["A_height"]
    box = boxes(results[12])
    assert box["A Side L"][5] - box["A Side L"][2] == 1120, box["A Side L"]


def test_a_matched_cabinet_follows_a_line_without_a_dimension_again(approval):
    # #332: A's height comes from an edge (a line with no driving dimension, so no expression
    # to follow), B is matched to it, a base with Keep overall height lifts them: the edge
    # grows to 950 mm and Apply settings reads the line again: A follows the line (950 - 170 =
    # 780), not the run's parameter, which would keep it at 730.
    results = designed(approval, NONE, [
        {"command": "sketch.create", "params": {"plane": "XY", "name": "Floor"}},
        {"command": "sketch.line", "params": {"points": [[200, 500], [1400, 500]]}},
        {"command": "sketch.finish", "params": {}},
        {"command": "parameters.add", "params": {"name": "Board_len", "expression": "900 mm"}},
        {"command": "solid.box", "params": {"name": "Board", "body_name": "Board",
                                            "corner": [0, 3000, 0], "length": "Board_len",
                                            "width": 100, "height": 100}},
        plugin(approval, "cabinet", {"name": "A", "width": 600, "depth": 400, "shelves": 0, "doors": 0,
                                     "place": "line",
                                     "line": [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}],
                                     "height_line": [{"type": "edge", "body": "Board", "index": 1,
                                                      "point": [450, 3000, 100]}]}),
        select("A Top"),
        plugin(approval, "cabinet", {"name": "B", "match": "selected", "place": "right",
                                     "shelves": 0, "doors": 0}),
        pick("A Side L", "B Side L"),
        plugin(approval, "base", {"name": "Bench", "under": "casters", "keep_height": "yes"}),
        MEASURE,
        {"command": "parameters.change", "params": {"name": "Board_len", "expression": "950 mm"}},
        plugin(approval, "rebuild", {}),
        MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}}])
    params = {p["name"]: (p["value"], p.get("expression")) for p in results[14]["params"]}
    # the cabinet the line gives its height to follows the line: 950 mm less the base's 170 mm
    assert params["A_height"] == (780.0, "780 mm"), params["A_height"]
    # the cabinet of the run keeps the run's expression: it waits for the run to change
    assert params["B_height"] == (730.0, "Run_A_height - 170 mm"), params["B_height"]
    box = boxes(results[13])
    assert box["A Side L"][5] - box["A Side L"][2] == 780, box["A Side L"]


def test_a_cabinet_matched_after_a_base_joins_the_run(approval):
    # #347 (the issue's steps): A, B matched to it, a base with Keep overall height under both,
    # then C matched to A. C stands beside A at the base's level, so it joins the run lowered by
    # the base's lift (`Run_A_height - 170 mm`, tops level), with no second group
    # `Run_A_height_2`: #332 gave C the same 730 mm in a group of its own, which split the run.
    # The run's parameter moves all three.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "height": 900, "width": 600, "shelves": 0, "doors": 0}),
        select("A Top"),
        plugin(approval, "cabinet", {"name": "B", "match": "selected", "place": "right",
                                     "shelves": 0, "doors": 0}),
        pick("A Side L", "B Side L"),
        plugin(approval, "base", {"name": "Bench", "under": "casters", "keep_height": "yes"}),
        select("A Side R"),
        plugin(approval, "cabinet", {"name": "C", "match": "selected", "place": "left",
                                     "shelves": 0, "doors": 0}),
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}},
        {"command": "parameters.change", "params": {"name": "Run_A_height", "expression": "1000 mm"}},
        MEASURE])
    params = {p["name"]: (p.get("expression"), p["value"]) for p in results[7]["params"]}
    assert "Run_A_height_2" not in params, params["Run_A_height_2"]
    assert params["A_height"] == ("Run_A_height - 170 mm", 730.0), params["A_height"]
    assert params["B_height"] == ("Run_A_height - 170 mm", 730.0), params["B_height"]
    assert params["C_height"] == ("Run_A_height - 170 mm", 730.0), params["C_height"]
    # the run's parameter moves all three: the tops stay level
    box = boxes(results[9])
    tops = [box[f"{c} Side L"][5] for c in "ABC"]
    assert tops == [1000, 1000, 1000], tops


def test_a_cabinet_matched_to_a_line_cabinet_after_a_base_joins_the_run(approval):
    # #347: A's height comes from a 910 mm line, so a base with Keep overall height takes A out
    # of the run (`Top_l1 - 170 mm`). C matched to A after the base joins the run named after A,
    # lowered by the lift, not a run of its own: the line moved to 950 grows A, B and C alike.
    along = {"place": "line", "line": [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}],
             "height_line": [{"type": "external_sketch_curve", "sketch": 2, "id": "l1"}], "depth": 400}
    results = designed(approval, NONE, [
        {"command": "sketch.create", "params": {"plane": "XY", "name": "Floor"}},
        {"command": "sketch.line", "params": {"points": [[200, 500], [1400, 500]]}},
        {"command": "sketch.finish", "params": {}},
        {"command": "sketch.create", "params": {"plane": "XY", "name": "Top"}},
        {"command": "sketch.line", "params": {"points": [[0, 2000], [910, 2000]]}},
        {"command": "sketch.dimension", "params": {"entities": ["l1"], "value": "910 mm"}},
        {"command": "sketch.finish", "params": {}},
        plugin(approval, "cabinet", {**along, "name": "A", "width": 600, "shelves": 0, "doors": 0}),
        select("A Top"),
        plugin(approval, "cabinet", {"name": "B", "match": "selected", "place": "right",
                                     "shelves": 0, "doors": 0}),
        pick("A Side L", "B Side L"),
        plugin(approval, "base", {"name": "Bench", "under": "casters", "keep_height": "yes"}),
        select("A Side R"),
        plugin(approval, "cabinet", {"name": "C", "match": "selected", "place": "left",
                                     "shelves": 0, "doors": 0}),
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}},
        {"command": "parameters.change", "params": {"name": "Top_l1", "expression": "950 mm"}},
        plugin(approval, "rebuild", {}), MEASURE])
    params = {p["name"]: p.get("expression") for p in results[14]["params"]}
    assert "Run_A_height_2" not in params, params["Run_A_height_2"]
    assert params["Run_A_height"] == "Top_l1", params["Run_A_height"]
    assert params["C_height"] == "Run_A_height - 170 mm", params["C_height"]
    box = boxes(results[17])
    tops = [box[f"{c} Side L"][5] for c in "ABC"]
    assert tops == [950, 950, 950], tops


def test_a_matched_cabinet_keeps_its_run_on_a_base_that_does_not_keep_the_height(approval):
    # #332: a base with Keep overall height off does not lower the cabinets, so the run's
    # expression is left alone; run again with it on, the run's expression is kept.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "height": 900, "width": 600, "shelves": 0, "doors": 0}),
        select("A Top"),
        plugin(approval, "cabinet", {"name": "B", "match": "selected", "place": "right",
                                     "shelves": 0, "doors": 0}),
        pick("A Side L", "B Side L"),
        plugin(approval, "base", {"name": "Bench", "under": "casters"}),
        MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}},
        pick(), plugin(approval, "base", {"name": "Bench", "under": "casters", "keep_height": "yes"}),
        MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}}])
    params = {p["name"]: p.get("expression") for p in results[6]["params"]}
    assert params["B_height"] == "Run_A_height", params["B_height"]
    box = boxes(results[5])
    assert box["A Side L"][5] == box["B Side L"][5] == 1070, (box["A Side L"], box["B Side L"])
    # the same base with Keep overall height on: the run's expression is kept
    params = {p["name"]: p.get("expression") for p in results[10]["params"]}
    assert params["B_height"] == "Run_A_height - 170 mm", params["B_height"]
    box = boxes(results[9])
    assert box["A Side L"][5] == box["B Side L"][5] == 900, (box["A Side L"], box["B Side L"])


def test_a_matched_cabinet_given_its_own_height_leaves_the_run(approval):
    # #332: Edit gives a matched cabinet's height a value of its own: it leaves the run, and
    # the base does not put it back in. The cabinet that kept the run still follows it.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "height": 900, "width": 600, "shelves": 0, "doors": 0}),
        select("A Top"),
        plugin(approval, "cabinet", {"name": "B", "match": "selected", "place": "right",
                                     "shelves": 0, "doors": 0}),
        pick("A Side L", "B Side L"),
        plugin(approval, "base", {"name": "Bench", "under": "casters", "keep_height": "yes"}),
        select("B Side L"),
        plugin(approval, "edit", {"height": 800}),
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}}])
    params = {p["name"]: p.get("expression") for p in results[7]["params"]}
    assert params["B_height"] == "800 mm", params["B_height"]
    assert params["A_height"] == "Run_A_height - 170 mm", params["A_height"]


def test_a_matched_cabinet_in_inches_keeps_its_run_after_an_edit(approval):
    # #332: the Edit dialog shows the height rounded to 1e-4 of the cabinet's unit, so the run
    # is compared with that rounding: an inch design keeps its run after an Edit.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "units": "in", "height": 35.4331, "width": 23.622,
                                      "shelves": 0, "doors": 0}),
        select("A Top"),
        plugin(approval, "cabinet", {"name": "B", "units": "in", "match": "selected", "place": "right",
                                     "shelves": 0, "doors": 0}),
        pick("A Side L", "B Side L"),
        plugin(approval, "base", {"name": "Bench", "under": "casters", "keep_height": "yes"}),
        select("B Side L"),
        plugin(approval, "edit", {"width": 27.5591, "height": 28.7402}),
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}}])
    params = {p["name"]: p.get("expression") for p in results[7]["params"]}
    assert params["B_height"] == "Run_A_height - 170 mm", params["B_height"]


def test_a_run_over_a_size_of_the_first_cabinet_stands_on_its_own(approval):
    # A's depth was an expression over its own height: the run takes the value (600 mm), so A's
    # height changed alone leaves B's depth, and A deleted with its parameters breaks nothing.
    results = designed(approval, NONE, [
        plugin(approval, "cabinet", {"name": "A", "height": 900, "depth": 600}),
        {"command": "parameters.change", "params": {"name": "A_depth", "expression": "A_height - 300 mm"}},
        select("A Top"),
        plugin(approval, "cabinet", {"name": "B", "match": "selected", "place": "right"}),
        {"command": "parameters.change", "params": {"name": "A_height", "expression": "700 mm"}},
        MEASURE,
        {"command": "component.delete", "params": {"component": "A"}},
        {"command": "parameters.delete", "params": {"name": "A_height"}},
        {"command": "parameters.delete", "params": {"name": "A_depth"}},
        {"command": "parameters.change", "params": {"name": "Run_A_depth", "expression": "500 mm"}},
        MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": True}}])
    before, after = boxes(results[5]), boxes(results[10])
    assert before["B Side L"][4] - before["B Side L"][1] == 600, before["B Side L"]
    assert after["B Side L"][4] - after["B Side L"][1] == 500, after["B Side L"]
    assert not [f["name"] for f in results[11]["timeline"] if f["error"]], results[11]["timeline"]


def test_a_run_over_a_sketchs_dimension_follows_the_line(approval):
    # #345: a sketch named "Cabinet plan" and a cabinet named "Cabinet": the line's dimension is
    # `Cabinet_plan_l1`, which starts with the cabinet's prefix but is the sketch's own. The run
    # takes the expression, so the run follows the line: both cabinets grow when it moves.
    line = [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}]
    results = designed(approval, NONE, [
        {"command": "sketch.create", "params": {"plane": "XY", "name": "Cabinet plan"}},
        {"command": "sketch.line", "params": {"points": [[200, 500], [1110, 500]]}},
        {"command": "sketch.dimension", "params": {"entities": ["l1"], "value": "910 mm"}},
        {"command": "sketch.finish", "params": {}},
        plugin(approval, "cabinet", {"name": "Cabinet", "place": "line", "line": line,
                                     "height_line": line, "width": 600, "shelves": 0, "doors": 0}),
        select("Cabinet Top"),
        plugin(approval, "cabinet", {"name": "B", "match": "selected", "place": "right",
                                     "shelves": 0, "doors": 0}),
        MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}},
        {"command": "parameters.change", "params": {"name": "Cabinet_plan_l1", "expression": "950 mm"}},
        plugin(approval, "rebuild", {}),
        MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}}])
    params = {p["name"]: p.get("expression") for p in results[8]["params"]}
    # the group's parameter keeps the line's expression, not the number it had
    assert params["Run_Cabinet_height"] == "Cabinet_plan_l1", params["Run_Cabinet_height"]
    box = boxes(results[7])
    assert box["Cabinet Side L"][5] == box["B Side L"][5] == 910, box
    # the line moved: both grow, the matched one with the line cabinet
    box = boxes(results[11])
    assert box["Cabinet Side L"][5] == box["B Side L"][5] == 950, box


def test_a_run_over_a_sketchs_dimension_follows_the_line_in_depth(approval):
    # #345: the depth from a line too: a second sketch "Cabinet plan 2", whose line's dimension
    # `Cabinet_plan_2_l1` is the depth's expression. It is the sketch's, not the cabinet's: the
    # run takes the expression, so the run follows the line in depth as well.
    line = [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}]
    deep = [{"type": "external_sketch_curve", "sketch": 2, "id": "l1"}]
    results = designed(approval, NONE, [
        {"command": "sketch.create", "params": {"plane": "XY", "name": "Cabinet plan"}},
        {"command": "sketch.line", "params": {"points": [[200, 500], [1110, 500]]}},
        {"command": "sketch.dimension", "params": {"entities": ["l1"], "value": "910 mm"}},
        {"command": "sketch.finish", "params": {}},
        {"command": "sketch.create", "params": {"plane": "XY", "name": "Cabinet plan 2"}},
        {"command": "sketch.line", "params": {"points": [[200, 1000], [700, 1000]]}},
        {"command": "sketch.dimension", "params": {"entities": ["l1"], "value": "500 mm"}},
        {"command": "sketch.finish", "params": {}},
        plugin(approval, "cabinet", {"name": "Cabinet", "place": "line", "line": line,
                                     "height_line": line, "depth_line": deep, "width": 600,
                                     "shelves": 0, "doors": 0}),
        select("Cabinet Top"),
        plugin(approval, "cabinet", {"name": "B", "match": "selected", "place": "right",
                                     "shelves": 0, "doors": 0}),
        MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}},
        {"command": "parameters.change", "params": {"name": "Cabinet_plan_2_l1", "expression": "600 mm"}},
        plugin(approval, "rebuild", {}),
        MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": False}}])
    params = {p["name"]: p.get("expression") for p in results[12]["params"]}
    # the group's parameters keep the line's expressions, not the numbers they had: the depth
    # first, so this case fails on the depth's own reason and not on the height's
    assert params["Run_Cabinet_depth"] == "Cabinet_plan_2_l1", params["Run_Cabinet_depth"]
    assert params["Run_Cabinet_height"] == "Cabinet_plan_l1", params["Run_Cabinet_height"]
    box = boxes(results[11])
    assert box["Cabinet Side L"][4] - box["Cabinet Side L"][1] == 500, box["Cabinet Side L"]
    assert box["B Side L"][4] - box["B Side L"][1] == 500, box["B Side L"]
    # the depth line moved: both deepen
    box = boxes(results[15])
    assert box["Cabinet Side L"][4] - box["Cabinet Side L"][1] == 600, box["Cabinet Side L"]
    assert box["B Side L"][4] - box["B Side L"][1] == 600, box["B Side L"]
