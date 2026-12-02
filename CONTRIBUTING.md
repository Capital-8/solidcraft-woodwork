# Contributing

Using an AI agent? Point it at `AGENTS.md`: the hard rules, and skills in `.agents/skills/` for
claiming an issue, the PR, review and tests.

## Build and test

You need Rust with the `wasm32-unknown-unknown` target, `wasm-tools`, Python 3 and the SolidCraft CLI
(`solidcraft-cli`, set `SOLIDCRAFT_CLI` if it is not on your PATH).

    python build.py            # unit tests, the package in dist/, then every end-to-end test
    python build.py corner     # the same, with only the end-to-end tests whose name has "corner"
    cargo fmt --check
    cargo clippy --all-targets -- -D warnings

All four must pass. CI runs them on the SolidCraft version named in `.github/workflows/build.yml`.
Each night `.github/workflows/nightly.yml` runs the same build on `develop`, when it changed, and
publishes the package as the pre-release `nightly` (version `<version>-nightly.<date>`, set by
`WOODWORK_VERSION_SUFFIX`).

Every entry in the manifest needs a case in `tests/cases/`: CI runs SolidCraft's own plugin test
on the built package (`solidcraft-cli plugin test dist/woodwork --require-cases`), and an entry
no case covers fails the build. An entry that works on an existing design needs one of the
designs in `tests/fixtures/`.

## Claim an issue first

Only an issue labelled `accepted` can be claimed. CodeRabbit accepts a clear bug in what Woodwork
already does; every other new issue gets `needs-triage`, and the maintainer decides whether
Woodwork wants it before anyone builds it (and may take `accepted` off again). Have an idea? Open an issue
and wait for `accepted`; a PR for an issue that isn't accepted fails the PR checks.

Comment `/claim` on the issue before you start, and check that the bot assigned you (if GitHub
refuses the assignment, its "Claimed by" reply and the `in progress` label are the claim). It refuses an
issue someone else holds, so two people don't fix the same one. Open a draft PR with `Part of #N`
or `Closes #N` within 72 h, or the claim lapses; once that PR is open the claim holds while it
gets pushes (it lapses after 14 days without one). A PR that references a free issue that way
claims it by itself. `/unclaim` releases an issue you no longer work on.

## Pull requests

- Claim the issue first (above). One branch and one pull request per feature or fix, into `develop`. No stacked PR chains; a PR is
  merged on its own once it is done and green.
- Every fix and every function has a test that fails without it.
- Title: `Area: what the user now gets`, in plain words, without the issue number or `feat:`/`fix:`.
- Update `docs/usage.md` in the same PR (and `README.md` when a function is added).
- The description says what changes in plain words, what you ran to check it, and has a
  picture before and one after for anything visible in a dialog or the model, from the same view
  (one picture and `No before: <reason>` for something new; `No picture: <reason>` when nothing is visible).
- Link the issue with `Closes #N` (`Part of #N` when the PR is one step and the issue stays open), or write a line `No issue: <reason>`.

The PR checks enforce the last two and the base branch. `main` is what was last released: at a release the maintainer merges `develop` into `main` (a pull request) and tags it, so the help links and the Workshop show only released work.
