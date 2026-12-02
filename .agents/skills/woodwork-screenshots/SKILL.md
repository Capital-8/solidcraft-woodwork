---
name: woodwork-screenshots
description: Use when a Woodwork pull request needs its before and after pictures - rendering the same small design with develop and with your branch through solidcraft-cli snapshot (cameras, sections, see-through bodies), pushing them to your fork's pr-media branch and putting the table in the PR description.
---

# Before and after pictures

A PR that changes `plugin.json` or `src/` shows the change: a picture before (develop) and one
after (your branch), from the same view of the same design. The PR checks count them.

## 1. Describe the pictures

A small JSON file outside the repo's tracked files (say `dist/shots.json`), one entry a picture:

```json
[{"name": "drawers",
  "steps": [{"entry": "cabinet", "params": {"drawers": 3, "plinth": "yes"}}],
  "snapshot": ["--view", "iso"]},
 {"name": "drawers-cut",
  "steps": [{"entry": "cabinet", "params": {"drawers": 3, "plinth": "yes"}},
            {"command": "joint.drive", "params": {"joint": "Cabinet Drawer 1 slide", "value": 300}}],
  "snapshot": ["--view", "right", "--section", "YZ"]}]
```

- `steps`: Woodwork entries (`entry`, and `params` named and valued as the fields in
  `plugin.json`, not the tests' shorthand) and app commands (`command`, `params`). A field the
  before package doesn't have, or a choice it doesn't have, is left out of its run (the field
  keeps its default there). A design-wide field (Woodwork settings, such as `back`) goes in a
  `settings` entry step before the cabinet, not in Cabinet's params. Build only what shows the change: one cabinet, or two side by side.
- `snapshot` takes `solidcraft-cli snapshot`'s options (`solidcraft-cli snapshot --help`):
  - `--view iso|front|back|top|bottom|left|right`, or `--camera '{"target":[x,y,z],"yaw":-0.65,"pitch":0.22,"distance":1700}'`
    (mm and radians) to frame a detail. `scripts/usage_pictures.py` has cameras that work.
  - `--section XZ|YZ|XY` or `--section z=27` cuts the model open, as Inspect > Section does:
    the way to show joinery, grooves, a back in a rabbet, a drawer's runners.
  - `--body "Cabinet Side L:opacity=0.3"` makes one board see-through; `--tool NAME` draws a cut's
    tool solid and the rest see-through.
  - `joint.drive` opens a door or pulls a drawer out before the picture.
- Pick what the reviewer has to see. One picture of the whole cabinet and one close or cut
  where the change is is usually right.

## 2. Render

```
python build.py --no-test                     # your branch in dist/woodwork
                                              # (older build.py: python -c "import build; build.build()")
python scripts/pr_shots.py dist/shots.json    # dist/shots/<name>-before.png and -after.png
```

Before is drawn with the `nightly` pre-release (develop as of last night); `--before <zip or
folder>` uses another package, and `--before none` draws only after, for a new function (then
write `No before: <reason>` in the PR). Look at every picture before you upload it: the change
must be visible, and the before and after must match in view.

## 3. Upload and link

```
python scripts/pr_shots.py dist/shots.json --upload <PR number or branch name>
```

This commits the pictures to the `pr-media` branch of your remote `origin`, which must be **your
fork** (a branch of its own, no history shared with the code; your working tree is not touched),
pushes it, and prints a Markdown table of raw links pinned to that commit. Paste it under
**Before and after** in the PR description. Never push pictures to the upstream repository.

## Dialogs (preferred, not required)

A picture of a changed dialog helps the review, but needs the SolidCraft desktop app running on
your computer with a design open; `solidcraft-cli` draws only the model. Without the app, say in
the description what changed in the dialog; the maintainer checks it by hand (`needs-gui-check`).

With the app, `scripts/dialog_shot.py` takes it: it opens the dialog from the ribbon over the
app's control channel, picks the drop-down options you give, saves the window's picture cropped
to the dialog, and closes the dialog without running it.

```
python scripts/dialog_shot.py kind-dialog after cabinet --choose kind=Drawers
python scripts/dialog_shot.py slides before settings-drawers --menu "Drawer settings"
```

- `--choose field=Option title` (the field's name in plugin.json, the option as the dialog shows
  it) sets a drop-down, so the rows that only show for it appear. Repeat it for several.
- A settings section opens from the Woodwork settings menu: `--menu` with its title.
- Each side needs its own Woodwork installed in the app (Preferences > Plugins > Install from
  file): develop's (the `nightly` zip) for `before`, yours (`dist/woodwork-<version>.zip`) for
  `after`. Install the one you use again afterwards.
- Look at each picture. The crop keeps only the dialog; nothing else of the window (recent
  files, paths, other designs) may be in it.

The pictures land in `dist/shots/` and `pr_shots.py --upload` takes them with the model's (a shot
file of `[]` uploads them alone).

## Not possible

Nothing visible (a refactor, a CI change): a line `No picture: <reason>` instead.
