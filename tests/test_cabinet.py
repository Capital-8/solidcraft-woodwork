"""The box cabinet: carcass, shelf pins, dividers, and following its parameters."""
from helpers import *


def change(name, expression):
    return {"command": "parameters.change", "params": {"name": name, "expression": expression}}


def test_carcass_pins_and_doors(approval):
    cabinet = {"width": 800, "height": 900, "depth": 400, "shelves": 2, "plinth": 100,
               "shelf_pins": True, "doors": 2}
    results = designed(approval, NONE, [plugin(approval, "cabinet", cabinet),
                   {"command": "inspect.measure", "params": {}},
                   plugin(approval, "cutlist")],
                  "--save", str(ROOT / "dist" / "cabinet.sc"))
    measure, cutlist = results[1], results[2]
    # the plugin's own result may be wrapped by plugin.run
    cutlist = cutlist.get("result", cutlist)
    bodies = {b["name"]: b for b in boards(measure)}
    # 2 sides, bottom, top, 2 shelves, plinth, back, 2 doors
    assert len(bodies) == 10, sorted(bodies)
    side = bodies["Cabinet Side L"]
    # clear height 764: pin rows 2..21 of the 32 mm grid, front and rear
    # and of the hinge plate's 4 screw holes on the pins' line, the 1 that is not a pin hole
    # (822, over the top row; 182, 214 and 790 are pin holes)
    assert side["face_types"]["cylinder"] == 40 + 1, side["face_types"]
    # one pattern copies both sides' pins
    assert bodies["Cabinet Side R"]["face_types"]["cylinder"] == 40 + 1, bodies["Cabinet Side R"]["face_types"]
    assert bodies["Cabinet Door L"]["face_types"]["cylinder"] == 2
    # centred on the origin, standing on Z = 0
    assert [round(v, 6) for v in side["bbox"]["min"]] == [-400, -200, 0], side["bbox"]
    assert [round(v, 6) for v in side["bbox"]["max"]] == [-382, 200, 900], side["bbox"]
    # the groove took material out of the side: 9 deep, 6 wide
    assert side["volume_mm3"] < 18 * 400 * 900 - 9 * 6 * 700, side["volume_mm3"]
    assert cutlist["boards"] == 10, cutlist
    assert cutlist["hardware"] == [{"item": "Hinge, cup", "qty": 4},
                                   {"item": "Shelf pin, 5 mm", "qty": 8}], cutlist["hardware"]



def test_dividers_and_a_resize(approval):
    # Dividers: 3 compartments of 2 shelves, pin holes through the dividers.
    wide = {"width": 1200, "dividers": 2, "shelves": 2, "shelf_pins": True}
    results = designed(approval, NONE, [plugin(approval, "cabinet", wide), {"command": "inspect.measure", "params": {}}],
                  "--save", str(ROOT / "dist" / "dividers.sc"))
    bodies = {b["name"]: b for b in results[1]["bodies"]}
    assert len(bodies) == 4 + 2 + 6 + 1, sorted(bodies)
    shelf = bodies["Cabinet Shelf 2.1"]["bbox"]
    assert round(shelf["max"][0] - shelf["min"][0], 6) == 376, shelf
    # clear height 684: pin rows 2..19, front and rear
    assert bodies["Cabinet Divider 1"]["face_types"]["cylinder"] == 36
    assert bodies["Cabinet Divider 2"]["face_types"]["cylinder"] == 36
    assert bodies["Cabinet Side L"]["face_types"]["cylinder"] == 36

    # Resize through the parameters: the whole cabinet follows.
    resize = {"changes": {"Cabinet_width": "1500 mm", "Cabinet_height": "1000 mm"}}
    results = cli([{"command": "parameters.change", "params": resize},
                   {"command": "inspect.measure", "params": {}}],
                  "--in", str(ROOT / "dist" / "dividers.sc"))
    bodies = {b["name"]: b for b in results[1]["bodies"]}
    shelf = bodies["Cabinet Shelf 2.1"]["bbox"]
    assert round(shelf["max"][0] - shelf["min"][0], 6) == 476, shelf
    side = bodies["Cabinet Side R"]
    assert [round(v, 6) for v in side["bbox"]["max"]] == [750, 280, 1000], side["bbox"]
    # clear height 964: pin rows 2..28
    assert side["face_types"]["cylinder"] == 54, side["face_types"]


def test_the_copy_of_a_component_one_works_in_stays_active(approval):
    # A room that stands in the design twice, the second copy active: the cabinet is made in
    # the room, and afterwards that copy is still the active one, not the first.
    tree = {"command": "component.list", "params": {"compact": True}}
    results = cli([{"command": "component.create", "params": {"name": "Room", "grounded": False}},
                   {"command": "occurrence.copy", "params": {"component": "Room", "translate": [5000, 0, 0]}},
                   tree])
    copy = results[1]["occurrence"]
    assert copy != results[0]["occurrence"], results[:2]
    activate = {"command": "component.activate", "params": {"component": "Room", "occurrence": copy, "path": [copy]}}
    results = cli([{"command": "component.create", "params": {"name": "Room", "grounded": False}},
                   {"command": "occurrence.copy", "params": {"component": "Room", "translate": [5000, 0, 0]}},
                   activate, tree, plugin(approval, "cabinet", {"name": "A"}), tree])
    assert results[3]["active_path"] == [copy], results[3]["active_path"]
    assert results[5]["active_path"] == [copy], results[5]["active_path"]
    assert results[5]["active"] == results[3]["active"]


