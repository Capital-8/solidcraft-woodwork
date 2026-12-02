# Cut list, nesting, PDF, DXF, cost

Cut list, edge banding and grain, door clashes, hardware list, cutting layouts, DXF, PDF and cost.

- The cut list measures a board by its world bounding box when the board fills that box, and
  otherwise (an open door, a turned cabinet) by `model.mesh` in the body's own component: one
  extra command per such board, so about 250 of them at most. A board turned inside its own
  component (a sketch drawn at an angle) is measured by its smallest enclosing box, its
  thickness across its largest flat faces (`cutlist::extents`). A worktop's torsion box's board
  (`worktop::box_board`, #380) stands square, turned by quarter turns, so it goes by its box
  whatever its dog holes or slots take out (its top skin's mesh is over the app's 16384
  triangles).
- Door clashes (`cutlist::clashes`, #140, the reply's `clashes` and `Clash` CSV lines): a box
  cabinet's edge door (the one nearest a side with `<Side> hinge plate` features) and any other
  cabinet's ` Door`, ` Front` or integrated ` Box front` (its drawer has no `Front`) body within
  60 mm beyond that edge (an integrated front starts a side and a slide's gap in), in the same front plane
  (30 mm) and overlapping in height, both shut (thin across the front, 40 mm): opened past 90
  degrees the door swings in front of it. From names and world boxes only; corner cabinets
  (a `Back return`) and fronts open in the design are skipped. The door's hinge line, its
  front edge on the hinge side, is already the effective pivot of a concealed hinge (the open
  door stands within the cabinet's width, thrown forward by its thickness), so no linkage is
  modelled.
- The hardware list is counted from feature and body names (`hinge cup`, `handle`, `pins`, `Left slide 1 (<length>)`,
  `joint`, `Drawer n Front`, `Leg n`, `Caster n`), so renaming those breaks it. Joinery at build
  counts from parameters (below). For a design drilled by the removed Joinery function (0.2.0
  and before), the cut list still counts its screws and dowels: the round holes in `Bottom`,
  `Top`, `Rail front`, `Rail back` of a cabinet with a feature `<Name> joint Side L Bottom
  pilot` (confirmat) or `... dowel end` (dowels).
- The cutting layouts (`nesting::nest`) are greedy guillotine packing into the free pieces of
  all open sheets: eight tries (four orders, best area or best short side fit, each piece split
  along its shorter leftover), the fewest sheets wins, then the emptiest last sheet. Free
  pieces are never joined again, so a cutting optimiser may save a sheet on a big job (the
  sample kitchen's 18 mm melamine: 13 sheets for 10.4 sheets of area). A part bigger than the
  sheet is only reported (`oversize`), not split. A corner's one-piece L board (`cutlist::l_boards`: its `<Board> notch` cut) is laid out
  as its square; `lib.rs` reads its open corner from the `model.mesh` it already takes (it fills
  no box: `turned`), `cutlist::open_corner` (the box corner no point reaches), passed as
  `_corners`, and each laid part carries `corner` (along x and y, at its far corner), which
  `dxf::part_outline` draws as an L in the DXF and the PDF's diagrams, the label on the bigger leg.
- Edge banding and grain in the cut list go by the part's name (`cutlist::role`), with no
  per-part override (that would need `storage@0.1`). A cabinet's width axis is across its
  `Side L` in the world, or X for a board measured in its own component, so a cabinet turned
  off a quarter turn is right only for its turned boards. An L-shaped or diagonal corner
  shelf gets one front edge marked, not its two (or slanted) front edges. A material that is
  not ours has no grain (`material::GRAINED`).
- DXF (`dxf::holes`): `model.faces` answers in world coordinates, also for a moved cabinet, a
  door in its sub-component and an open door, so a board's own axes are taken from its flat
  faces (the biggest is the thickness), not from the bounding box. Face areas are of the
  tessellation (a 5 mm hole's is 10 % short), so a hole's depth comes from its round face's
  centroid, half way down. Only holes along the thickness are drawn; holes into an edge are
  counted (`dxf_edge_holes`), grooves are not drawn. One `model.faces` per board with a round
  face (`face_types.cylinder` in `inspect.measure`), so past the command limit the rest get
  outlines only (`dxf_holes_skipped`). Holes are placed from the part's middle, so at Cut
  sizes they are up to half the banding off, and the part's length is told from its width by
  size, so a nearly square part's holes can be turned a quarter. Layer names write a decimal
  point as `P` (R12 takes no `.`).
