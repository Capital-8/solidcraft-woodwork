# Place along a line

Place along a line (`src/line/`, `along_line`) and Place's Auto.

- **Place Along a line** (#147 step 1, `src/line/`, `along_line` in `lib.rs`): the pick field
  `line` (`x-solidcraft-selection` accepting `sketch_curve`, `edge`, `face`; about 200 bytes with
  its condition), read before the build: `sketch.inspect` (the curve's ends by point id, the
  front toward the middle of the sketch's other points, else -Y or -X; its driving `length`
  constraint's `param`, matched by `l`, the curve's index), or `model.edges` and `model.faces`
  of the body (the edge's upright face by the edge's name `<face>|<face>`, its normal the front;
  a face's lowest edge). Level and along X or Y only (`line::level`). `line::place`: the origin
  half the box depth in front of the line, the left (`start_at`, seen from the front, along the
  front turned a quarter) side at `offset` from the left end (`start_at` right: its right side
  from the right end), turned by the front (0, 90, 180, -90). Width from line
  sets `width` (and `sizing: outside`) and, over a driving dimension, `_line: {width: "<dim> -
  <offset>"}`, which `Kit::parameter_as` uses as the expression; an app-named `d<n>` is renamed
  `<Sketch>_<curve>` first (`parameters.rename`, `follow`). A line with no driving dimension (an
  edge, or a sketch line nobody dimensioned) gives no expression to follow: `_line` holds the
  number the line was read at, which `Kit::parameter_as` writes as the size's expression, so the
  size follows the line when Apply settings reads it again (#332). Step 2: `height_line` (a second pick,
  `sketch_curve` or `edge`, any direction: `line::sketch_length`, `edge_length`) sets `height` and
  `_line.height` the same way; `depth_line` (#294, a third, the same loop in `along_line`) sets `depth`
  and `_line.depth` (not with `sizing: drawer`). `place_along` grounds the cabinet first, then turns it and moves it
  by `line::translate`: expressions over `Kit`'s `centre` (the summary's, `<P>_width` and
  `<P>_depth`, a corner's `<P>_return`), so the Start at side and the back stay on the line when
  the cabinet changes size (a grounded occurrence follows its translation's expressions only when
  grounded before the move: grounded after, it stays put). `edit::remember` keeps the line fields
  (not `_line`), and `rebuild` (Edit and Apply settings) reads the line again when they are there
  (`along`): the width and height (a value of a numeric parameter changed, a dimension's
  expression left), then `place_along` instead of the old matrix; a line that cannot be read
  leaves it where it stood, said in the summary's `line` (Apply settings' reply gathers them as
  `lines`). A command that fails ends the whole run, so `there` checks first that each pick's
  sketch (`document.inspect`'s `sketches`) or body (`body_names`) is still in the design. A
  cabinet placed otherwise drops the line fields (`LINE_FIELDS`), so it never moves onto one. Apply settings builds every cabinet
  along a line again (`changed: ["line"]`), as only the build reads it. A width or height typed in
  Edit turns that size's line off (`width_from_line: false`, `height_line: []`, `depth_line: []`). An edge or face pick is found again by its place on its body,
  not by index (a cabinet built again renumbers its edges: by index, a turned end cabinet along a
  side read an edge inside the run, #325): each read keeps `box` in the pick (`line::relative`, the
  axis the edge runs along and its middle as fractions of the body's box; a face's by its bottom
  edge) and its index now (`remember_place`), and `line::edge_index` takes the edge along that axis
  on the same sides of the box now, nearest along it, so it follows a cabinet built again, resized or
  moved; none there leaves the cabinet where it stood (`lines` says so). A pick from before has only
  its `point`: the edge through it seen from above, nearest in height (a base lifts the body), else
  the index. Apply settings builds a cabinet along another body's edge or face after the rest, so it
  reads that cabinet as built again. Field order: Line
  right under Place, Height from line after Width from line, Depth from line after it. A selection sets it up (#212): the
  Cabinet hook's last block answers `place` and `line` defaults (and `height_line` and `depth_line` `[]`, the ones
  other field it shows without a default) when `line::from_selection` finds a sketch curve (from
  `document.inspect`'s selection, as `selection` takes no sketch curves; made
  `external_sketch_curve`) or an edge of a body no cabinet owns; answered on every call, as a
  reply that drops a value puts the field back, and a field the user edited keeps theirs.
  `plugin.run` drops a given field that Place Auto hides and does not restore it once the hook
  sets Place, so a script leaving Place out leaves those out too.
- Place's Auto, the dialog's default, goes by the name of the selected board
  (`select::side`): `Side L`, `Side R` (or a panel on it) or `Top`, and the origin for anything else. From 0.46 a
  script must pass `place` (the entry has conditions, see Tools for agents).
- **Place in Edit** (`edit` branch of `entry`; Place is no longer in `edit::NEW_ONLY`): Auto keeps the
  cabinet as it is, Along a line takes the line fields (`LINE_FIELDS`, merged by `edit::merge`) and builds it
  again through `rebuild`'s `along`/`place_along`, At the origin removes them (the cabinet stays where it
  stands); any other Place is refused. `edit::shown` keeps the line fields of a cabinet along a line in Edit's
  file and `edit::fields` starts Place at Along a line and the fields at them (`height_line`/`depth_line`
  `[]` when none, as an array field has no default of its own). A pick sent back as shown is the remembered
  one (`edit::same_pick`, ignoring `box` and `point`), so it keeps where it is on its body. A size that
  followed a line and no longer does (the line off, Width from line unticked, a line cleared) gets its
  number back with `parameters.change` before the rebuild, as `Kit::parameter_as` keeps a parameter
  whose value did not change. A cabinet put on a line loses its Place link (not a base's). A script gives
  `place`, as the hook's default for it is not applied to a run.
