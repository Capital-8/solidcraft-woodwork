"""Top Rails (#282): two rails instead of a top, otherwise a standard cabinet."""
from helpers import *


def test_rails_instead_of_a_top(approval):
    # 600 x 720 x 560, a grooved back (12 mm from the rear, 6 thick: the shelves' depth ends at
    # y = 280 - 18 = 262). No top: a front rail flush at the front, a back rail in front of the
    # back, 100 deep, their top faces at 720. Two doors that turn; confirmat screws into the
    # rails, chosen by Edit. An Edit adds a shelf, as on any cabinet.
    results = designed(approval, NONE, [plugin(approval, "cabinet", {"name": "S", "top": "rails", "doors": 2, "shelves": 0}), MEASURE,
                   select("S Side L"), plugin(approval, "edit", {"joints": "confirmat"}), drive("S Door L hinge", 90),
                   MEASURE, plugin(approval, "cutlist"), select("S Side L"), plugin(approval, "edit", {"doors": 1, "shelves": 1}), MEASURE,
                   {"command": "component.metadata", "params": {"component": "S"}}],
                  "--save", str(ROOT / "dist" / "rails.sc"))
    box = boxes(results[1])
    assert "S Top" not in box, sorted(box)
    assert box["S Rail front"] == [-282, -280, 702, 282, -180, 720], box["S Rail front"]
    assert box["S Rail back"] == [-282, 162, 702, 282, 262, 720], box["S Rail back"]
    assert box["S Door L"][5] == 718, box["S Door L"]
    assert boxes(results[5])["S Door L"][1] < -500  # turned out on its hinge
    # 3 screws a joint at the bottom, one in each rail
    assert cylinders(results[5], "S Rail front") == 2 and cylinders(results[5], "S Rail back") == 2
    assert cylinders(results[5], "S Bottom") == 6
    # the cut list counts the rails' screws too: 2 x 3 into the bottom, 2 x 2 into the rails
    hardware = {h["item"]: h["qty"] for h in results[6]["result"]["hardware"]}
    assert hardware["Confirmat screw, 7 x 50 mm"] == 6 + 4, hardware
    # Edit keeps the rails, drills them again, and the shelf comes as on any cabinet
    box = boxes(results[9])
    assert "S Top" not in box and "S Door" in box and "S Shelf 1" in box, sorted(box)
    assert cylinders(results[9], "S Rail back") == 2
    assert results[10]["metadata"]["io.github.tomasdjo.woodwork"]["params"]["top"] == "rails"


def test_drawer_inside_on_rails(approval):
    # #282: drawers sized by their inside, on rails, get the same boxes as under a top: 500 x 450
    # inside each. Top Auto: rails on a floor cabinet, a top on one with a wall mount.
    sized = {"drawers": 3, "sizing": "drawer", "drawer_width": 500, "drawer_depth": 450, "place": "origin"}
    results = designed(approval, NONE, [plugin(approval, "cabinet", {**sized, "name": "R", "top": "rails"}),
                   plugin(approval, "cabinet", {**sized, "name": "F", "top": "full"}),
                   plugin(approval, "cabinet", {"name": "A", "top": "auto", "place": "origin"}),
                   plugin(approval, "cabinet", {"name": "W", "top": "auto", "wall_mount": "cleat", "back": "groove",
                                                "place": "origin"}), MEASURE])
    box = boxes(results[4])
    assert "R Top" not in box and "R Rail front" in box and "F Top" in box, sorted(box)
    for part in ("Drawer 1 Left", "Drawer 1 Right", "Drawer 1 Box back", "Drawer 3 Front", "Side R"):
        assert box[f"R {part}"] == box[f"F {part}"], part
    left, right, back = box["R Drawer 1 Left"], box["R Drawer 1 Right"], box["R Drawer 1 Box back"]
    assert round(right[0] - left[3], 3) == 500 and round(back[1] - left[1], 3) == 450 + 12, (left, right, back)
    assert "A Top" not in box and "A Rail back" in box and "W Top" in box, sorted(box)
