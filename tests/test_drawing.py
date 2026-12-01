"""Drawing: a sheet per cabinet in the drawing Woodwork, with views, sizes, boards and its title."""
from pathlib import Path

from helpers import *


def step(command, **params):
    return {"command": command, "params": params}


def read(saved, *extra):
    """The drawing Woodwork of a saved design: its id, drawing.inspect's reply, and the replies
    to `extra` steps (given the sheets, they answer with steps of their own)."""
    listed = cli([step("drawing.list")], "--in", str(saved))[0]["drawings"]
    assert [d["name"] for d in listed] == ["Woodwork"], listed
    opened = step("drawing.open", drawing=listed[0]["id"])
    drawing = cli([opened], "--in", str(saved))[0]
    steps = [s for make in extra for s in make(drawing)]
    return drawing, cli([opened, *steps], "--in", str(saved))[1:]


def test_drawing_of_one_cabinet(approval):
    saved = ROOT / "dist" / "drawing.sc"
    cabinet = plugin(approval, "cabinet", {"doors": 2, "back": "overlay", "plinth": 100, "handles": "pull"})
    results = cli([cabinet, select("Cabinet Top"), plugin(approval, "drawing", {"scope": "selected"})],
                  "--save", str(saved))
    boards = [b.removeprefix("Cabinet ") for b in results[0]["result"]["bodies"]]
    assert results[2]["result"] == {"drawing": "Woodwork", "sheets": ["Cabinet"], "remaining": [],
                                    "message": "Drew 1 sheet"}, results[2]

    def views(drawing):
        sheet = drawing["sheets"][0]
        ids = [v["id"] for v in sheet["views"]]
        dims = [d for v in sheet["views"] for d in v["dimensions"]]
        return ([step("drawing.view.inspect", view=v) for v in ids] +
                [step("drawing.dimension.inspect", dimension=d) for d in dims] +
                [step("drawing.note.inspect", note=n) for n in sheet["notes"]])

    def export(drawing):
        return [step("drawing.export", sheet="Cabinet", format="png", path=str(ROOT / "dist" / "drawing.png"), dpi=100)]

    drawing, replies = read(saved, views, export)
    [sheet] = drawing["sheets"]
    assert sheet["name"] == "Cabinet" and sheet["size_mm"] == [420.0, 297.0], sheet["name"]
    cells = {c["name"]: c.get("text") for c in sheet["title_block_cells"]}
    assert cells["title"] == "Cabinet", cells
    # No cell weighs the cabinet: that made each open of the drawing take 0.6 s a sheet.
    assert "mass" not in cells and "material" not in cells, cells
    # Front, right and iso views of the cabinet, at one scale, its doors closed.
    kinds = sorted((v["kind"], v.get("side") or "") for v in sheet["views"])
    assert kinds == [("base", ""), ("base", ""), ("projected", "right")], kinds
    inspected = replies[:3]
    assert len({str(v["direction"]) for v in inspected}) == 3, [v["direction"] for v in inspected]
    # Front and right at 1:8 (1:10 before 1:8 was offered), the iso view at its own scale right
    # of them, between the board list and the title block, so it uses that space.
    assert [v["settings"]["scale"]["value"] for v in inspected] == ["1:8", "1:8", "1:8"], [v["settings"]["scale"] for v in inspected]
    iso = next(v for v in inspected if v["direction"]["named"].startswith("iso"))
    assert iso["boundary_mm"]["min"][0] > 230 and iso["boundary_mm"]["min"][1] > 60, iso["boundary_mm"]
    assert all(v["boundary_mm"]["max"][0] < 225 for v in inspected if v is not iso), [v["boundary_mm"] for v in inspected]
    assert all(v["settings"]["pose"] != "designed" for v in inspected), [v["settings"]["pose"] for v in inspected]
    # Width, height and depth, the overlaid back included.
    values = sorted(round(d["value"], 3) for d in replies[3:6])
    assert values == [560, 600, 720], values
    assert all(d["status"] == "ok" for d in replies[3:6])
    # The board list: a note per column, every board in it.
    notes = {n["text"].splitlines()[0]: n["text"] for n in replies[6:-1]}
    assert sorted(notes) == ["L x W x T", "Material", "Part", "Qty"], notes
    parts = " ".join(notes["Part"].splitlines())
    assert all(board in parts for board in boards), (boards, parts)
    assert "720 x 554 x 18" in notes["L x W x T"], notes  # the sides, in front of the back
    assert replies[-1]["views"] and all(v["status"] == "drawn" for v in replies[-1]["views"])
    shots = os.environ.get("WOODWORK_SHOTS")  # a folder to collect the picture in, if set
    if shots and Path(shots).is_dir():
        shutil.copy(ROOT / "dist" / "drawing.png", Path(shots) / "shop-drawings-cabinet.png")


