"""Before and after pictures for a pull request (.agents/skills/woodwork-screenshots/SKILL.md).

    python scripts/pr_shots.py shots.json                      dist/shots/<name>-before.png and -after.png
    python scripts/pr_shots.py shots.json --before none        only after (a new function: `No before:`)
    python scripts/pr_shots.py shots.json --before dist/old    before from that package folder or zip
    python scripts/pr_shots.py shots.json --upload 412         also push them to your fork's pr-media
                                                               branch, folder 412, and print the table

shots.json is a list of pictures, each the same small design drawn twice: with the package before
(default: the `nightly` pre-release, which is develop) and with dist/woodwork, built from your
branch (python build.py --no-test):

    [{"name": "drawers",
      "steps": [{"entry": "cabinet", "params": {"drawers": 3}}],
      "snapshot": ["--view", "iso", "--section", "XZ"]}]

A step is a Woodwork entry ({"entry", "params"}, run as the tests run it) or an app command
({"command", "params"}, such as joint.drive or select.set). "snapshot" takes solidcraft-cli
snapshot's options: --view, --camera, --section, --body, --tool, --transparent, --quality.
"""
import json
import re
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from build import CLI, PKG, cli, flat, holds  # noqa: E402

OUT = ROOT / "dist" / "shots"
SIZE = ["--width", "800", "--height", "560"]


def package(spec):
    """The package folder to draw `before` with: none, a folder, a zip, or the nightly release."""
    if spec == "none":
        return None
    path = Path(spec)
    if spec == "nightly":
        path = ROOT / "dist" / "nightly"
        if path.exists():
            for f in path.glob("*.zip"):
                f.unlink()
        path.mkdir(parents=True, exist_ok=True)
        subprocess.run(["gh", "release", "download", "nightly", "--repo", "TomasDJo/solidcraft-woodwork",
                        "--pattern", "woodwork-*.zip", "--dir", str(path), "--clobber"], check=True)
        path = next(path.glob("woodwork-*.zip"))
    if path.suffix == ".zip":
        folder = path.with_suffix("")
        with zipfile.ZipFile(path) as z:
            z.extractall(folder)
        path = folder
    # The zip holds the package at its top level or in one folder.
    return path if (path / "plugin.json").exists() else next(path.glob("*/plugin.json")).parent


def step(pkg, approval, entry, params):
    """plugin.run of `pkg` with that package's own defaults, as its dialog would start them."""
    manifest = json.loads((pkg / "plugin.json").read_text(encoding="utf-8"))
    schema = next(e["input_schema"] for e in manifest["runtime"]["entries"] if e["name"] == entry)
    props = schema["properties"]
    values = {k: f.get("default", []) for k, f in props.items() if "default" in f or f["type"] == "array"}
    given = values | params
    for key, field in props.items():
        rule = next((r for r in field.get("x-solidcraft-defaults", []) if holds(r["when"], given)), None)
        if rule:
            values[key] = rule["value"]
    if entry == "cabinet":
        values["mode"] = "new"
    # A field or a choice the package doesn't have (one the branch added) is left out of `before`:
    # that field keeps its default there.
    params = {k: v for k, v in params.items()
              if k in props and ("oneOf" not in props[k] or v in [o["const"] for o in props[k]["oneOf"]])}
    return {"command": "plugin.run", "params": {"path": str(pkg), "approval": approval, "entry": entry,
                                                 "params": values | params}}


def draw(pkg, shot, png):
    approval = cli([{"command": "plugin.inspect", "params": {"path": str(pkg)}}])[0]["approval"]
    steps = [step(pkg, approval, s["entry"], s.get("params", {})) if "entry" in s else s for s in shot["steps"]]
    # A pick left selected would be drawn highlighted.
    script = flat(steps) + [{"command": "select.clear", "params": {}}]
    with tempfile.TemporaryDirectory(dir=ROOT / "dist") as folder:
        path = Path(folder) / "script.json"
        path.write_text(json.dumps(script), encoding="utf-8")
        subprocess.run([CLI, "snapshot", str(path), "--out", str(png), *SIZE, "--no-axes", *shot.get("snapshot", [])],
                       cwd=ROOT, check=True, stdout=subprocess.DEVNULL)
    try:  # a small PNG: 128 colours are plenty for flat-shaded boards
        from PIL import Image
        Image.open(png).convert("RGB").quantize(128).save(png, optimize=True)
    except ImportError:
        pass
    print(png.relative_to(ROOT))


