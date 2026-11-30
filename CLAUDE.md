# solidcraft-woodwork

A plugin for SolidCraft (0.51.2+) that turns it into a woodworking tool: parametric cabinets,
materials, joinery and cut lists.

**Woodwork targets the latest SolidCraft release.** Raise the minimum version freely when a new
release helps; older SolidCraft users keep the older Woodwork release (the README's version
table says which).
`README.md` is the short user-facing description, `docs/usage.md` how to use each function,
`PLAN.md` the roadmap with what is done and open.


## Docs index

Read only the docs/dev file for the area you change; update it in the same PR.

- Plugin manifest, dialogs, conditions, hooks, preview, selection, limits, agent tools: `docs/dev/plugin-platform.md`
- Woodwork settings, Apply settings, Edit: `docs/dev/settings.md`
- Box cabinet (fronts, drawers, slides, hinges, hardware, pilasters, joinery, plinth, wall mount): `docs/dev/cabinet.md`
- Corner cabinets: `docs/dev/corner.md`
- Mobile base, bolts, screws: `docs/dev/base.md`
- Worktop: `docs/dev/worktop.md`
- Cut list, nesting, PDF, DXF, cost: `docs/dev/cutlist.md`
- Shop drawings: `docs/dev/drawing.md`
- Place along a line: `docs/dev/line.md`
- End panel and filler: `docs/dev/panel.md`
- Full file table (long rows): `docs/dev/layout.md`
- Working with the running app (MCP, live design): `docs/dev/running-app.md`
- Release notes with pictures: `docs/dev/releases.md`
- Hinge axes, placement links, what a cabinet remembers: `docs/dev/cabinet.md` (end)
- Other known limits: `docs/dev/known-limits.md`

## Layout

| File | What |
|---|---|
| `plugin.json` | Manifest: entries, dialog schemas, allowed commands, version |
 |
