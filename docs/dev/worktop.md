# Worktop

Worktop over selected cabinets, and boards bought to length.

- A board is a worktop, bought to length and not laid out on sheets, when its name contains
  `Worktop` (`cutlist::worktop`) and its material is not one of `material::SHEETS` (#295: a
  plywood, MDF or melamine worktop is laid out and priced like a board); `worktop_stock` counts
  the stock lengths (`cutlist::stock_count`, first fit decreasing with the kerf, wings too, each piece
  `along_stock` of `_stock_depth`; `_stock_length`/`_stock_depth`, which `lib.rs` passes: the
  first worktop's (by name) saved `stock_length`/`stock_depth` (`worktop::stock`, #397), else
  the old settings', else 3000 x 610; not in the PDF), at its world box (`cutlist::turned` leaves it out, so a
  mitred or cut-out piece is not measured by mesh). A worktop named otherwise is a board, and
  so is a name with ` Tool ` in it (the tool station's shelf and battens).
- A worktop (`worktop`) is numeric: measured from the cabinets' Side L, Side R, Back and Back
  return world boxes, made at world coordinates in a component in the active component, which
  must stand on the origin, unturned. Every size and position it sends the app carries its
  unit (mm), so an inch design reads them as mm (the wing hinge's point excepted, which the app
  takes in mm) (#323). It does not follow a cabinet; running Worktop again with
  its name (or a piece picked) deletes its component and makes it again over the cabinets it
  remembers (`cabinets` in its metadata, entry `worktop`): with nothing picked, its remembered
  values; with a piece picked, its remembered values (material, thickness, stock) under the
  dialog's fields, which the dialog hook (as Base's, `worktop::file_owner`, `fields`) starts at
  the values in `worktop/<prefix>.json` (`worktop::kept`: the dialog's fields only, written by
  each run; a worktop made before has none) and Name's hint "Editing <name>"; with a cabinet
  picked too, the dialog's. A picked board of a base (`base::owner`) stands for the cabinets
  its component remembers; any other body is left out when something usable is picked, else
  refused. A picked piece belongs to the longest worktop
  name it fits (`worktop::owners`). Quarter turns only (a side that does
  not fill 80 % of its box is refused). A corner cabinet's leg is as deep as its end panel is
  long. Runs are grouped by the way they face; two facing the same way must share a wall, and
  facing each other only with a run across (a U). In a butt corner the longer run passes through
  (equal: the first found). End panels and fillers are not part of the footprint: give an end
  overhang. `back_overhang` (#295) moves each run's `wall` past its cabinets' backs and makes it that much
  deeper, so corners still close. `layout: island` (#295, `worktop::island`): one `Piece` over the
  bounding rectangle of every foot (as `base::plans` frames them), `right`/`back` from the first
  cabinet's first foot, at the highest top; lower cabinets allowed (summary `not_under_top`), the
  share of the rectangle outside the cabinets' own boxes as `uncovered`, refused under half covered;
  `joint` hidden. The runs path is unchanged; its three refusals say "or choose Layout: Island or bench". Split (#295, `worktop::split`, `joints`): the island
  piece into pieces at most `[length, depth]`: `stock_length`/`stock_depth` (Worktop's fields,
  3000 and 610, shown with Material Oak, #397) for worktop stock, or
  for a `material::SHEETS` top `_sheet` (the cut list's sheet less twice its trim, set by `lib.rs`
  each run after any remembered values); joints on `Island::edges` (the cabinets' boxes) from half
  the stock on, else at the stock's reach, clear of forbidden stretches (`CLEAR` 50 mm); strips
  along the piece, numbered front to back then left to right. The cut-out (with its ledge) and the tool's opening are the forbidden
  rectangles. Features on an island (#295) go on the whole piece (`first`, its front left
  corner): the cut-out and the tool's opening cut every piece (`targets`); dog holes one grid over
  the whole, per piece one cylinder and pattern (`<piece> dog hole(s)`, the names without a
  piece when one) of the grid points `EDGE` and half a hole clear of its inner edges (the holes `dog_d` across on a
  `dog_spacing` grid, 20 and 96 mm by default, #380; refused under 5 mm, a spacing under 80 mm
  (3 in in an inch design: many small holes make a slow run; the manifest's minimum is 3, so an
  inch value fits) or the hole and 10 mm, and on a torsion box under the hole, a board and 10 mm, which the ribs stand
  between: `worktop::ribs` snaps to that grid); a side wing only
  when every piece is the whole depth. On runs, dog holes and the cut-out go into piece 1 only.
  Tool station (`tool: benchtop`, `worktop::under`): an opening in piece 1 and, in the one
  selected cabinet whose two sides (each square to the way the cabinet faces, by its own
  `toward`, #295) stand either side of it with its middle within their depth (battens along the
  piece when the cabinet faces its end, `Under::across`); a cabinet lower than the top takes the
  shelf as usual, carries the tool on its own top (no shelf or battens, bolt holes refused) when
  the shelf would be at its top, and refuses one above it with the height to add or the Tool
  height that fits; `<Name> Tool shelf` (18 mm) on `Tool batten L`/`R` (18 x 40),
  numeric like the rest, Birch plywood (`lib.rs` assigns it after the worktop's material). The
  cabinet's `Top` or `Rail front`/`Rail back` crossing the tool's space get the opening too
  (`worktop::crossing`; `lib.rs` cuts them in the cabinet's component with `inside`, the box
  taken into its frame by `worktop::local`); any other body of the cabinet in that space, or in
  the shelf and battens' box, is refused, and so is an opening past the back's front face. Bolt holes
  for the tool's feet (#172): `bolt_x`, `bolt_y`, a rectangle of `BOLT_D` 8 mm cylinder cuts through
  the shelf round the tool's middle, each checked to be on the shelf; summary `tool.bolt_holes`. Side wing (#172):
  `wing` (none, left, right) and `wing_length`, `<Name> Wing` a box past piece 1's end (square
  ends only: a mitred end is refused), as deep and thick, on `<Name> Wing Leg 1`/`2` (`LEG` 40 mm
  square, `LEG_IN` 30 in from the free end and the edges) from the lowest point of the picked
  cabinets' bodies to the top's underside; `fittings::is_leg` takes them (hardware, not boards).
  Fold-down wing (#172, `wing_support: fold`): no legs; the wing box is made in a sub-component
  `<Name> Wing` (`component.create` in the worktop's commands, then back to the worktop's) on
  `joint.as_built` revolute `<Name> Wing hinge` at the end's lower front corner, its axis the
  piece's `back` (towards the wall on the right end, away on the left) so 0 to 90 folds it down.
  Numeric like the worktop; brackets and hinges are neither modelled nor counted. The cut list
  measures it by mesh, so at any angle (`cutlist::turned` always takes a worktop name ending ` Wing`). That cut is not remembered: Edit cabinet drops it, and a tool moved on a run again
  leaves the old one. `piece_of` counts the three tool parts as the worktop's, so a run again
  replaces them and picking one makes the worktop again.
- Torsion box (#380, `construction: torsion`, `worktop::Torsion`): each piece is a regular cabinet,
  `<piece> box`, built by `cabinet::build` (no boards of the worktop's own): `_cabinet` (Woodwork
  settings as a new cabinet takes them, in mm, set by `lib.rs`) under the size (the piece's length
  and depth, `box_height`), `dividers` and the internal options `_skins`, `_front`, `_openings`,
  `back: frame`, `_crate` (an egg-crate), `_divider_at`, `_cross_at` and `_opening_margin` (`docs/dev/cabinet.md`),
  `_existing` from the design's parameters with its prefix (`_params`), so a box made again
  changes them. Ribs (`worktop::ribs`), along and across: `compartments` and `compartments_y`
  cells evenly from frame board centre to frame board centre, with dog holes each rib moved to
  the nearest line midway between rows (from the grid's first centre on that piece); refused
  under three boards a cell or two in one gap, naming Compartments along or across. A top
  remembered with `rib_spacing_x` or `rib_spacing_y` (before the counts) gets
  `round((length - t) / spacing)` (`Torsion::counts`). Openings (`OPENINGS`: `fs` and `bs`
  spelt out as `front_sides`, `back_sides` for the cabinet): refused with a margin under
  `MARGIN` 5 mm, or slots under 20 mm either way (along for front and back, across for sides). In the worktop's commands each box is `component.create` (the cabinet's
  commands, back with `component.activate`); dog holes and the cut-out (`targets` `<box> Top`, a
  skin thick) and the tool (`Torsion::tool`: skins cut, the ribs it crosses cut a board wider,
  `<box> Tool lining front|back|L|R` between the skins) are cut in its frame (`in_box`: from the
  piece's middle, X along, Y to the wall), activating it again; then, last, `occurrence.move`
  with `_component` (`lib.rs`'s `component` puts in the occurrence `component.create` gave) and
  the matrix that turns X to the piece's `right`, Y to its `back`, and moves it to the piece's
  middle at the top's underside. Moved first, what is made in a component after it moved is not
  placed (0.53). Refused: `_sheet` smaller than a piece, a mitred piece, a material not in
  `material::SHEETS`, `wing`, the sizes in the plan, and past `LIMIT` (230 commands) the
  compartments along and across that fit, a compartment fewer each way at a time
  (`Torsion::too_many`). `piece_of`
  and `file_owner` take the box's boards (`box_part`: ` box Top`, ` 2 box Divider 3`, ...), and the
  run checks a picked body for a worktop's piece before a cabinet's (its boards have a `Side L`);
  `cutlist::turned` leaves them out (`box_board`). Apply settings makes a box's worktop again
  (`_remake`) after the cabinets, with the settings. `_cabinet` and `_params` are not remembered.
  Its boards' material is Worktop's `material` (#397), refused unless in `material::SHEETS`.
  The dialog hides what a torsion box refuses or ignores (`wing`, so its length and support;
  `joint`; `thickness`; the stock sizes: visible-when on `construction`), and `material`'s
  default is Birch plywood with it (an `x-solidcraft-defaults` rule on `construction`, the hook's
  `worktop_fields`, and a run with no `material`); Oak and None stay refused (a choice can't be
  hidden alone), and so do a wing or mitre a script still sends.
- Materials (#397): Worktop's `material`, `thickness`, `stock_depth`, `stock_length` are its
  dialog's (saved in its file); the hook starts them at the old settings' (`worktop_fields`)
  under a picked worktop's saved values. Material's All of it (`lib.rs` `whole`): a worktop's
  pieces (`piece_of`, not the tool's shelf and battens or `fittings::is_leg`), a base's boards
  (`base::owner`, not `is_foot`; a timber frame refused), else the cabinet's parts; a worktop
  or base gets `material` in its metadata and file, checked first (a torsion box only in a
  sheet). Made again, a worktop's boards with another material than the one it remembers get
  theirs back (`worktop::own_materials`).
