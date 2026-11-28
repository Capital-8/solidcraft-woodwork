# Mobile base

Mobile base (`base`, `bolts`), screws, and the removed Frame function. The full `src/base/` description is in layout.md.

- The Frame function (a leg-and-rail base, entry `frame`) was removed: not useful on its own, a
  different design is planned in #101. With it went `src/frame/`, Edit's frame fields, the cut
  list's `timber`, the worktop over a frame, and the joinery's frame-only bolts and barrel nuts
  (`Joinery::fixed`, `face_t`). A design with a frame still opens; the plugin no longer knows it.
- Boards along the frame (#296, `base::build`'s boards-along loop): at each joint line across the
  frame (`inside`), under the cabinets with an edge on it, and under a cabinet that straddles it
  and is wider across than `stiffener_spacing` (one turned across the end of back-to-back runs);
  where the boards along are still more than the spacing apart, more by `stiffeners` on the short
  way, under such wide cabinets only, skipped where they would stand on a caster block. Each in
  pieces between the boards across (`pieces`), named `Frame cross n` like the rest.