def test_plinth_setback(approval):
    # A on a board 80 back, B notched 80 deep beside it, C in inches notched 3 in deep and D on
    # a board 3 in back; then an Edit that brings A's board to 30.
    results = designed(approval, NONE, [plugin(approval, "cabinet", {"name": "A", "plinth": 100, "plinth_setback": 80}),
                   select("A Side R"),
                   plugin(approval, "cabinet", {"name": "B", "plinth": 100, "plinth_type": "notch",
                                                "plinth_setback": 80, "place": "right"}),
                   select("B Side R"),
                   plugin(approval, "cabinet", {"name": "C", "thickness": 19.05, "plinth": 4 * 25.4, "plinth_type": "notch",
                                                "plinth_setback": 3 * 25.4, "place": "right"}),
                   select("C Side R"),
                   plugin(approval, "cabinet", {"name": "D", "thickness": 19.05, "plinth": 4 * 25.4, "plinth_setback": 3 * 25.4,
                                                "place": "right"}),
                   MEASURE,
                   select("A Side L"),
                   plugin(approval, "edit", {"plinth_setback": 30}),
                   MEASURE])
    box, measure = boxes(results[7]), results[7]
    front = box["A Side L"][1]
    assert box["A Plinth"][1] == front + 80, (box["A Plinth"], front)
    assert volume(measure, "A Side L") - volume(measure, "B Side L") == 18 * 80 * 100
    inch = 25.4
    notch = volume(measure, "D Side L") - volume(measure, "C Side L")
    assert abs(notch - 0.75 * 3 * 4 * inch ** 3) < 2, notch
    assert abs(box["D Plinth"][1] - box["D Side L"][1] - 3 * inch) < 1e-3, box["D Plinth"]
    box = boxes(results[10])
    assert box["A Plinth"][1] == box["A Side L"][1] + 30, (box["A Plinth"], box["A Side L"])


def test_casters(approval):
    # A on casters (1000 wide: six) with an end panel on its left, B beside it on a board; the
    # cut list.
    results = designed(approval, NONE, [plugin(approval, "cabinet", {"name": "A", "width": 1000, "plinth": 100, "plinth_type": "casters"}),
                   select("A Side L"), plugin(approval, "panel", {"kind": "end"}),
                   select("A Side R"),
                   plugin(approval, "cabinet", {"name": "B", "width": 1000, "plinth": 100, "place": "right"}),
                   MEASURE,
                   plugin(approval, "cutlist")],
                  "--save", str(ROOT / "dist" / "casters.sc"))
    box, measure = boxes(results[5]), results[5]
    casters = sorted(n for n in box if n.startswith("A Caster "))
    assert casters == [f"A Caster {n}" for n in range(1, 7)] and "A Plinth" not in box, sorted(box)
    # floor to the bottom panel: an 80 mm plate under it, clear of the side, its 75 mm wheel under it
    x0 = box["A Side L"][0]
    assert box["A Caster 1"] == [x0 + 28, -270, 0, x0 + 108, -190, 100], box["A Caster 1"]
    assert box["A Caster 3"] == [x0 + 892, -270, 0, x0 + 972, -190, 100], box["A Caster 3"]
    assert box["A Bottom"][2] == 100 and box["A Side L"][2] == 100, box["A Side L"]
    # four 4 mm pilot holes a caster, 8 mm deep in the 18 mm bottom
    assert cylinders(measure, "A Bottom") == 24, cylinders(measure, "A Bottom")
    drop = volume(measure, "B Bottom") - volume(measure, "A Bottom")
    assert abs(drop - 24 * 3.14159 * 2 * 2 * 8) < 60, drop
    # it rolls: the end panel stops at the carcass's bottom
    assert box["A End panel L"][2] == 100 and box["A End panel L"][5] == 720, box["A End panel L"]
    # the cut list: casters are hardware, not boards
    cutlist = results[6]["result"]
    assert {"item": "Caster, locking", "qty": 6} in cutlist["hardware"], cutlist["hardware"]
    assert "Caster" not in str(cutlist["parts"]), cutlist["parts"]


def test_plinth_types(approval):
    # A on a set-back board, B with notched sides beside it, C on legs (1000 wide: six) beside
    # that; the cut list, a drawing of B, and an Edit that puts A on legs.
    results = designed(approval, NONE, [plugin(approval, "cabinet", {"name": "A", "plinth": 100}),
                   select("A Side R"),
                   plugin(approval, "cabinet", {"name": "B", "plinth": 100, "plinth_type": "notch", "place": "right"}),
                   select("B Side R"),
                   plugin(approval, "cabinet", {"name": "C", "width": 1000, "plinth": 100, "plinth_type": "legs", "place": "right"}),
                   select("C Side R"),
                   plugin(approval, "cabinet", {"name": "D", "place": "right"}),
                   MEASURE,
                   plugin(approval, "cutlist"),
                   select("B Side L"),
                   plugin(approval, "drawing", {"scope": "selected"}),
                   select("A Side L"),
                   plugin(approval, "edit", {"plinth_type": "legs"}),
                   MEASURE],
                  "--save", str(ROOT / "dist" / "plinth.sc"))
    box, measure = boxes(results[7]), results[7]
    volume_of = lambda name: volume(measure, name)
    # B: no board, the same sides less a 50 x 100 toe kick each, the bottom on top of it
    assert "B Plinth" not in box and "A Plinth" in box, sorted(box)
    assert box["B Side L"][1:3] == box["A Side L"][1:3] and box["B Side L"][5] == 720, box["B Side L"]
    assert volume_of("A Side L") - volume_of("B Side L") == 18 * 50 * 100, (volume_of("A Side L"), volume_of("B Side L"))
    assert box["B Bottom"][2] == 100, box["B Bottom"]
    # C: no board, six 40 mm legs 100 high, the carcass on them; D beside it on the floor
    legs = sorted(n for n in box if n.startswith("C Leg "))
    assert legs == [f"C Leg {n}" for n in range(1, 7)] and "C Plinth" not in box, sorted(box)
    x0 = box["C Side L"][0]
    assert box["C Leg 1"] == [x0 + 30, -250, 0, x0 + 70, -210, 100], box["C Leg 1"]
    assert box["C Side L"][2] == 100 and box["C Side L"][5] == 720 and box["C Bottom"][2] == 100, box["C Side L"]
    assert box["D Side L"][2] == 0, box["D Side L"]
    # the cut list: a notched side's size is its bounding box, noted; legs are hardware
    cutlist = results[8]["result"]
    row = next(p for p in cutlist["parts"] if "B Side L" in p["parts"])
    assert row["note"] and (row["length"], row["width"]) == (720, 560) and "C Leg 1" not in str(cutlist["parts"]), row
    assert "(notched" in cutlist["csv"], cutlist["csv"]
    assert {"item": "Adjustable leg", "qty": 6} in cutlist["hardware"], cutlist["hardware"]
    assert not any("Leg" in p["part"] for layout in cutlist["layouts"] for p in layout["parts"])
    # the drawing of B is made: its dimensions are on corners a notched side has
    assert results[10]["result"]["sheets"] == ["B"], results[10]
    # Edit: A on four legs now, its board gone, where it stood
    box = boxes(results[13])
    assert sorted(n for n in box if n.startswith("A Leg ")) == [f"A Leg {n}" for n in range(1, 5)], sorted(box)
    assert "A Plinth" not in box and box["A Side L"][2] == 100 and box["A Side L"][0] == boxes(results[7])["A Side L"][0], box["A Side L"]


