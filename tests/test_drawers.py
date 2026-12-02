"""Drawers: a cabinet's drawers changed one at a time, each its own height and kind (#393)."""
from helpers import *


def drawers(approval, pick, **params):
    """Drawers with a board picked: `action` on that drawer, or on top with a cabinet's board."""
    return (select(pick), plugin(approval, "drawers", params))


def fronts(box):
    return [box[f"Cabinet Drawer {n} Front"][2:6:3] for n in range(1, 9) if f"Cabinet Drawer {n} Front" in box]


def test_drawers_on_top_above_below_change_and_remove(approval):
    # A 600 x 720 cabinet on dado runners: 240 and 140 on top (the cabinet picked), 140 above
    # drawer 2, a 160 sled below drawer 2 (the two 140s move up 162 mm), drawer 3 removed (the
    # one above moves down), the sled changed to a 180 box drawer in place. Apply settings keeps
    # the stack.
    run = lambda pick, **p: drawers(approval, pick, **p)
    results = cli([setting(approval, {"slide_type": "wood"}),
                   plugin(approval, "cabinet", {"shelves": 0}),
                   *run("Cabinet Side L", action="top", front=240), *run("Cabinet Side L", action="top", front=140),
                   *run("Cabinet Drawer 2 Front", action="above", front=140),
                   *run("Cabinet Drawer 2 Left", action="below", front=160, kind="sled"), MEASURE,
                   *run("Cabinet Drawer 3 Front", action="remove"), MEASURE,
                   *run("Cabinet Drawer 2 Bottom", action="change", front=180, kind="box"), MEASURE,
                   plugin(approval, "rebuild", {"selection": [{"type": "body", "name": "Cabinet Side L"}]}), MEASURE])
    message = results[9]["result"]["message"]
    assert message == "Drawers from the bottom: 240 box, 160 sled, 140 box, 140 box; 30 mm open above.", message
    box = boxes(results[10])
    assert fronts(box) == [[2, 242], [244, 404], [406, 546], [548, 688]], fronts(box)
    # the sled: no box, its 18 mm bottom across into the grooves (13 mm in from the outside),
    # its edges rabbeted from below to a 6 mm tongue 6 mm wide, in a 9 mm dado in the front
    assert "Cabinet Drawer 2 Left" not in box and "Cabinet Drawer 1 Left" in box, sorted(box)
    bottom = box["Cabinet Drawer 2 Bottom"]
    assert [bottom[0], bottom[2], bottom[3], bottom[5]] == [-287, 270, 287, 288], bottom
    deep = bottom[4] - bottom[1]
    assert abs(volume(results[10], "Cabinet Drawer 2 Bottom") - deep * (574 * 18 - 2 * 6 * 12)) < 1, deep
    assert abs(volume(results[10], "Cabinet Drawer 2 Front") - (596 * 18 * 160 - 574 * 9 * 18)) < 1
    assert bottom[1] == box["Cabinet Drawer 2 Front"][1] + 9, (bottom, box["Cabinet Drawer 2 Front"])
    # drawer 3 removed: the top 140 down where it was, and no fourth drawer
    assert fronts(boxes(results[13])) == [[2, 242], [244, 404], [406, 546]], fronts(boxes(results[13]))
    # the sled a 180 box drawer: the 140 above it 20 mm higher, a box behind it now
    box = boxes(results[16])
    assert fronts(box) == [[2, 242], [244, 424], [426, 566]] and "Cabinet Drawer 2 Left" in box, fronts(box)
    assert fronts(boxes(results[18])) == fronts(box), fronts(boxes(results[18]))


def test_drawers_on_metal_slides_and_on_a_cabinet_made_with_drawers(approval):
    # On metal slides a box drawer gets its slides and a sled is refused. A cabinet made with
    # Drawers 3 builds as before, from the stack its fields give; Drawers works on it.
    run = lambda pick, **p: drawers(approval, pick, **p)
    results = cli([plugin(approval, "cabinet", {"shelves": 0}), *run("Cabinet Side L", action="top", front=240), MEASURE])
    assert cylinders(results[3], "Cabinet Drawer 1 Left") == 2, cylinders(results[3], "Cabinet Drawer 1 Left")
    why = refused([plugin(approval, "cabinet", {"shelves": 0}), *run("Cabinet Side L", action="top", front=160, kind="sled")])
    assert "a sled has no sides for slides" in why, why
    three = cli([plugin(approval, "cabinet", {"drawers": 3}), MEASURE,
                 *run("Cabinet Drawer 2 Front", action="change", front=140), MEASURE])
    box = boxes(three[1])
    assert fronts(box) == [[2, 239.333], [241.333, 478.667], [480.667, 718]], fronts(box)
    assert len([n for n in box if " Drawer " in n]) == 3 * 6, sorted(box)
    assert fronts(boxes(three[4])) == [[2, 239.333], [241.333, 381.333], [383.333, 620.667]], fronts(boxes(three[4]))
    why = refused([plugin(approval, "cabinet", {"drawers": 3}), *run("Cabinet Side L", action="top", front=140)])
    assert "Front height: 140 mm doesn't fit; 0 mm is left" in why, why
