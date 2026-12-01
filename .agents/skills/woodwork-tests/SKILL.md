---
name: woodwork-tests
description: Use when writing or running Woodwork tests - a unit test over the command list, an end-to-end test in tests/, build.py, or a CI test failure.
---

# Woodwork tests

Every fix and every function has a test that fails without it, in the same commit as the change.

## Unit tests: the command list
- Each module with tests is a folder: code in `mod.rs`, tests in `tests.rs` beside it.
- A builder returns the app commands it would run, a `Vec<(&str, Value)>` of (command id, JSON
  params), plus a summary. Tests assert on that list without the app:
  ```rust
  let (commands, summary) = build(&json!({"width": "800 mm"})).unwrap();
  assert_eq!(count(&commands, "solid.box"), 7);
  assert_eq!(commands[0].1["expression"], "800 mm");
  ```
  Check the logic: which commands, their names, expressions over the parameters, units,
  refusal messages (`build(...).unwrap_err()`).
- `cargo test` runs them (`python build.py` does too).

## End-to-end tests: real geometry
- `tests/test_<function>.py`, one file per function; add a case to the function's file, not a
  new file per bug. Helpers in `tests/helpers.py`.
- Each test is a plain function `def test_<what>(approval):` that runs the built plugin through
  `solidcraft-cli` and checks real results: body names, counts, bounding boxes, hole counts,
  joint moves, the cut list.
- They run in parallel (`WOODWORK_TEST_JOBS=1` for one at a time), so save under a file name of
  your own in `dist/`; a test changing the profile holds `helpers.own_profile`'s lock.
- A bug that shows in geometry (a joint turning the wrong way, a cabinet placed wrong) gets a
  case here as well as the unit test.

## Running
    python build.py            # cargo test, wasm build, package, every end-to-end test
    python build.py corner     # only end-to-end tests whose name has "corner"
    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
- Needs Rust with `wasm32-unknown-unknown`, `wasm-tools`, Python 3 and `solidcraft-cli`
  (`SOLIDCRAFT_CLI` if not on PATH). Output goes to `dist/`.
- Look at a geometry change before calling it done:
  `solidcraft-cli snapshot --in file.sc --out shot.png`.
- CI runs the same against the SolidCraft version in `.github/workflows/build.yml`.