def test_the_recessed_box_plinth_reaches_the_rear_edge(approval):
    # #440: four boards 100 high, 50 back from the front; the sides run to the rear board's
    # outside face (the cabinet's rear edge), the rear board between them; an Edit onto it
    results = designed(approval, NONE, [plugin(approval, "cabinet", {"name": "A", "plinth": 100, "plinth_type": "box"}),
                   MEASURE,
                   select("A Side L"),
                   plugin(approval, "cutlist"),
                   plugin(approval, "cabinet", {"name": "B", "plinth": 100, "place": "right"}),
                   select("B Side L"),
                   plugin(approval, "edit", {"plinth_type": "box"}),
                   MEASURE])
    box = boxes(results[1])
    names = [f"A Plinth {side}" for side in ("front", "left", "right", "rear")]
    assert all(n in box for n in names) and "A Plinth" not in box, sorted(box)
    rear, left, right, front = (box[n] for n in (names[3], names[1], names[2], names[0]))
    assert left[4] == right[4] == rear[4] == box["A Side L"][4], (left, rear)  # the rear edge
    assert left[3] - left[0] == 18 and rear[4] - rear[1] == 18, (left, rear)
    assert front[1] == box["A Side L"][1] + 50 and front[3] - front[0] == 600, front
    assert left[5] == 100 and box["A Side L"][2] == 100 and box["A Bottom"][2] == 100, box["A Side L"]
    # the cut list: four boards, the front at its bounding box
    parts = str(results[3]["result"]["parts"])
    assert all(n in parts for n in names), parts
    rows = {n: next(p for p in results[3]["result"]["parts"] if n in p["parts"]) for n in names}
    size = lambda n: sorted((rows[n]["length"], rows[n]["width"]))
    assert size(names[0]) == [100, 600] and size(names[3]) == [100, 564], {n: size(n) for n in names}
    assert size(names[1]) == size(names[2]) == [100, 510], {n: size(n) for n in names}
    assert all(rows[n]["thickness"] == 18 for n in names), rows
    # every joinery method builds it
    for method in ("dowels", "biscuit", "finger", "dado", "pocket", "none"):
        designed(approval, {"joints": method}, [plugin(approval, "cabinet", {"plinth": 100, "plinth_type": "box"})])
    # Edit board -> box: the single board is gone, four stand there
    box = boxes(results[7])
    assert "B Plinth" not in box and all(f"B Plinth {s}" in box for s in ("front", "left", "right", "rear")), sorted(box)


def test_the_plinth_board_is_joined_to_the_sides(approval):
    # #402: biscuit joinery with dominos holds the toekick too: one slot in the middle of its
    # height at each end, half in the side and half in the board.
    results = designed(approval, {"joints": "biscuit", "biscuit": "domino"}, [
        plugin(approval, "cabinet", {"name": "A", "plinth": 100}),
        MEASURE,
        {"command": "document.inspect", "params": {"bodies": False, "timeline": True}},
        plugin(approval, "cutlist")])
    box = boxes(results[1])
    # the board is where it was, its ends inside the sides' inner faces
    assert box["A Plinth"][0] == box["A Side L"][0] + 18, box["A Plinth"]
    # 564 x 18 x 100 less a 15 x 5 x 21 slot at each end
    assert volume(results[1], "A Plinth") == 564 * 18 * 100 - 2 * 15 * 5 * 21, volume(results[1], "A Plinth")
    names = [f["name"] for f in results[2]["timeline"]]
    for side in "LR":
        assert f"A joint Side {side} Plinth biscuit" in names, names
    # 3 a carcass joint (to the bottom and the top) and one at each end of the plinth
    listed = {h["item"]: h["qty"] for h in results[3]["result"]["hardware"]}
    assert listed["Domino, 5 x 30 mm"] == 14, listed


def test_doors_on_fifteen_millimetre_panels(approval):
    # #460: 13 mm hinge cups in 15 mm doors leave a 2 mm skin; the cups are in the doors
    results = designed(approval, NONE, [plugin(approval, "cabinet", {"thickness": 15, "doors": 2}), MEASURE])
    measure = results[1]
    assert cylinders(measure, "Cabinet Door L") >= 2 and cylinders(measure, "Cabinet Door R") >= 2, boxes(measure)
    door = boxes(measure)["Cabinet Door L"]
    assert round(door[4] - door[1]) == 15, door