def test_drawing_of_every_cabinet_twice(approval):
    saved = ROOT / "dist" / "drawings.sc"
    every = plugin(approval, "drawing", {"scope": "all"})
    results = cli([plugin(approval, "cabinet", {}), select("Cabinet Side R"),
                   plugin(approval, "cabinet", {"place": "auto", "width": 400, "drawers": 2, "shelves": 0}),
                   every, every, select("Cabinet Side L"), plugin(approval, "edit", {"shelves": 2}), every],
                  "--save", str(saved))
    assert results[3]["result"]["sheets"] == ["Cabinet", "Cabinet 2"], results[3]
    # Drawn again unchanged: both sheets are up to date and kept.
    assert results[4]["result"] == {"drawing": "Woodwork", "sheets": [], "remaining": [],
                                    "message": "All sheets were up to date"}, results[4]
    # After an Edit only that cabinet's sheet is drawn again, and replaced, not added.
    assert results[7]["result"]["sheets"] == ["Cabinet"] and results[7]["result"]["remaining"] == [], results[7]
    drawing, _ = read(saved)
    assert sorted(s["name"] for s in drawing["sheets"]) == ["Cabinet", "Cabinet 2"], drawing["sheets"]
    # The second cabinet's sizes, in its own sheet.
    second = next(s for s in drawing["sheets"] if s["name"] == "Cabinet 2")
    dims = [d for v in second["views"] for d in v["dimensions"]]
    _, replies = read(saved, lambda _: [step("drawing.dimension.inspect", dimension=d) for d in dims])
    assert sorted(round(d["value"]) for d in replies) == [400, 560, 720], replies


def test_drawing_in_mm_in_an_inch_design(approval):
    saved = ROOT / "dist" / "drawing-in.sc"
    cabinet = plugin(approval, "cabinet", {"units": "in", "width": 24, "height": 30, "depth": 22})
    draw = plugin(approval, "drawing", {"scope": "all"})
    cli([step("document.units", units="in"), cabinet, draw], "--save", str(saved))
    # Set to inches by hand, then drawn again: back in mm.
    listed = cli([step("drawing.list")], "--in", str(saved))[0]["drawings"]
    cli([step("drawing.open", drawing=listed[0]["id"]), step("drawing.set", units="in"), step("drawing.close"), draw],
        "--in", str(saved), "--save", str(saved))

    def dims(drawing):
        sheet = drawing["sheets"][0]
        return [step("drawing.dimension.inspect", dimension=d) for v in sheet["views"] for d in v["dimensions"]]

    drawing, replies = read(saved, dims)
    assert drawing["units"] == {"fixed": {"unit": "mm"}}, drawing["units"]
    texts = sorted(d["text"] for d in replies)
    assert texts == ["559", "610", "762"], texts  # 22, 24 and 30 in, as whole mm


