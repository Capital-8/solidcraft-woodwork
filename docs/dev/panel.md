# End panel and filler

End panel or filler on one end of a box cabinet.

- A panel (`panel`: `<Cabinet> End panel L`, or `Filler R` and `Filler R return`) is a body
  inside its box cabinet's component, every size an expression over the cabinet's parameters,
  anchored on its side by `±<Prefix>_width/2`. Like a hole, a box made in a moved component
  lands shifted in a plugin run, so `lib.rs` makes it with the cabinet on the origin (`inside`). The cabinet remembers its panels (`panels` beside the remembered
  values, each `{kind, side, units, width, thickness}`, one a side), and Edit makes again
  those whose first board was still there, before the materials are given back: the user deletes the panel's history folder with its features. Its
  material is the Side L's. Overlay fronts (the panel comes forward to their faces: doors, or
  drawers on a standard cabinet, not inset) and the plinth come from the remembered values (a
  matched cabinet's plinth from its parameter), read when it is made: an Edit that changes
  them makes the panel again to fit. The Kind field hides Filler width unless it is a filler.
  A side with a cabinet against it (the cabinet's own `link` note while its link is there, or
  the note of a cabinet hanging on it) is refused, but a cabinet standing there without a link
  is not seen. Place on a side with a panel (or the panel picked, on Auto) puts the new cabinet
  beyond it, unlinked, since the link holds the sides' seats together (`Cabinet::with_panel`); a drawing's views take the panels in (`panel::is_panel`),
  and its dimensions go to an end panel's or a filler's outer corners (with inset fronts the
  side's corners are the panel's too), so the width is over all; a filler's two boards count as
  one box. Corner cabinets are refused. No plinth return (an end panel reaches the
  floor, also beside a cabinet on legs; beside one on casters it starts at the plinth), no label on a panel. The filler width and a given
  thickness are plain lengths, not parameters. `inside` puts a moved or turned cabinet at the
  origin, square (`to_matrix`), and back: in a plugin run a box in a turned component landed
  shifted (`tests/test_panel.py`). An Edit with panels runs about a dozen commands
  more each, so a cabinet near `cabinet::build`'s 230 can then fail the 256 limit (the run is
  discarded, nothing is lost).