def test_back_in_a_rabbet(approval):
    # #288: the back (6 mm) in a rabbet 9 mm deep along the rear edge of the sides and bottom
    # (and top), flush with their rear edges; with top rails it runs up to the sides' tops
    results = designed(approval, {"back": "rabbet", **NONE}, [
        plugin(approval, "cabinet", {"name": "A", "top": "full", "shelves": 0}),
        plugin(approval, "cabinet", {"name": "B", "top": "rails", "shelves": 0, "place": "origin"}),
        MEASURE])
    box = boxes(results[2])
    for name, top in (("A", 711), ("B", 720)):
        back, side = box[f"{name} Back"], box[f"{name} Side L"]
        assert back[4] == side[4] and round(back[4] - back[1]) == 6, (back, side)
        assert round(back[3] - back[0]) == 582 and round(back[2]) == 9 and round(back[5]) == top, back
    # each side loses 9 x 6 mm along its height, less the 9 mm the rails leave at the top
    assert abs(volume(results[2], "A Side L") - (720 * 560 * 18 - 9 * 6 * 702)) < 1, volume(results[2], "A Side L")
    assert abs(volume(results[2], "B Side L") - (720 * 560 * 18 - 9 * 6 * 711)) < 1, volume(results[2], "B Side L")


def test_wall_mounts(approval):
    # A on a French cleat, B on a hanging rail without a back, C on a steel rail, D none; the cut
    # list, Joinery and a drawing of A, and E matched to D on a cleat.
    results = designed(approval, NONE, [plugin(approval, "cabinet", {"name": "A", "wall_mount": "cleat"}),
                   select("A Side R"),
                   plugin(approval, "cabinet", {"name": "B", "wall_mount": "rail", "back": "none", "place": "right"}),
                   select("B Side R"),
                   plugin(approval, "cabinet", {"name": "C", "wall_mount": "steel", "back": "overlay", "place": "right"}),
                   select("C Side R"),
                   plugin(approval, "cabinet", {"name": "D", "place": "right"}),
                   MEASURE,
                   plugin(approval, "cutlist"),
                   select("A Side L"),
                   plugin(approval, "edit", {"joints": "confirmat"}),
                   select("A Side L"),
                   plugin(approval, "drawing", {"scope": "selected"}),
                   MEASURE,
                   select("D Side R"),
                   plugin(approval, "cabinet", {"name": "E", "wall_mount": "cleat", "match": "selected", "place": "right"}),
                   MEASURE],
                  "--save", str(ROOT / "dist" / "wall_mount.sc"))
    box, measure = boxes(results[7]), results[7]
    x0, y1 = box["A Side L"][0], box["A Side L"][4]
    # A: the cleat between the sides under the top, its rear face on theirs, bevelled under
    # its front; the wall cleat nested under it, bevelled on top at the wall
    assert box["A Cleat"] == [x0 + 18, y1 - 18, 612, x0 + 582, y1, 702], box["A Cleat"]
    assert box["A Wall cleat"] == [x0 + 18, y1 - 18, 540, x0 + 582, y1, 630], box["A Wall cleat"]
    bevelled = 564 * (18 * 90 - 18 * 18 / 2)
    for cleat in ("A Cleat", "A Wall cleat"):
        assert abs(volume(measure, cleat) - bevelled) < 1, volume(measure, cleat)
    # the cabinet's cleat is lower at the wall, the wall's higher in front: their centres of mass
    mass = {b["name"]: b["center_of_mass"] for b in measure["bodies"]}
    # (each loses a corner: the cabinet's its front bottom, the wall's its rear top)
    assert mass["A Cleat"][1] > y1 - 9 and mass["A Cleat"][2] > 657, mass["A Cleat"]
    assert mass["A Wall cleat"][1] < y1 - 9 and mass["A Wall cleat"][2] < 585, mass["A Wall cleat"]
    # the back in front of the cleat, the shelf in front of the back
    assert box["A Back"][4] == y1 - 18 and box["A Shelf 1"][4] == y1 - 24, (box["A Back"], box["A Shelf 1"])
    # B: a 90 mm hanging rail as thick as the panels, the shelf in front of it
    yb = box["B Side L"][4]
    assert box["B Hanging rail"][1:3] == [yb - 18, 612] and box["B Hanging rail"][4:] == [yb, 702], box["B Hanging rail"]
    assert box["B Shelf 1"][4] == yb - 18, box["B Shelf 1"]
    # C: nothing modelled; D as ever, its back 12 mm from the rear
    assert not [n for n in box if n.startswith(("C ", "D ")) and ("leat" in n or "rail" in n)], sorted(box)
    assert box["D Back"][4] == box["D Side L"][4] - 12, box["D Back"]
    # the cut list: the cleats and the rail are boards; C's steel rail and hangers are bought
    cutlist = results[8]["result"]
    sizes = {name: (p["length"], p["width"], p["thickness"]) for p in cutlist["parts"] for name in p["parts"]}
    assert sizes["A Cleat"] == sizes["A Wall cleat"] == (564, 90, 18), sizes["A Cleat"]
    assert sizes["B Hanging rail"] == (564, 90, 18), sizes["B Hanging rail"]
    assert {"item": "Steel wall rail, 600 mm", "qty": 1} in cutlist["hardware"], cutlist["hardware"]
    assert {"item": "Cabinet hanger", "qty": 2} in cutlist["hardware"], cutlist["hardware"]
    # Joinery drills A's corners and leaves the cleats as they were
    after = results[13]
    assert cylinders(after, "A Bottom") > 0 and cylinders(after, "A Cleat") == 0, after
    assert abs(volume(after, "A Cleat") - bevelled) < 1
    # the drawing of A is made
    assert results[12]["result"]["sheets"] == ["A"], results[12]
    # E, matched to D, hangs on its cleat
    box = boxes(results[16])
    assert box["E Cleat"][5] == box["E Side L"][5] - 18, box["E Cleat"]