def test_drawing_of_appliance_cabinets(approval):
    # A tall cabinet and one on rails right of it: a sheet for each cabinet.
    saved = ROOT / "dist" / "drawing-kinds.sc"
    results = cli([plugin(approval, "cabinet", {"name": "O", "height": 2100, "doors": 1}),
                   select("O Side R"), plugin(approval, "cabinet", {"name": "S", "top": "rails", "doors": 2, "place": "auto"}),
                   plugin(approval, "drawing", {"scope": "all"})], "--save", str(saved))
    assert results[3]["result"]["sheets"] == ["O", "S"], results[3]
    drawing, _ = read(saved)
    sheets = {s["name"]: s for s in drawing["sheets"]}
    dims = [d for v in sheets["S"]["views"] for d in v["dimensions"]]
    notes = sheets["S"]["notes"] + sheets["O"]["notes"]
    _, replies = read(saved, lambda _: [step("drawing.dimension.inspect", dimension=d) for d in dims] +
                      [step("drawing.note.inspect", note=n) for n in notes])
    # 600 x 720, 560 deep, measured on the sides
    assert sorted(round(d["value"]) for d in replies[:3]) == [560, 600, 720], replies[:3]
    assert all(d["status"] == "ok" for d in replies[:3])
    parts = " ".join(n["text"] for n in replies[3:])
    assert all(b in parts for b in ("Rail front", "Rail back", "Shelf 1")), parts


def test_drawing_of_a_right_corner_looks_into_its_open_corner(approval):
    # An L for a right corner is open at the front left: its iso view looks from there (it was
    # drawn from the front right, the L's back, and looked like a box with a notch).
    saved = ROOT / "dist" / "drawing-corner.sc"
    corner = plugin(approval, "corner", {"width": 900, "return": 900, "corner": "right", "shelves": 1})
    cli([corner, plugin(approval, "drawing", {"scope": "all"})], "--save", str(saved))

    def views(drawing):
        return [step("drawing.view.inspect", view=v["id"]) for v in drawing["sheets"][0]["views"]]

    _, replies = read(saved, views)
    named = sorted(v["direction"]["named"] for v in replies)
    assert named == ["front", "iso_front_left", "right"], named
    scales = {v["direction"]["named"]: v["settings"]["scale"]["value"] for v in replies}
    assert scales == {"front": "1:15", "right": "1:15", "iso_front_left": "1:8"}, scales  # 1:20 before


def test_drawing_of_an_inset_cabinet_with_an_end_panel(approval):
    # Inset fronts: the end panel is flush with the carcass, so Side L's corners are the panel's
    # too. The dimensions go to the panel's outer corners: 600 + 18 wide over all.
    saved = ROOT / "dist" / "drawing-panel.sc"
    cli([plugin(approval, "cabinet", {"doors": 1, "fronts": "inset"}),
         select("Cabinet Side L"), plugin(approval, "panel", {"kind": "end"}),
         plugin(approval, "drawing", {"scope": "all"})], "--save", str(saved))
    drawing, _ = read(saved)
    dims = [d for v in drawing["sheets"][0]["views"] for d in v["dimensions"]]
    _, replies = read(saved, lambda _: [step("drawing.dimension.inspect", dimension=d) for d in dims])
    assert sorted(round(d["value"]) for d in replies) == [560, 618, 720], replies


def test_drawing_of_an_inset_cabinet_with_a_filler(approval):
    # Inset fronts: the filler's front board is flush with the carcass and starts at Side R's
    # front corner. The dimensions go to the filler's outer corners: 600 + 50 wide over all.
    saved = ROOT / "dist" / "drawing-filler.sc"
    cli([plugin(approval, "cabinet", {"doors": 1, "fronts": "inset"}),
         select("Cabinet Side R"), plugin(approval, "panel", {"kind": "filler", "width": 50}),
         plugin(approval, "drawing", {"scope": "all"})], "--save", str(saved))
    drawing, _ = read(saved)
    dims = [d for v in drawing["sheets"][0]["views"] for d in v["dimensions"]]
    _, replies = read(saved, lambda _: [step("drawing.dimension.inspect", dimension=d) for d in dims])
    assert sorted(round(d["value"]) for d in replies) == [560, 650, 720], replies
