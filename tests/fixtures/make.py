"""Make the design the plugin's test cases run on: tests/fixtures/cabinets.sc.

    python build.py                  # first: builds the plugin into dist/
    python tests/fixtures/make.py

Two cabinets side by side, touching: the cases for Material, Panel, Base, Bolts, Worktop,
Cut list, Drawing and Apply settings run on them. The app gives a design its own ids, so the
file is not the same one twice: what the cases check is the cabinets' names and sizes.

The file is a design, not a case: SolidCraft's plugin test reads the cases in the package's
tests folder, and a design saved there as a `.json` is read as a case. So it is a `.sc` here
and in the package.
"""
import sys
from pathlib import Path

HERE = Path(__file__).parent
sys.path.insert(0, str(HERE.parent.parent))
import build  # noqa: E402

OUT = HERE / "cabinets.sc"
# No joinery: the cases are about the entries, not about the holes a joint leaves.
JOINERY = {"joints": "none", "joints_inner": "none"}
# A plain box: no plinth, no shelf, a full top, so every board of it is a board.
CABINET = {"width": 600, "height": 720, "depth": 560, "shelves": 0, "plinth": 0, "top": "full"}


def step(command, **params):
    return {"command": command, "params": params}


approval = build.cli([step("plugin.inspect", path=str(build.PKG))])[0]["approval"]
steps = [build.plugin(approval, "settings", JOINERY)]
steps += [build.plugin(approval, "cabinet", {**CABINET, "name": "Cabinet"})]
# The second one against the first one's right side: they touch, as Base and Bolts need.
steps += [step("select.set", items=[{"type": "body", "name": "Cabinet Side R"}]),
          build.plugin(approval, "cabinet", {**CABINET, "name": "Cabinet 2"})]
results = build.cli(steps)
made = results[-1]["result"]
assert made["placed"] == "right of Cabinet", made
build.cli(steps, "--save", str(OUT))
print(f"{OUT}: {made['name']} and {made['placed']}")