def test_wall_mount_edit(approval):
    # A on a steel rail, then a cleat, then none; a parameter change moves the cleats.
    results = cli([plugin(approval, "cabinet", {"name": "A", "wall_mount": "steel"}),
                   select("A Side L"),
                   plugin(approval, "edit", {"wall_mount": "cleat"}),
                   MEASURE,
                   plugin(approval, "cutlist"),
                   {"command": "parameters.change", "params": {"name": "A_cleat_height", "expression": "100 mm"}},
                   MEASURE,
                   select("A Side L"),
                   plugin(approval, "edit", {"shelves": 2}),
                   MEASURE,
                   select("A Side L"),
                   plugin(approval, "edit", {"wall_mount": "none"}),
                   MEASURE,
                   plugin(approval, "cutlist")])
    box = boxes(results[3])
    y1 = box["A Side L"][4]
    assert box["A Cleat"][4:] == [y1, 702] and box["A Back"][4] == y1 - 18, (box["A Cleat"], box["A Back"])
    # steel's parameter went to 0: no rail bought for a cabinet on a cleat
    hardware = str(results[4]["result"]["hardware"])
    assert "Steel" not in hardware and "hanger" not in hardware, hardware
    # the cleats follow their parameter, also with the bevel
    box = boxes(results[6])
    assert box["A Cleat"][2] == 602 and box["A Wall cleat"][2] == 702 - 200 + 18, (box["A Cleat"], box["A Wall cleat"])
    # Keep keeps it, at the changed height
    box = boxes(results[9])
    assert box["A Cleat"][2] == 602 and "A Shelf 2" in box, box["A Cleat"]
    # none: the cleats gone, the back 12 mm from the rear again
    box = boxes(results[12])
    assert "A Cleat" not in box and "A Wall cleat" not in box, sorted(box)
    assert box["A Back"][4] == y1 - 12, box["A Back"]
    assert "Steel" not in str(results[13]["result"]["hardware"])


def test_fields_that_cannot_combine_are_hidden_and_not_used(approval):
    # Drawers take no dividers: with drawers the dialog hides Dividers, and the app leaves a
    # hidden field out of the run, so A has drawers and no divider. B is matched to A: its
    # height, depth, thickness and plinth come from A and are hidden, and so is Sizing (by the
    # drawers' inside), which a matched cabinet cannot take: it is sized from its width.
    results = cli([plugin(approval, "cabinet", {"name": "A", "drawers": 2, "dividers": 1, "height": 800}),
                   select("A Side R"),
                   plugin(approval, "cabinet", {"name": "B", "drawers": 1, "sizing": "drawer", "height": 500,
                                                "match": "selected", "place": "right"}),
                   MEASURE])
    box = boxes(results[3])
    assert "A Drawer 2 Front" in box and not [n for n in box if "Divider" in n], sorted(box)
    assert box["B Side L"][5] == 800 and round(box["B Side R"][3] - box["B Side L"][0]) == 600, box["B Side L"]


def test_shelves_on_pilaster_strips(approval):
    # #264: Shelf support Pilaster strips: no pin holes; a 16 x 5 mm dado at the front and back
    # of each side over the shelves' height, a strip in each flush with the side's inner face,
    # and four clips under each shelf. The cut list buys the strips by length and the clips.
    results = designed(approval, NONE, [plugin(approval, "cabinet", {"shelves": 2, "shelf_pins": True, "shelf_support": "strips"}),
                                        MEASURE, plugin(approval, "cutlist"),
                                        plugin(approval, "cabinet", {"name": "Plain", "shelves": 2, "place": "origin"}), MEASURE])
    measure = results[1]
    assert cylinders(measure, "Cabinet Side L") == 0
    every = boxes(measure, models=True)
    strips = {n: b for n, b in every.items() if n.startswith("Cabinet Side L pilaster ")}
    assert len(strips) == 2, sorted(every)
    for box in strips.values():
        assert (round(box[0], 3), round(box[3], 3), round(box[4] - box[1], 3)) == (-287, -282, 16), box
    clips = [n for n in every if " clip" in n]
    assert len(clips) == 8, clips
    # the side lost the two dados
    length = round(next(iter(strips.values()))[5] - next(iter(strips.values()))[2])
    lost = volume(results[4], "Plain Side L") - volume(measure, "Cabinet Side L")
    assert lost == 2 * 16 * 5 * length, (lost, length)
    hardware = {h["item"]: h["qty"] for h in results[2]["result"]["hardware"]}
    assert hardware["Shelf clip"] == 8 and hardware[f"Shelf pilaster strip, {length} mm"] == 4, hardware
    assert "Shelf pin, 5 mm" not in hardware, hardware


