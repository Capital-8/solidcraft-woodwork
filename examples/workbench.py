"""Build the mobile workbench with the plugin: examples/workbench.sc and examples/workbench-cutlist.csv.

    python build.py              # first: builds the plugin into dist/
    python examples/workbench.py [out.sc]

The bench from the YouTube video: a mobile workbench with a bay for a jobsite table saw at one
end. The saw stands on the bay, 330 mm from its feet to its table, so the bay's top is at
910 - 330 = 580 and the saw's table is level with the worktop at 910. The saw itself is not in
the design (its model is the manufacturer's).

- Two sketches carry the sizes: "Bench" on the side plane (1400 along the floor, 910 up) and
  "Saw" on the front plane (1120 across, centred on the origin, 580 up). Change a dimension and
  the cabinets on it follow
- Woodwork settings for the whole bench: birch plywood, overlaid backs, inset fronts, finger
  grooves on the doors, drawers with a bottom tab, an integrated front, finger joints and
  wooden runners, dowels, no plinth
- Saw bay: along the Saw sketch's front line, its width from the line and its height from the
  line going up; a full top for the saw, a divider under it and two doors
- Along the Bench sketch's floor line, back to back: four drawers at the saw end, an open
  shelf facing the other way (Faces Flip); then a cupboard and two deep drawers, each placed
  against one of those and matched to its size (Match selected)
- Worktop: one top over the four bench cabinets (Island or bench), 20 mm over the sides and the
  far end, none at the saw end, with dog holes in a zone
- Base: one timber frame under all five cabinets, on six locking casters; Keep overall height,
  so the cabinets get shorter and the worktop stays at 910
- Cut list: written out as CSV
"""
import sys
from pathlib import Path

HERE = Path(__file__).parent
sys.path.insert(0, str(HERE.parent))
import build

OUT = Path(sys.argv[1] if len(sys.argv) > 1 else HERE / "workbench.sc").resolve()
H, SAW, L, W = 910, 330, 1400, 1120  # bench top, the saw from its feet to its table, run length, bench width
SETTINGS = {"back": "overlay", "fronts": "inset", "door_handles": "groove", "handles": "tab", "drawer_joints": "finger",
            "drawer_front": "integrated", "slide_type": "wood", "joints": "dowels", "joints_inner": "dowels", "plinth": 0}
DIALOG = {"mode": "auto", "top": "auto", "plinth": "yes"}  # Cabinet's dialog defaults (build.plugin's are the tests')
BENCH = ["Drawers Bottom", "Cupboard Bottom", "Open Bottom", "Deep drawers Bottom"]


def step(command, **params):
    return {"command": command, "params": params}


def sketch(name, plane, points, *extra):
    """A sketch of two lines, l1 level and l2 upright, both dimensioned."""
    return [step("sketch.create", plane=plane, name=name), step("sketch.line", points=points),
            step("sketch.constraint.horizontal", line="l1"), step("sketch.constraint.vertical", line="l2"), *extra,
            step("sketch.dimension", entities=["l1"], value=f"{abs(points[1][0] - points[0][0]):g} mm"),
            step("sketch.dimension", entities=["l2"], value=f"{abs(points[2][1]):g} mm"), step("sketch.finish")]


def line(sketch_name, curve):
    return [{"type": "external_sketch_curve", "sketch": sketch_name, "id": curve}]


def side(body):
    return [{"type": "face", "body": body, "index": 0}]


def cabinet(**params):
    return build.plugin(approval, "cabinet", {**DIALOG, **params})


approval = build.cli([step("plugin.inspect", path=str(build.PKG))])[0]["approval"]
ON_BENCH = {"place": "line", "line": line("Bench", "l1"), "height_line": line("Bench", "l2")}
steps = [build.plugin(approval, "settings", SETTINGS),
         *sketch("Bench", "YZ", [[0, 0], [L, 0], [L, H]]),
         # on XZ a sketch's y is world -Z, so the line up is drawn to -580
         *sketch("Saw", "XZ", [[-W / 2, 0], [W / 2, 0], [W / 2, -(H - SAW)]],
                 step("sketch.constraint.midpoint", point="origin", line="l1")),
         cabinet(name="Saw bay", place="line", line=line("Saw", "l1"), width_from_line=True,
                 height_line=line("Saw", "l2"), depth=660, doors=2, dividers=1, shelves=0, top="full"),
         cabinet(name="Drawers", **ON_BENCH, start_at="right", width=600, drawers=4, shelves=0),
         cabinet(name="Open", **ON_BENCH, faces="flip", width=800),
         cabinet(name="Cupboard", place="left", selection=side("Drawers Side L"), match="selected", width=800, doors=1),
         cabinet(name="Deep drawers", place="right", selection=side("Open Side R"), match="selected", width=600,
                 drawers=2, shelves=0),
         step("select.set", items=[{"type": "body", "name": b} for b in BENCH]),
         build.plugin(approval, "worktop", {"layout": "island", "front_overhang": 20, "back_overhang": 20,
                                            "left_overhang": 20, "right_overhang": 0, "dog_holes": "zone"}),
         step("select.set", items=[{"type": "body", "name": b} for b in [*BENCH, "Saw bay Bottom"]]),
         build.plugin(approval, "base", {"keep_height": "yes", "frame_material": "timber"}),
         step("select.clear"),
         build.plugin(approval, "cutlist")]
cutlist = build.cli(steps, "--save", str(OUT))[-1]["result"]

OUT.with_name(OUT.stem + "-cutlist.csv").write_text(cutlist["csv"], encoding="utf-8", newline="\n")
for sheet in cutlist["sheets"]:
    print(f"{sheet['sheets']} sheets of {sheet['thickness']:g} mm {sheet['material']} ({sheet['area_m2']} m2, {sheet['yield_pct']} % yield)")
for part in cutlist["worktops"]:
    print(f"worktop, bought to length: {part['part']} ({part['length']:g} x {part['width']:g} x {part['thickness']:g} mm)")
for item in cutlist["hardware"]:
    print(item["qty"], "x", item["item"])
print(cutlist["boards"], "boards ->", OUT)
