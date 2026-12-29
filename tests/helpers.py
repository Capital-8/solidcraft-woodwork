"""Shared by the end-to-end tests: steps for a CLI script, and readers for its results."""
import contextlib
import json
import os
import re
import shutil
import subprocess
import tempfile
import threading
from pathlib import Path

from build import LOCAL, PKG, ROOT, cli, entry_step, env, flat, is_settings, parts, plugin  # noqa: F401 (the tests use them through `import *`)

MEASURE = {"command": "inspect.measure", "params": {}}
# The tests with a profile share dist/profile and the folders they empty: one at a time.
PROFILE = threading.Lock()


@contextlib.contextmanager
def own_profile(*folders):
    """A SolidCraft profile of its own in dist/, so installing leaves the user's alone. Empties
    `folders` too. Yields the install step for the built package, folder grants to add. Only this
    thread's solidcraft-cli runs see the profile: those through `cli`, or given `env=env()`."""
    with PROFILE:
        profile = ROOT / "dist" / "profile"
        for path in (profile, *folders):
            shutil.rmtree(path, ignore_errors=True)
            path.mkdir(parents=True)
        keys = ("LOCALAPPDATA", "APPDATA", "XDG_DATA_HOME", "XDG_CONFIG_HOME")
        LOCAL.env = os.environ | {key: str(profile) for key in keys}
        version = json.loads((PKG / "plugin.json").read_text(encoding="utf-8"))["version"]
        install = {"command": "plugin.install", "params": {
            "path": str(ROOT / "dist" / f"woodwork-{version}.zip"), "replace": True,
            "approve": {"command_groups": [], "folders": []}}}
        try:
            yield install
        finally:
            del LOCAL.env


@contextlib.contextmanager
def own_settings():
    """An empty user-settings folder of this test's own (`SOLIDCRAFT_SETTINGS_DIR`), so the boards
    and hardware it saves (user-storage@0.1, #416) are seen by no other test. Only this thread's
    solidcraft-cli runs through `cli` see it."""
    with tempfile.TemporaryDirectory(dir=ROOT / "dist") as folder:
        LOCAL.env = os.environ | {"SOLIDCRAFT_SETTINGS_DIR": folder}
        try:
            yield Path(folder)
        finally:
            del LOCAL.env


def designed(approval, settings, script, *extra):
    """`cli` with Woodwork settings run first (the joinery and hardware of new cabinets are design
    wide, no Cabinet field). The results of Settings, this one and any `setting` in the script,
    are left out, so the indices are those of the other steps."""
    script = [setting(approval, settings), *script]
    results = cli(script, *extra)
    return [r for step, r in zip(script, results) if not is_settings(step)]


def setting(approval, settings):
    return plugin(approval, "settings", settings)


NONE = {"joints": "none", "joints_inner": "none"}  # the quickest cabinets


def select(name):
    return {"command": "select.set", "params": {"items": [{"type": "body", "name": name}]}}


def pick(*names):
    return {"command": "select.set", "params": {"items": [{"type": "body", "name": n} for n in names]}}


def drive(joint, value):
    return {"command": "joint.drive", "params": {"joint": joint, "value": value}}


def model(name):
    """A hardware model (`HW hinge`, ...: definitions and copies) or a joint's fastener
    (`... fastener`, its pattern's copies `... fastener (2)`), as `hardware::is_model`."""
    return name.startswith("HW ") or re.sub(r" \(\d+\)$", "", name).endswith(" fastener")


def boards(measure):
    """The bodies of a measure through the CLI but the models, which the plugin's own measures
    leave out."""
    return [b for b in measure["bodies"] if not model(b["name"])]


def boxes(measure, models=False):
    """Each body's box: x0, y0, z0, x1, y1, z1 in mm; the hardware models' too with `models`."""
    bodies = measure["bodies"] if models else boards(measure)
    return {b["name"]: [round(v, 3) for v in b["bbox"]["min"] + b["bbox"]["max"]] for b in bodies}