def test_the_runner_pitch_puts_the_drawers_on_a_grid(approval):
    # #259: Woodwork settings Runner pitch 64 with Dado runners. A 706 mm cabinet is 11 pitches
    # of 64 and the reveal, so its fronts are 254, 254 and 190 mm high at z 2, 258 and 514, and
    # 11 grooves run up each side, the first at 27, 8 mm high: one cut and one pattern a side.
    # Edit to 2 drawers keeps the pitch and all 11 grooves, splitting them 6 and 5 (382 and 318
    # mm, the bottom one larger). The cut list notes the grooved sides and counts no slides.
    timeline = {"command": "document.inspect", "params": {"bodies": False, "timeline": True}}
    results = designed(approval, {"slide_type": "wood", "runner_pitch": 64}, [
        plugin(approval, "cabinet", {"drawers": 3, "height": 706, "plinth": "no"}),
        MEASURE, timeline, faces("Cabinet Side L"), plugin(approval, "cutlist"),
        select("Cabinet Side L"), plugin(approval, "edit", {"drawers": 2}), MEASURE, timeline])
    fronts = [boxes(results[1])[f"Cabinet Drawer {i} Front"] for i in (1, 2, 3)]
    assert [round(f[5] - f[2], 3) for f in fronts] == [254, 254, 190], fronts
    assert [round(f[2], 3) for f in fronts] == [2, 258, 514], fronts
    # the pattern's copies are the grooves the side loses: 11 of them, 8 mm high, from 20 mm
    # behind the front to the back's groove (#261), and on behind it out through the side's
    # back edge (268 to 280), so the drawers go in from the back
    floors = [f for f in results[3]["faces"] if abs(f["centroid"][0] + 288) < 0.01]
    grooves = [f for f in floors if f["centroid"][1] < 262]
    assert len([f for f in floors if abs(f["centroid"][1] - 274) < 0.01]) == 11, [f["centroid"] for f in floors]
    assert len(grooves) == 11, [f["centroid"] for f in grooves]
    assert [round(f["centroid"][2] - 4, 3) for f in sorted(grooves, key=lambda f: f["centroid"][2])] == [27 + 64 * i for i in range(11)]
    assert all(abs(f["area"] - 8 * (542 - 20)) < 0.01 for f in grooves), [f["area"] for f in grooves]
    names = [f["name"] for f in results[2]["timeline"]]
    assert "Cabinet Side L runners" in names and "Cabinet Side R runners" in names, names
    listed = results[4]["result"]
    assert not [h for h in listed["hardware"] if "slide" in h["item"].lower()], listed["hardware"]
    notes = [p.get("note", "") for p in listed["parts"] if "Cabinet Side L" in p["parts"]]
    assert notes and "grooved for the drawer runners" in notes[0], listed["parts"]
    # Edit to 2 drawers: the same 11 pitches, the fronts 6 and 5 of them from the bottom
    edited = [boxes(results[7])[f"Cabinet Drawer {i} Front"] for i in (1, 2)]
    assert [round(f[2], 3) for f in edited] == [2, 386], edited
    assert [round(f[5] - f[2], 3) for f in edited] == [382, 318], edited
    after = [f["name"] for f in results[8]["timeline"]]
    assert "Cabinet Side L runners" in after and "Cabinet Side R runners" in after, after


def test_a_runner_pitch_cabinet_off_the_grid_keeps_the_remainder_at_the_top(approval):
    # #259: 720 mm is 11 pitches of 64 and 14 mm over: built, not refused, the 11 grooves from
    # the bottom and the top drawer taking the 14 (190 + 14); an Edit to 740 too (34 over).
    results = designed(approval, {"slide_type": "wood", "runner_pitch": 64}, [
        plugin(approval, "cabinet", {"drawers": 3, "height": 720, "plinth": "no"}), MEASURE,
        select("Cabinet Side L"), plugin(approval, "edit", {"height": 740}), MEASURE])
    tops = [boxes(results[i])["Cabinet Drawer 3 Front"] for i in (1, 4)]
    assert [round(t[5] - t[2], 3) for t in tops] == [204, 224], tops
    assert [round(t[5], 3) for t in tops] == [718, 738], tops

def test_a_drawer_free_rebuild_turns_the_runner_pitch_off(approval):
    # #259: a grid cabinet rebuilt with doors only makes no drawer boxes, and its pitch
    # parameter goes to 0 with them: Edit reads the design's parameters, so the drawers added
    # again are not put back on the old pitch, which would refuse a height that is off it.
    inspect = {"command": "document.inspect", "params": {"bodies": False, "timeline": False}}
    results = designed(approval, {"slide_type": "wood", "runner_pitch": 64}, [
        plugin(approval, "cabinet", {"drawers": 3, "height": 706, "plinth": "no"}), inspect,
        select("Cabinet Side L"), plugin(approval, "edit", {"doors": 2, "drawers": 0}), inspect,
        select("Cabinet Side L"), plugin(approval, "edit", {"height": 720}),
        select("Cabinet Side L"), plugin(approval, "edit", {"doors": 0, "drawers": 3}), MEASURE])

    def pitch(result):
        return next(p["value"] for p in result["params"] if p["name"] == "Cabinet_runner_pitch")

    assert pitch(results[1]) == 64
    assert pitch(results[4]) == 0, results[4]["params"]
    # the drawers are back, off the grid: three fronts sharing the 720 mm, not 254 mm pitches
    fronts = {n: b for n, b in boxes(results[-1]).items() if "Drawer" in n and "Front" in n}
    assert len(fronts) == 3, sorted(fronts)
    assert [round(fronts[f"Cabinet Drawer {i} Front"][2], 3) for i in (1, 3)] == [2, 480.667], fronts
    assert round(fronts["Cabinet Drawer 3 Front"][5], 3) == 718, fronts


def test_a_doors_only_cabinet_edited_to_drawers_is_off_the_grid(approval):
    # #259: the grid comes with the cabinet's own build, or with Apply settings — not with Edit.
    # A cabinet made with doors has no pitch parameter, so the drawers added in Edit are off the
    # grid, as they are on one whose pitch was turned off (its parameter reads 0).
    results = designed(approval, {"slide_type": "wood", "runner_pitch": 64}, [
        plugin(approval, "cabinet", {"doors": 1, "height": 706, "plinth": "no"}),
        select("Cabinet Side L"), plugin(approval, "edit", {"doors": 0, "drawers": 3}), MEASURE])
    bodies = boxes(results[-1])
    assert not [n for n in bodies if n.endswith(" runners")], sorted(bodies)
    assert len([n for n in bodies if "Drawer" in n and "Front" in n]) == 3, sorted(bodies)
    # off the grid: three alike in 706 mm (232.667), not the grid's 254, 254 and 190
    heights = [round(bodies[f"Cabinet Drawer {i} Front"][5] - bodies[f"Cabinet Drawer {i} Front"][2], 3) for i in (1, 2, 3)]
    assert all(abs(h - 232.667) < 0.01 for h in heights), heights


def test_the_runner_pitch_refuses_a_pitch_under_32_mm(approval):
    # #259: 1 to 31 mm has no room for a groove and a box at once. The field's name comes first,
    # as the bounds' messages have it, so the dialog's hint lands on Runner pitch.
    error = refused([plugin(approval, "settings", {"slide_type": "wood", "runner_pitch": 20})])
    assert "`runner_pitch` must be 0 (off) or 32 mm or more" in error, error