| `src/lib.rs` | Entry dispatch (`execute`) and the wasm guest |
| `src/<module>/mod.rs`, `tests.rs` | Each module below that has unit tests is a folder |
| `src/kit/` | Shared by the cabinet builders |
| `src/fittings.rs` | Hardware both cabinet builders use |
| `src/hardware/` | The hinges' and drawer slides' shared sizes (`HW_cup_d`, `HW_slide_t`, ...) |
| `src/cabinet/` | Box cabinet builder |
| `src/corner/` | Corner cabinet builder, L-shaped or diagonal, written for a left corner and mirrored for a right one |
| `src/edit/` | Edit cabinet |
| `src/joint/` | Joinery chosen at build |
| `src/panel/` | End panel or filler (with its return) on one end of a box cabinet |
| `src/base/` | Base (#101, #302 |
| `src/worktop/` | Worktop over the selected cabinets |
| `src/material.rs` | Board materials |
| `src/cutlist/` | Cut list, edge banding and grain from `inspect.measure`, and the sheets to buy from the cutting layouts |
 |
| `src/nesting/` | Cutting layouts |
| `src/cost/` | Cost estimate (#56) |
| `src/pdf/` | The cut list as an A4 PDF, written by hand with the viewer's own Helvetica (WinAnsi text, no embedded font),... |
| `src/dxf/` | The cutting layouts as DXF R12, a file per sheet, written by hand |
| `src/drawing/` | Shop drawings |
| `src/select/` | Finds the selected cabinet and its parts by body name |
 |
| `src/settings/` | Woodwork settings |
| `icons/*.svg` | One icon a function, named in its input schema (`x-solidcraft-icon`), shown on the ribbon, in the menu and in... |
| `build.py` | Unit tests, wasm build, package, runs the end-to-end tests, optional install |
 |
| `tests/test_*.py` | End-to-end tests, one file per function of the plugin |
| `docs/intro-video.jpg` | The introduction video's thumbnail with a play button, the README's second picture |
| `docs/banner.py` | Draws `docs/banner.png`, the README's first picture (plugin lists show it) |
| `docs/workshop_card.py`, `docs/workshop/` | The SolidCraft Workshop pictures (`solidcraft-workshop.json`'s images), 1200x900 on `banner.py`'s dark... |
| `scripts/usage_pictures.py`, `docs/images/` | The usage guide's pictures |
| `examples/kitchen.py` | Builds the sample kitchen, `examples/kitchen.sc` and its cut list CSV, through the CLI |
| `examples/workbench.py` | Builds the video's mobile workbench, `examples/workbench.sc` and its cut list CSV |

## Build, test, install

    python build.py            # cargo test, wasm build, package, end-to-end tests
    python build.py corner     # the same, but only the end-to-end tests named like that
    python build.py --install  # the same, then install into SolidCraft
    python examples/kitchen.py out.sc

- Needs Rust with the `wasm32-unknown-unknown` target and `wasm-tools` (both in `~/.cargo/bin`,
  which is not on PATH in a fresh shell; `build.py` adds it).
- The end-to-end tests in `tests/` run the built plugin through `solidcraft-cli` and check
  real geometry (bounding boxes, hole counts, joint moves). A new feature gets a case there.
- They run in parallel, `min(4, CPUs)` at a time (`WOODWORK_TEST_JOBS=1` for one by one), so
  a test saves under a file name of its own in `dist/`, and a profile test holds
  `helpers.own_profile`'s lock (its environment reaches only its own thread's runs).
- `solidcraft-cli snapshot --in file.sc --out shot.png` renders a result; look at it before
  calling a geometry change done.
- Output goes to `dist/` (ignored by git).

## Rules

- **Versions move slowly.** Bump only the last digit, in both `plugin.json` and `Cargo.toml`,
  unless the user decides on a bigger step (0.2.0). 0.1.0 was the first public release.
- **No backwards compatibility yet:** older designs and scripts may need rebuilding; don't add
  migration code unless asked.
- **Every fix and every function has a test that fails without it.** A bug gets a regression
  test in the same commit as its fix: a unit test in the module's `tests.rs` for the logic,
  and a case in `tests/` when the bug showed in real geometry (a joint turning the wrong
  way, a cabinet placed wrong). No fix is done before its test exists.
- **CI must stay green.** `.github/workflows/build.yml` runs `cargo fmt --check`, clippy with
  warnings as errors, and `python build.py` (unit and end-to-end tests against a downloaded
  SolidCraft CLI) on every push and pull request. Run `cargo fmt` before committing.
- **The sample kitchen shows everything.** A new function goes into `examples/kitchen.py` in
  the same branch; rerun it (it rewrites `examples/kitchen.sc` and the cut list CSV), and
  redraw the banner with `python docs/banner.py` when the cabinets look different.
- **Releases come from tags.** Pushing a tag `vX.Y.Z` that matches the version in
  `plugin.json` makes the same workflow attach `woodwork-X.Y.Z.zip` to a GitHub Release.
- **Release candidates often, full releases rarely.** New work goes out as `X.Y.Z-rc.N`
  (that version in `plugin.json` and `Cargo.toml`, tag `vX.Y.Z-rc.N`): a tag with a hyphen
  becomes a GitHub pre-release, which the README's latest-release link skips. When the
  candidates have settled, the version loses its suffix and `vX.Y.Z` is the full release.
- **Claim an issue before working on it:** comment `/claim`, check that the bot assigned you
  (or, if GitHub refused the assignment, replied "Claimed by" you and added `in progress`),
  and don't work on an issue someone else holds (CONTRIBUTING.md, "Claim an issue first").
- **Branches and pull requests, never straight to main.** One branch per function, one commit
  per function, with `docs/usage.md` updated (and `README.md`'s short list when a function is
  added) and `PLAN.md` ticked in the same commit. Do not push
  until the user says so.
- **Every length sent to the app carries its unit** (`"582 mm"`). A bare number in a size field
  is read in the design's unit, so an inch design would get 582 inches. Exceptions that take
  plain mm numbers only: `occurrence.move` `translate` and a joint's `point`.
- **Cabinets are parametric.** Sizes become design parameters named `<Prefix>_width` and so on
  (`kit::prefix` makes the name an identifier). Every panel and hole is an expression over
  them. The numeric values in the builders are for validating input only. Counts (shelves,
  dividers, doors, drawers) are fixed when the cabinet is built.
- **A cabinet is a component**, created inside whichever component is active, and the active
  component is restored afterwards. **A part that moves is a sub-component with a joint**
  (doors: revolute, drawers: slider). New moving parts follow the same rule. A part can hang
  on another moving part: a corner cabinet's second door is jointed to the first (`Door return
  fold`, or `Door fold` when the pair hangs on the return), not to the cabinet, so it follows it.
  The fold turns out of the cabinet, onto the first door's face.
- **A hole is a cylinder cut, never `solid.hole`.** The pin rows and the joints
  cut `solid.cylinder` with `operation: cut` out of the one board named in `targets`;
  `fittings::hole` makes the cylinder a body of its own and `Kit::finish` cuts a board's holes
  in one `solid.combine` (`<Board> holes`) after every other cut (a board's only hole is cut
  directly): each cut costs more the more holes its board already has. A
  `solid.hole` keeps the face it was picked on, and in a design with many cabinets that
  face is not found again when the history is rebuilt (`the reference ... no longer exists
  as it was picked`): deleting any cabinet in the sample kitchen failed the dowel holes of
  two wall units, and Edit deletes a cabinet. It only showed in the whole kitchen, so
  `tests/test_kitchen.py` builds it and deletes a cabinet.
- **Body names are the data model.** Bodies are `<Cabinet> <Part>`; a cabinet is recognised by
  its `<Cabinet> Side L` body, and the longest matching cabinet name owns a body. Never name
  another part with the suffix ` Side L` (drawer box sides are `Left` and `Right` for that
  reason). Two cabinets cannot share a name: `kit::free_name` gives a taken name the next free number.
- **Geometry convention:** X width, Y depth with the front at -Y, Z up. A cabinet is centred on
  its component origin and stands on Z = 0.
- **Features made at cabinet level go into one history folder** (`timeline.group`).
- Keep code minimal: no abstractions for one use, no new dependencies (only `serde_json` and
  `wit-bindgen`). A deliberate shortcut gets a `ponytail:` comment naming its limit.
- Hardware numbers (32 mm system, 35 mm cups, 12.7 mm slides, 128 mm pulls, confirmat and dowel sizes) are
  common-practice values, not taken from a manufacturer's sheet.

