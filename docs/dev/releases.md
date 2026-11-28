# Release notes

How release notes with pictures are made.

- **Release notes show the major changes in pictures.** The workflow's generated notes only list
  the pull requests, so after the release is made, edit its notes (`gh release edit vX.Y.Z
  --notes-file`): a short section per major change (a new function, a new option that changes
  what is built) with a picture, and a before/after pair where the change alters something that
  existed (the old and the new version of the same cabinet, same camera). Bug fixes and small
  changes are a line each, without pictures. Render the pictures with `solidcraft-cli snapshot`
  from small designs built through the CLI (as the tests do; for a before picture, build with the
  previous release's package), all the same size and camera style. Don't upload them as release
  assets (the plugin zip is the only one): commit the pictures not already in `docs/images`
  (before pictures, screenshots) in the release PR under `docs/releases/X.Y.Z/` as 128-colour
  PNGs, and link every picture pinned to the tag:
  `https://raw.githubusercontent.com/TomasDJo/solidcraft-woodwork/vX.Y.Z/docs/releases/X.Y.Z/<name>.png`
  (or `.../vX.Y.Z/docs/images/<name>.png`).