def git(*args, env=None, text=True):
    return subprocess.run(["git", *args], cwd=ROOT, check=True, capture_output=True, text=text, env=env).stdout.strip()


def upload(folder, pngs):
    """Commits the pictures to the pr-media branch of the remote `origin` (your fork) without
    touching your branch or working tree, pushes it, and returns the commit and owner/repo."""
    import os
    url = git("remote", "get-url", "origin")
    repo = re.search(r"github\.com[:/](.+?/.+?)(?:\.git)?$", url).group(1)
    try:
        git("fetch", "-q", "origin", "pr-media")
        parent = git("rev-parse", "FETCH_HEAD")
    except subprocess.CalledProcessError:
        parent = None  # the first picture: a new branch with no history
    with tempfile.TemporaryDirectory() as tmp:
        env = {**os.environ, "GIT_INDEX_FILE": str(Path(tmp) / "index")}
        if parent:
            git("read-tree", parent, env=env)
        for png in pngs:
            blob = git("hash-object", "-w", str(png))
            git("update-index", "--add", "--cacheinfo", f"100644,{blob},{folder}/{png.name}", env=env)
        tree = git("write-tree", env=env)
    commit = git("commit-tree", tree, *(["-p", parent] if parent else []), "-m", f"{folder}: pictures")
    git("push", "-q", "origin", f"{commit}:refs/heads/pr-media")
    return commit, repo


def main(argv):
    args = list(argv)
    def option(name, default=None):
        if name not in args:
            return default
        i = args.index(name)
        if i + 1 >= len(args) or args[i + 1].startswith("-"):
            raise SystemExit(f"{name} needs a value.\n\n{__doc__}")
        value = args[i + 1]
        del args[i:i + 2]
        return value
    spec, folder = option("--before", "nightly"), option("--upload")
    if len(args) != 1 or args[0].startswith("-") or not Path(args[0]).is_file():
        raise SystemExit(__doc__)
    shots = json.loads(Path(args[0]).read_text(encoding="utf-8"))
    if not (PKG / "plugin.json").exists():
        raise SystemExit("No dist/woodwork: build your branch first (python build.py --no-test).")
    before = package(spec) if shots else None  # [] only uploads what is in dist/shots
    OUT.mkdir(parents=True, exist_ok=True)
    # This run's pictures replace the last run's; a dialog screenshot added by hand stays.
    for shot in shots:
        for side in ("before", "after"):
            (OUT / f"{shot['name']}-{side}.png").unlink(missing_ok=True)
    for shot in shots:
        for side, pkg in (("before", before), ("after", PKG)):
            if pkg:
                draw(pkg, shot, OUT / f"{shot['name']}-{side}.png")
    if folder:
        # Everything in dist/shots, so a dialog screenshot added by hand goes too.
        pngs = sorted(OUT.glob("*-before.png")) + sorted(OUT.glob("*-after.png"))
        commit, repo = upload(folder, pngs)
        raw = f"https://raw.githubusercontent.com/{repo}/{commit}/{folder}"
        print("\n| Before | After |\n|---|---|")
        for n in sorted({p.name.rsplit("-", 1)[0] for p in pngs}):
            cell = lambda side: f"![{n} {side}]({raw}/{n}-{side}.png)" if (OUT / f"{n}-{side}.png").exists() else "(new)"
            print(f"| {cell('before')} | {cell('after')} |")


if __name__ == "__main__":
    main(sys.argv[1:])