def test_an_inch_design_starts_at_round_inches(approval):
    # #408: a cabinet, a panel and a worktop given no sizes in a design set to inches: 24 x 22 x
    # 28 1/2 in of 3/4 in boards, and every parameter a clean number of inches. A run takes mm
    # whatever the design's units, and a refusal gives inches.
    def run(entry, **params):
        return {"command": "plugin.run", "params": {
            "path": str(PKG), "approval": approval, "entry": entry, "params": params}}
    inches = {"command": "document.units", "params": {"units": "in"}}
    results = cli([inches, run("cabinet", mode="new", name="K", doors=1), MEASURE,
                   {"command": "parameters.list", "params": {}},
                   select("K Side R"), run("panel", kind="filler", side="right"),
                   select("K Side L"), run("worktop"), MEASURE,
                   {"command": "select.clear", "params": {}},
                   run("cabinet", mode="new", name="L", shape="L-shaped"), MEASURE])
    box = boxes(results[2])
    size = [max(b[i + 3] for b in box.values()) - min(b[i] for b in box.values()) for i in (0, 2)]
    assert [round(v, 2) for v in size] == [609.6, 723.9], size
    side = box["K Side L"]
    assert round(side[3] - side[0], 3) == 19.05 and round(side[4] - side[1], 2) == 558.8, side
    listed = results[3].get("result", results[3])["parameters"]
    made = {p["name"]: p["expression"] for p in listed if p["name"].startswith("K_")}
    assert (made["K_width"], made["K_depth"], made["K_height"], made["K_thickness"]) == ("24 in", "22 in", "28.5 in", "0.75 in"), made
    for name, expression in made.items():
        value = re.fullmatch(r"([\d.]+) in", expression)
        assert not value or len(value[1].partition(".")[2]) <= 5, (name, expression)
    box = boxes(results[8])
    assert round(box["K Filler R"][3] - box["K Filler R"][0], 1) == 50.8, box["K Filler R"]
    top = box["Worktop"]
    assert round(top[5] - top[2], 2) == 38.1, top
    corner = boxes(results[11])
    wide = max(b[3] for n, b in corner.items() if n.startswith("L ")) - min(b[0] for n, b in corner.items() if n.startswith("L "))
    assert round(wide, 1) == 914.4, wide
    error = refused([inches, run("cabinet", mode="new", drawers=2, drawer_height=50)])
    assert "at least 4 1/8 in" in error and " mm" not in error, error


def test_a_blind_corner_cabinet(approval):
    # 1200 wide, 560 deep, blind on the left (#461). Auto: 560 + 75 = 635 from the left end to the
    # doors. The panel is in the door's plane, 18 thick and the 2 reveal off the carcass's front at
    # -280, and ends there; the stile behind the gap is shared, half under each.
    blind = {"width": 1200, "blind": "left", "doors": 1, "handles": "knob"}
    results = cli([plugin(approval, "cabinet", blind), MEASURE, drive("Cabinet Door hinge", 90), MEASURE,
                   drive("Cabinet Door hinge", 0),
                   select("Cabinet Top"), plugin(approval, "edit", {"blind": "both", "blind_width": 400, "doors": 2, "width": 1500}), MEASURE,
                   change("Cabinet_blind_width", "450 mm"), MEASURE,
                   plugin(approval, "cutlist")],
                  "--save", str(ROOT / "dist" / "blind.sc"))
    box = boxes(results[1])
    assert box["Cabinet Blind panel L"][:2] + box["Cabinet Blind panel L"][3:5] == [-600, -300, 35, -282], box
    assert box["Cabinet Blind stile L"][:2] + box["Cabinet Blind stile L"][3:5] == [27, -280, 45, -220], box
    assert (box["Cabinet Door"][0], box["Cabinet Door"][3]) == (37, 598), box["Cabinet Door"]
    # the shelf runs the whole inside, behind the stile
    assert (box["Cabinet Shelf 1"][0], box["Cabinet Shelf 1"][1], box["Cabinet Shelf 1"][3]) == (-582, -218, 582), box
    # the hinge plates are screwed to the stile: 2 hinges, 2 holes each
    assert cylinders(results[1], "Cabinet Blind stile L") >= 4
    # open, the door stands out of the blind part
    opened = boxes(results[3])["Cabinet Door"]
    assert (opened[0], opened[3]) == (37, 55), opened
    # Edit: both ends, 400 each. 700 left for a pair, then 600 when the parameter changes
    for step, start in ((7, -350), (9, -300)):
        box = boxes(results[step])
        assert (box["Cabinet Door L"][0], box["Cabinet Door R"][3]) == (start + 2, -start - 2), box
        assert (box["Cabinet Blind panel L"][3], box["Cabinet Blind panel R"][0]) == (start, -start), box
        assert (box["Cabinet Blind stile L"][3], box["Cabinet Blind stile R"][0]) == (start + 10, -start - 10), box
    csv = results[10]["result"]["csv"]
    assert "Cabinet Blind panel L, Cabinet Blind panel R" in csv, csv


def test_a_blind_corner_cabinet_with_every_joint(approval):
    # Each inside joint cuts its boards (a cut that misses would warn), overlay and inset, with top
    # rails and movable shelves too
    for joint in ("dowels", "confirmat", "cam", "pocket", "biscuit", "dado"):
        for extra in ({"fronts": "overlay", "top": "rails"}, {"fronts": "inset", "top": "full", "shelf_pins": True}):
            params = {"width": 1300, "blind": "right", "doors": 1, "door_hinge": "right", **extra}
            made = designed(approval, {"joints_inner": joint, "biscuit": "10"}, [plugin(approval, "cabinet", params), MEASURE,
                            {"command": "document.inspect", "params": {"bodies": False, "timeline": True}}])
            assert not [f["name"] for f in made[2]["timeline"] if f["warning"]], (joint, extra)
            box = boxes(made[1])
            stile, door = box["Cabinet Blind stile R"], box["Cabinet Door"]
            assert (stile[0], stile[3]) == ((5, 23) if extra["fronts"] == "overlay" else (-3, 15)), (joint, box)
            assert door[3] == (13 if extra["fronts"] == "overlay" else -5), (joint, door)


