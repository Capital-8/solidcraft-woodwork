# Known limits

The remaining known limits: dialog memory, world bounding boxes, grounding and placing of cabinets, exact-fit parts, labels.

- The dialog cannot remember the last values (only Woodwork settings' stored defaults). A size the user changed stays as typed when Units changes.
- `select` and cabinet placement (`place`) read world bounding boxes, so they are wrong for
  a cabinet that is rotated off the axes.
- A cabinet with doors or drawers cannot be made inside a component that has been moved:
  the hinge cup holes fail with "not on a face of a body" (the shift described above).
- A drawer's slide is `joint.as_built` at a fixed point from creation time. That is harmless
  for a slide (only its direction matters), but it is off if the cabinet is made inside a
  component that has already been moved.
- A cabinet is grounded at the end of a run, because a joint only moves against something
  fixed. Moving it later means ungrounding it first. A cabinet placed against another is
  held by its link instead; moving it means deleting that joint (and grounding it, or its
  doors do not open). Deleting the first cabinet of a run leaves the rest floating.
- A cabinet on top keeps its place sideways when the one under it changes width or depth:
  that link follows upwards only. So does any link to a cabinet made before 0.1.8.
- The first cabinet of a run is grounded on its own middle and grows to both sides, also a
  corner cabinet: half of a longer return then goes to the back. Held to a neighbour it
  grows away from it.
- A corner cabinet for a left corner placed right of a cabinet (or the mirror image) has
  its return's end there, not a back corner: it gets the older link.
- Parts are modelled as an exact fit, with no clearance for the back panel or shelves.
- A run's shared parameter takes the value, not the expression, when the first cabinet's
  expression names one of its own parameters, or any other parameter whose name starts with
  its own: another cabinet's (`Cabinet` and `Cabinet 2`: a height over `Cabinet_2_height`
  gives the group a number) or the user's own (`Cabinet_foo`: the group takes its value and
  the expression is lost).
- A cabinet matched after a base with Keep overall height takes the selected cabinet's lift
  (`kit::matched`, #347). The base built again with another lift changes the cabinets on it,
  not this one: its height keeps the old lift until it is matched or edited again. A run's
  owner whose height Edit made a number of its own still names the run, so a cabinet matched to
  it joins that run.
- A setting's size is in the design's unit, but the bounds of its field are one number for both
  units. The grip gap's least is 5 mm (0.197 in) and its field's least is 0.2 in (5.08 mm), so an
  inch design cannot set 5 mm; the joinery sizes are the same, all but the finger width (whose
  least is 0). Every other size's least can be set in inches.
- A board's label (`Kit::label`, the `labels` field) is its name only, not its size: text built
  from parameters takes whole parameters (`number(Width)`), not expressions. A board is told
  from its one size that is a thickness parameter, so the drawer boxes' 12 mm boards get
  none. The label sits in the middle of the board's bounding box, which on a corner
  cabinet's L-shaped board can be over the cut-out; a side's label is on its left face.
