# Base

Base (`base`, `bolts`), screws, and the removed Frame function. The full `src/base/` description is in layout.md.

- The Frame function (a leg-and-rail base, entry `frame`) was removed: not useful on its own, a
  different design is planned in #101. With it went `src/frame/`, Edit's frame fields, the cut
  list's `timber`, the worktop over a frame, and the joinery's frame-only bolts and barrel nuts
  (`Joinery::fixed`, `face_t`). A design with a frame still opens; the plugin no longer knows it.
- Boards along the frame (#296, `base::build`'s boards-along loop): at each joint line across the
  frame (`inside`), under the cabinets with an edge on it, and under a cabinet that straddles it
  and is wider across than `stiffener_spacing` (one turned across the end of back-to-back runs);
  where the boards along are still more than the spacing apart, more by `stiffeners` on the short
  way, under such wide cabinets only, cut at the caster blocks they would run into. Each in
  pieces between the boards across (`pieces`), named `Frame cross n` like the rest.
- Frame joints (#292, `base::frame_joints`): the cabinet joinery (`Joinery`,
  `Joint`) on the frame, numerically: every board across (the ends, cross boards, stiffeners)
  into the front and back, every board along into the boards across at its ends (a free end
  none), every caster block into the board in front or behind it and the board across beside it.
  The row runs up the joint (`along` +Z, `run` the frame height), `joint_edge` `min(50, h/4)`,
  so two a joint. No field (the manifest budget): pocket screws (#365), boards and timber alike,
  each joint's `out` (its pocket face) towards the frame's middle (`frame_joints`' last item:
  along the long way for a joint across it, a tie towards the low end; across it for one along),
  so no pocket or head shows outside; the caster blocks by `INNER` (`joints_inner`) with dowels,
  as a pocket's entry worked out from the frame's thickness would fall inside a 90 mm block. Pocket
  screws need boards of 15 mm or more (the 8 mm dowels 12), the frame's minimum. A block is joined to the boards across on both its sides. A base whose
  prefix is another component's is refused (its parameters would be that one's). The sizes and counts are the base's parameters (`<Prefix>_joint_edge`,
  `_screws`, `_pocket_screws`, ...); `lib.rs` passes the design's as `_existing`, so a base made
  again changes them instead of adding them, and leaves `_existing` out of the base's file. The
  cut list counts a base's fasteners from its `Frame front` as a cabinet's from its `Side L`.
- Keep overall height (#303, #293; `keep_height`, `base::keeps_height`: yes by default on feet
  or a riser, no on casters, the dialog's default by `x-solidcraft-defaults` on `under`): in the
  same rebuild as the plinth's (#281), `base::fitted` lowers each cabinet's height by the lift
  (`base::lift`, the same as `build`'s summary) plus the thickness of a worktop that remembers it
  (`base::worktop_on`), and notes it as `base_lift` (mm) in its params, so a base made again
  takes off only the difference and one run with No gives it back; no rebuild when it is the
  same; a line cabinet's numeric height too, the fallback when its line cannot be read. Height
  from line reads the line less `base_lift` (`along_line`, the expression `<dim> - <lift> mm`),
  so Edit and Apply settings keep it. A line with no driving dimension gives no expression to
  follow: the height is the number the line is read at, and Apply settings writes it again
  (`along_line` puts it in `_line`), so the cabinet follows the line and not the run. A
  cabinet of a run (Match selected) keeps following the
  run: its height is the run's shared parameter less the lift (`Run_A_height - 208 mm`), not a
  number, so it grows with the run (#332). A height with an expression of the user's own keeps
  it too (#346): the expression less the lift (`Tall - 100 mm - 170 mm`), not a number, so the
  cabinet follows what it followed. When the expression the design has no longer shows the
  plugin's own term (the terms folded into one, `Tall - 100 mm - 170 mm` as `Tall - 270 mm`),
  the expression is derived from the height the cabinet was made with (`kit::derived`): its
  last term is changed, or the lift is added as a term of its own when that term is not a
  length the plugin can read (`Tall + Offset`), so the cabinet is the height the base asks for.
  The lift is in each member's expression, not in the
  group's parameter: `Run_A_height` keeps the height from before the base took its part off,
  and the run's owner, whose height the line gives, leaves the run and follows the line, so the
  group's parameter drives the matched members only. A cabinet matched after the base joins
  the same run lowered by the selected cabinet's lift, noted as its own `base_lift`
  (`kit::matched`, #347), so it never makes a second group. A group's parameter the user wrote
  with a subtraction of their own (`Top_l1 - 50 mm`) keeps its members in the run, and the base
  lowers them as it lowers any other (#354). A cabinet whose base is gone
  (`reached_base` none)
  gets its height back in Apply settings and Edit (`fitted` with lift 0). A base's component
  deleted is such a case (#359): the cabinet still notes it, and the walk for the base stops
  where the component is not in the design (`component.list`'s tree), so the app is never asked
  for the metadata of a component that is gone: it keeps the first failed command of a run and
  fails the whole run at the end. The worktops over the cabinets are made again at the end,
  kept height or not (`execute("worktop")` with their remembered values, nothing picked).
- The worktops over a base's cabinets are made again with `_remake` (#320): the worktop takes
  no selection then, so a board of the base picked in the Base dialog (Preview keeps the
  selection through `select.clear`) is not refused as "not part of a cabinet or a worktop".