def test_a_door_hinged_on_the_blind_panel(approval):
    # Blind corner hinges (#461): no stile, the plates' screws in the panel's back. Auto: the panel
    # ends 635 from the left end, at 35, flush with the door, which starts at 37.
    blind = {"width": 1200, "blind": "left", "doors": 1, "blind_hinge": "panel"}
    results = cli([plugin(approval, "cabinet", blind), MEASURE, drive("Cabinet Door hinge", 95), MEASURE,
                   drive("Cabinet Door hinge", 0),
                   change("Cabinet_reveal", "3 mm"), MEASURE,
                   {"command": "document.inspect", "params": {"bodies": False, "timeline": True}},
                   plugin(approval, "cutlist"),
                   select("Cabinet Top"), plugin(approval, "edit", {"blind": "left", "doors": 1, "blind_hinge": "stile"}), MEASURE],
                  "--save", str(ROOT / "dist" / "blind-panel.sc"))
    box = boxes(results[1])
    assert "Cabinet Blind stile L" not in box, box
    assert (box["Cabinet Blind panel L"][0], box["Cabinet Blind panel L"][3]) == (-600, 35), box
    assert cylinders(results[1], "Cabinet Blind panel L") == 4
    assert box["Cabinet Door"][0] == 37, box
    # another reveal moves the door, not the panel's end
    box = boxes(results[6])
    assert (box["Cabinet Blind panel L"][3], box["Cabinet Door"][0]) == (35, 38), box
    names = {f["name"]: f["warning"] for f in results[7]["timeline"]}
    assert not any(names.values()), names
    assert all(f"Cabinet Blind panel L hinge plate {n}.{k}" in names for n in (1, 2) for k in (1, 2)), names
    assert "Hinge, cup, blind corner" in str(results[8]), results[8]
    # Edit puts the upright back
    box = boxes(results[11])
    assert (box["Cabinet Blind stile L"][0], box["Cabinet Blind stile L"][3]) == (27.5, 45.5), box
    # fastened and grooved in, overlay and inset, on the right
    for joint in ("confirmat", "dado"):
        for fronts in ("overlay", "inset"):
            params = {**blind, "width": 1300, "blind": "right", "door_hinge": "right", "fronts": fronts}
            made = designed(approval, {"joints_inner": joint}, [plugin(approval, "cabinet", params), MEASURE,
                            {"command": "document.inspect", "params": {"bodies": False, "timeline": True}}])
            assert not [f["name"] for f in made[2]["timeline"] if f["warning"]], (joint, fronts)
            panel, door = (boxes(made[1])[f"Cabinet {part}"] for part in ("Blind panel R", "Door"))
            assert (panel[0], door[3]) == ((15, 13) if fronts == "overlay" else (-3, -5)), (joint, panel, door)


def test_open_shelves_over_drawers_with_no_doors(approval):
    # #460: two drawers and no doors fill the front (Shelves starts at 0 then); Edit to Shelves 2
    # with the drawers at the bottom: two 150 mm fronts from the floor, the rail over them and two
    # shelves above it, no door or hinge; Apply settings keeps it so
    results = cli([setting(approval, NONE),
                   plugin(approval, "cabinet", {"name": "A", "drawers": 2, "height": 720}), MEASURE,
                   select("A Side L"), plugin(approval, "edit", {"doors": 0, "drawers": 2, "shelves": 2, "drawers_at": "bottom"}), MEASURE,
                   plugin(approval, "rebuild", {}), MEASURE])
    box = boxes(results[2])
    assert box["A Drawer 2 Front"][5] == 718 and "A Shelf 1" not in box and "A Rail" not in box, sorted(box)
    for i in (5, 7):
        box = boxes(results[i])
        assert [box[f"A Drawer {n} Front"][2:6:3] for n in (1, 2)] == [[2, 152], [154, 304]], (i, sorted(box))
        assert "A Rail" in box and "A Shelf 2" in box, (i, sorted(box))
        assert box["A Shelf 1"][2] > box["A Rail"][5], (box["A Shelf 1"], box["A Rail"])
        assert not any("Door" in n or "hinge" in n for n in box), sorted(box)


def test_real_hinge_links_fold_as_the_door_opens(approval):
    # #504: with Real hinge each hinge's two links turn on the side at G and follow the door's
    # pin D: at 110 degrees each link's D end is within 0.05 mm of the door's pin, traced; the
    # arm stays. Rebuilt with Simple: no links.
    cabinet = plugin(approval, "cabinet", {"doors": 1, "width": 600, "height": 720, "place": "origin"})
    ends, gaps, (_, shut, _, opened) = links_follow(approval, cabinet, "Cabinet Door")
    # the door's front hinge-side edge (-298, -300); pins G and D off it (worked example)
    pins = {((-264, -294), (-283, -293)), ((-267.5, -284), (-285, -284.5))}
    assert len(ends) == 4, ends
    assert {(tuple(round(v, 2) for v in g), tuple(round(v, 2) for v in d)) for _, g, d, _, _ in ends} == pins, ends
    assert max(gaps) < 0.05, gaps
    arms = lambda m: sorted(str(b["bbox"]) for b in m["bodies"] if " arm (" in b["name"])  # noqa: E731
    assert arms(shut) == arms(opened) and len(arms(shut)) == 2, (arms(shut), arms(opened))
    results = designed(approval, {**NONE, "hinge_motion": "real"}, [
        cabinet, setting(approval, {"hinge_motion": "simple"}), plugin(approval, "rebuild", {}), MEASURE])
    assert not link_ends(results[-1], results[-1]) and boards(results[-1])
