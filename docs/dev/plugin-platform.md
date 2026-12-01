# Plugin platform

How SolidCraft plugins work: manifest, schemas, dialogs, conditions, hooks, preview, selection, run limits, tools for agents, and the entry pattern.

## How SolidCraft plugins work

- A plugin is a folder with `plugin.json` and one WebAssembly **component**. It exports
  `execute(entry, params_json)` and can only call the app's ordinary commands through
  `commands.run` (the same commands MCP and `solidcraft-cli` use). Interface: `wit/plugin.wit`,
  upstream's `craft:plugin@0.2.0` (as in SolidCraft 0.53.0) with our world
  `woodwork` at its end (ui, user-storage, design-state, commands, log, control, files, clock,
  storage; exports entry, dialog-provider and ui-provider). wit-bindgen 0.63 parses it.
- The manifest lists the entries, a JSON schema per entry, and every command id the plugin
  calls. A command that is not listed is refused. Entry names: lowercase letters, digits,
  hyphens (no underscores).
- The app draws each entry's dialog from its schema and shows the entry under the Plugins menu
  (a Woodwork submenu, and one button per entry in a Woodwork group on the Plugins ribbon tab;
  a `ribbon` slot named after a host tab such as Model would put it there instead).
  A schema keyword the dialog cannot draw or check (`pattern`, `readOnly`, ...) leaves the
  entry in the menu with Run turned off; ours use only type, title, description, default,
  oneOf, bounds, lengths, `x-solidcraft-visible-when` (0.46; 0.45 cannot draw it) and `x-solidcraft-help`
  (a field's "More about this field" link into `docs/usage.md`, 0.50; 0.49 turns Run off;
  per field only, about 105 bytes each, so only where a hobbyist needs the guide). The dialog shows the fields that `required` names first, in that
  order, and the rest by key: so every schema lists all its fields in `required`, which also
  puts a ` *` after each label, except a field that may be left empty (Edit's numbers, the cut
  list's Save as), as a required field cannot be. `build.py` packs the manifest without white space: the app
  refuses one over 64 KiB. A choice is a `oneOf` list of `{const, title, description}` (0.43; `enum` shows the
  bare values, and 0.42 cannot draw `oneOf`). `tests/test_manifest.py` checks all of this.
  **Conditional fields (0.46).** `x-solidcraft-visible-when` hides a field that does not apply
  (`{field, eq}`, `{field, in}`, `all`, `any`, `not`; the controller is a sibling scalar field,
  the values valid for it, else the plugin is refused at load). A hidden field is left out of
  Run and the preview and is not required, so every reader takes its default when a key is
  absent, and a hidden field still has a default (it is in `required`, for the order). A hidden
  controller matches neither `eq` nor `in`, so `not` over a field that can hide is true: say
  "drawers 1 to 8" as an `in` list. Mutual conditions are a cycle and refused (drawers and
  doors cannot hide each other). No stored values. `x-solidcraft-defaults` gives each size an
  inch default when Units is Inches (`{when: {field: units, eq: in}, value}`), shown until the
  user changes the field; `build.plugin` applies it as the dialog does. `x-solidcraft-when` exists but is not used.
  A field's `description` (and an option's) is its hover tooltip: every field has one, one or two
  plain sentences for a hobbyist who does not know the trade words.
  **A refused combination is said at once (0.5.0):** the Cabinet hook runs the build's checks of
  the fields (`cabinet::checked`, `corner::checked`: `Kit::new` and `input::read`, a few us; a
  whole build costs too much of the hook's fuel), on the dialog's values with the design-wide
  settings filled in as the run does (no design read), and puts the refusal as the hint of the
  field it is about (`settings::problem`, by the message's words, else Shape; `on_cabinet` for
  a setting's field, as a reply naming a field the schema lacks is ignored whole). Edit picked:
  on the cabinet's file (`shown` and the sizes, through `edit::merge` of the change), only when
  the cabinet as it is passes. Woodwork settings: `settings::trouble` (a `patch` refusal on its
  field, or a standard cabinet's check with the changed settings), on a field of that dialog
  only. The 0.49 hook has no way to turn Run off or mark a field invalid (only `visible`,
  `enabled`, `choices`, `default`, `value`, `hint`), and integers take no `choices`, so Doors
  cannot be limited. A hook `hint` is only the field's hover tooltip in 0.49 (`plugin_menu.rs`
  `apply_hook_reply`: `field.tip`, drawn by `with_row_label_tooltip`), so nothing showed until
  the mouse was on Doors. A Problem row (a greyed text field near the top showing the reason)
  was tried and removed for 0.5.0: an Edit into a refused combination did not show it in the
  app, and SolidCraft's own preview errors (tangency-labs/solidcraft#22297) are to say it
  instead. The hook does run on every change (120 ms after the last).
  **Fields that cannot combine are hidden, and not used:** a field that another one makes
  meaningless gets a condition, and the build takes a stale value of it (still sent by a
  script, or remembered by Edit) as absent instead of refusing. Cabinet: Dividers with
  drawers (`cabinet::input`: none beside drawers); Sizing with Match selected (`from_drawers`: outside sizing); Width and
  Depth with drawer sizing (they are worked out; `sizing: drawer` and the inside sizes are
  remembered, and `rebuild` runs `from_drawers` again, so Edit and Apply settings keep the
  boxes' inside, and Edit shows Size by and the inside sizes, not the outside). Height, Depth, Thickness and Plinth are
  greyed, not hidden, with Match selected (`x-solidcraft-enabled-when`, 0.49: shown, still
  sent; `Kit` takes the selected cabinet's), and the Cabinet hook fills them with the picked
  cabinet's values and the hint "Match selected takes it from <name>" (`settings::matched_sizes`,
  from the same `document.inspect` as `matching`). Edit, where Keep and differing values
  leave a field shown: Dividers with drawers, Shelves and Shelf pins on a drawers-only
  cabinet, Slide length without drawers, Fronts, Reveal and Handles without doors and drawers
  (all as `not` over the number, so an empty number shows them), Handle position with handles
  None or hidden. Settings: Handle position with handles None, Plinth type (and so its set-back)
  with a plinth height of 0. Not expressed: Settings' Back against a Cabinet's Wall mount (two
  dialogs), Edit's Wall mount against Back (an option, not a field), Picked cabinets with Apply
  No (a keyword on the reserved `selection` may turn Run off).
  **Field order:** the most used first, and a conditional field right after the field that
  controls it, directly below it (drawer height and Drawers at under Drawers, the door hinge and
  hinge angle under Doors, plinth type and set-back under Plinth, slide length under slide type, a joinery method's sizes after it,
  the filler width after the panel's kind, the cut list's diagrams after its format). A field
  that may be left empty cannot be required, so it comes last whatever it controls: Edit's
  numbers (shelves, doors, drawers...) and the cut list's Save as. Settings' numbers have
  defaults (and are required) so they keep their place; the hook starts them at the stored value.
- **Tools for agents (0.45).** Every entry is also the tool `woodwork.<entry>` (`plugin.tools`,
  MCP `tools/list`), with its schema as the arguments. Over MCP the arguments are checked
  strictly first: a field `required` names must be there even when it has a default, and
  undeclared fields are refused. As nearly every field is required (for the dialog's order), an agent
  passes them all; the error names a missing one. The `woodwork.<entry>` command in a script
  (`approval` and `params`) and `plugin.run` pass the fields through unchecked, except for an
  entry with conditions (0.46): then they are checked as strictly (visible required fields
  present, nothing undeclared) and hidden keys are taken out. `build.plugin` therefore fills in
  the schema's defaults for the fields a test leaves out, as the dialog does.
  `tests/test_tools.py` drives `solidcraft-cli mcp --headless` for this.
- **Preview (0.44).** While the dialog is open the app runs an edit entry as a dry run on a
  copy of the design each time a field changes, and draws the result. So plugin code runs
  before OK, without folder grants; nothing a run does may depend on being the only run.
- **The selection is a field (0.44).** Every entry that works on the selected cabinet has a
  `selection` array (`maxItems: 1`; Material takes several). The app reserves that name for
  bodies, faces and edges: it draws a pick control, fills it with what is selected when the
  dialog opens, and sends selection references. (`x-solidcraft-selection` on a field of any
  name does the same and costs 70 bytes of manifest a field; the reserved `bodies` takes
  bodies only, and a click on a board selects a face.) `select::picked`
  reads the field and falls back to the design's selection when it is empty, which is what
  scripts and the tests mostly use. Any other array, or more keywords on it, turns Run off. Edit skips the key (`edit::merge`), and a cabinet
  does not remember it.
- One run is one undo step. A failed command discards the whole run. The result is ordinary
  features, so a design opens without the plugin.
- Limits per run: 256 app commands, 30 s (native command time included), 1 MiB result (`"job": true` entries have other
  limits: a Mobile base run can exceed 256 app commands, Apply settings is a long job of about 10 min). The
  manifest asks for `runtime.permissions.clock` so that `clock.now` gives Unix seconds (0
  without it), which Drawing uses to stop in time (`lib.rs` `now`). No network access. Plugin
  data in the design (`storage@0.1`) holds only Woodwork settings; beyond that the design keeps
  component metadata and the drawing's fingerprints.
  Files: only `files.write-file` into a folder the manifest asks for under
  `runtime.permissions.files` and the user approves when installing (0.43: the install
  screen asks for a path). The plugin names the grant and a relative path and never learns
  where the folder is. A refused write fails the whole run, so the cut list only writes when
  its Save as field is filled. A `read` entry may not write files from 0.45 on, so `cutlist` is
  an `edit` entry though it changes nothing. Through the CLI a grant comes
  from `plugin.install` with `approve` earlier in the same script; `tests/test_cutlist.py`
  does that in a profile folder of its own (`LOCALAPPDATA` and friends pointed at `dist/`).
- A `read` entry (the Cabinets panel's) may only call read commands. `selection.get`, `component.list` and
  `assembly.mass_properties` count as edits; `document.inspect` (which also returns the
  selection), `inspect.measure` and `model.mesh` are read.
- `document.inspect`'s reply carries a `model` flag per parameter, which the app documents
  ("whether a dimension or feature made it, not the user"). Measured on 0.51.2: `true` for a
  sketch's dimension (also after `parameters.rename`, which the plugin uses to name a line's
  dimension `<Sketch>_<curve>`), `false` for a parameter a plugin or the user made
  (`parameters.add`, and a named input of a feature, `ExtDist = 40 mm` on an extrude); the
  feature's own input parameter is not in the reply at all. So in practice `model: true` is a
  sketch's dimension, and `kit::names_own` reads it to tell a cabinet's own parameters from
  the app's: an app that renamed or dropped the flag would turn a run's shared parameter back
  into a number, and nothing would say so.
- Inside a plugin run, `solid.hole` checks its `position` in the active component's own
  coordinates but stores it shifted by where that component stands in the world, so the hole
  misses on a component that has been moved (through the CLI directly it does not). A box made
  in a moved component lands shifted too, so Panel works on the cabinet at the origin (`inside`
  in `lib.rs`: it moves the cabinet there, square, and back). The builders make every cut while
  the new cabinet is still at its component's origin.
- A pattern of a hole can lose copies ("cut copies remove no material") when the component has
  been moved and another body stands where its local numbers point in the world. Patterns made at
  the origin (pin rows, joint rows) have not shown it, also after a cabinet in the sample kitchen
  is deleted.
- The plugin runs on a background copy of the design. From 0.45 the window applies the last
  view command of an accepted run (`view.fit`, `view.home`); the preview's dry runs leave the
  camera alone. `execute` ends a cabinet, corner or edit run with `select.clear` and
  `view.fit`: Fit frames the selection when there is one, such as the board a cabinet was placed
  against. `plugin.run` through the CLI reports it as `view: {kind: fit}`. Woodwork settings'
  `camera: leave` leaves `view.fit` out (`settings::fits`, from the one `storage.get` that
  `execute` runs first for these entries, which also gives a new cabinet its design-wide
  joinery and hardware); `select.clear` stays, so the next run does not place against a board picked
  before. The run takes one command more than before (three of the 26 `cabinet::build` leaves).
- **The Cabinets panel (0.53, `ui@0.1`, `user-storage@0.1`, `design@0.1`).** `runtime.ui`
  declares one docked panel, `cabinets`, whose layout is the file `layouts/cabinets.json` (a
  layout file is read and checked with the manifest but does not count toward its 64 KiB; the
  panel costs plugin.json about 500 bytes). The guest's `ui-provider.describe` builds its answer
  from the same file (`include_str!`); the app refuses the plugin on any difference ("describe
  differs from the manifest's approved declarations", also through the CLI, so
  `test_cabinets_panel` catches it). A Refresh toolbar button, a line of text, a multi-select
  table (`select: "multi"`: a click adds the row or takes it out, and sends it to `on_select`;
  a toolbar button would get all picked ids joined by commas). Entries named only by a panel
  stay out of the Plugins menu and ribbon (0.53); `cabinets` also has a menu slot, which opens
  the panel again (`ui.show-panel`) after the user closed it.
  `cabinets` reads with `document.inspect` and `inspect.measure` (`select::rows`); the
  `_panel` pseudo-command becomes `ui.clear-data`, `ui.set-data` (text, sizes as numbers with
  the column unit `mm`, so the app shows them in the user's units) and `ui.show-panel`.
  **The pick:** a window run's `select.set` is not adopted (the run is taken as a design and a
  view command), so the panel cannot select in the model. `cabinets-pick` (an `edit` entry, as
  it writes) toggles the clicked cabinet in a pick kept in `user-storage@0.1` (key `pick`, per
  user, outside the design: no undo step, the revision unchanged, measured through the CLI) with
  the design's `design-state` token. `with_pick` in `started` (a run the app or a script
  started, not one a function makes itself, such as Apply settings rebuilding a base) and in
  the dialog hook puts the pick, as each cabinet's `Side L`, into an empty `selection` of the eight entries with one
  (`PICKS`) when the design's selection is empty too (`_selection`), so a selection in the
  model wins (Apply settings takes it anyway; Material's `parts` scope never). The pick counts
  only while the token is the same, so any change ends it. A row's id is "<revision> <name>":
  the app keeps a table's pick by row id, so a table filled after a change starts unpicked
  like ours, and a click on an old row is refused. A script or agent passes `cabinet` instead
  of `row`. This is no plugin data in the design, so the rule above (design storage holds only
  Woodwork settings) stands.
  **On a change:** `runtime.listeners` runs `cabinets-changed` (a `read` entry) on
  `design.changed` while the panel is open, with `{"design": ...}`. A listener has 1M fuel and
  100 ms, and reading the sample kitchen (11 cabinets) takes 7.5M (the instance alone about
  0.4M), so it cannot refill the table; and it may call only `ui.set-data` (0.53 refuses
  `ui.clear-data` and `ui.show-panel` from a listener: `listener_design` in the engine's
  `plugin.rs`), which adds or overwrites cells but removes no row. So Refresh (`cabinets`, an
  `edit` entry for this write) keeps how many rows it made per document (`rows` in user
  storage), and the listener overwrites that many rows with blanks, the first reading "The
  design changed: press Refresh"; their ids become empty, so the app's highlight goes too.
- `build.py` runs `solidcraft-cli plugin check` on the package: an error fails the build.
- Official docs: `docs/plugins.md`, `docs/plugin-runtime.md` and `docs/rfcs/0002-plugins.md` in
  `tangency-labs/solidcraft`.
The pattern: a module is plain Rust that turns input into `Vec<(command, json args)>`, so
`cargo test` covers it without SolidCraft. `lib.rs` runs the list. Anything that needs a reply
from the app first (selection, measurements, the active component) is fetched in `lib.rs` and
passed in.

Entries today: `cabinet`, `edit`, `material`, `panel`, `base`, `bolts`, `worktop`, `cutlist`, `drawing`, the eight `settings-<section>` entries and `rebuild`, all edit; the Cabinets panel's `cabinets` and `cabinets-pick` (edit, writing only user storage) and `cabinets-changed` (read, the listener).
A selection field (an array) has no `default`: the app's dialog refuses one with any keyword but
type, title, description, `maxItems` and the conditions, and the menu then says "This entry needs to
be run from the agent or CLI" (0.49.0, `selection_field`). `test_manifest` checks it.