def cylinders(measure, name):
    """How many round faces a body has: its holes."""
    return next(b for b in measure["bodies"] if b["name"] == name)["face_types"].get("cylinder", 0)


def volume(measure, name):
    return round(next(b for b in measure["bodies"] if b["name"] == name)["volume_mm3"])


def faces(body):
    return {"command": "model.faces", "params": {"body": body}}


def boltholes(faces):
    """The centres of a side's 9 mm connector bolt holes, from `model.faces`, lowest first."""
    holes = [f for f in faces["faces"] if abs((f.get("cylinder") or {}).get("radius", 0) - 4.5) < 0.01]
    return sorted(tuple(round(v, 2) for v in f["centroid"]) for f in holes)


def handle_heights(faces):
    """The heights of the 5 mm screw holes in a door, from `model.faces`: lowest first."""
    holes = [f for f in faces["faces"] if abs((f.get("cylinder") or {}).get("radius", 0) - 2.5) < 0.01]
    return sorted(round(f["centroid"][2], 3) for f in holes)


def refused(script):
    """The error of a script whose last step fails, from solidcraft-cli's JSON report."""
    from build import CLI
    with tempfile.TemporaryDirectory(dir=ROOT / "dist") as folder:
        path, out = Path(folder) / "script.json", Path(folder) / "results.json"
        path.write_text(json.dumps(flat(script)), encoding="utf-8")
        done = subprocess.run([CLI, "run", str(path), "--results", "--quiet", "--json-out", str(out)],
                              cwd=ROOT, env=env(), capture_output=True)
        assert done.returncode != 0, "the script was not refused"
        return json.loads(out.read_text(encoding="utf-8"))["error"]["error"]


def link_ends(shut, opened):
    """Real hinge's links (#504) in two measures, the door shut and opened: each link copy's
    pin G (where it turns, the same in both), its pin D shut and opened, x and y, and its height.
    A link's bar reaches 2 mm round its pins, so its box's corners are the pins 2 mm in."""
    def ends(box):
        return [(box["min"][i] + 2, box["max"][i] - 2) for i in (0, 1)]
    links = lambda m: {b["name"]: b["bbox"] for b in m["bodies"]  # noqa: E731
                       if b["name"].startswith("HW hinge link") and " (" in b["name"]}
    found = []
    for name, box in links(shut).items():
        g, d_shut, d_open = [], [], []
        for was, now in zip(ends(box), ends(links(opened)[name])):
            # G is the value in both; D is the other one (it may pass G as the link turns)
            k, j = min(((k, j) for k in (0, 1) for j in (0, 1)), key=lambda kj: abs(was[kj[0]] - now[kj[1]]))
            g.append(was[k])
            d_shut.append(was[1 - k])
            d_open.append(now[1 - j])
        found.append((name, g, d_shut, d_open, (box["min"][2] + box["max"][2]) / 2))
    return found


def links_follow(approval, cabinet, door):
    """Real hinge's links (#504) on `cabinet` (a plugin step), its door `door` (`Cabinet Door`)
    driven to 110 degrees: each link's ends (`link_ends`), and how far its pin D opened is from
    the door's pin, traced along the door's joint in a second run. Also both runs' results."""
    settings = {**NONE, "hinge_motion": "real"}
    first = designed(approval, settings, [cabinet, MEASURE, drive(f"{door} hinge", 110), MEASURE])
    ends = link_ends(first[1], first[3])
    trace = lambda p: {"command": "motion.trace", "params": {  # noqa: E731
        "occurrence": f"{door}:1", "point": p, "joint": f"{door} hinge", "from": 0, "to": 110}}
    second = designed(approval, settings, [cabinet, *[trace([*d, z]) for _, _, d, _, z in ends]])
    gaps = []
    for (_, _, _, d_open, _), traced in zip(ends, second[1:]):
        assert traced.get("stopped_at") is None, traced
        want = traced["points"][-1]
        gaps.append(((d_open[0] - want[0]) ** 2 + (d_open[1] - want[1]) ** 2) ** 0.5)
    return ends, gaps, first

