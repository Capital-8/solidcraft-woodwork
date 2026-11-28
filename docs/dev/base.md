# Mobile base

Mobile base (`base`, `bolts`), screws, and the removed Frame function. The full `src/base/` description is in layout.md.

- The Frame function (a leg-and-rail base, entry `frame`) was removed: not useful on its own, a
  different design is planned in #101. With it went `src/frame/`, Edit's frame fields, the cut
  list's `timber`, the worktop over a frame, and the joinery's frame-only bolts and barrel nuts
  (`Joinery::fixed`, `face_t`). A design with a frame still opens; the plugin no longer knows it.
