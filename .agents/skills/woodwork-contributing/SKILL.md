---
name: woodwork-contributing
description: Use when starting work on a Woodwork issue or opening a pull request - claiming the issue, the branch, the PR title and description the checks read, screenshots and tests.
---

# Contributing to Woodwork

Read `AGENTS.md` (hard rules) and `CONTRIBUTING.md` first.

## Before you start
- Look for the same work, open and closed:
  `gh issue list -R TomasDJo/solidcraft-woodwork --state all --search "<words>"` and
  `gh pr list -R TomasDJo/solidcraft-woodwork --state all --search "<words>"`.
  If someone has it, comment on their issue or PR instead of starting a second one.
- **Only an `accepted` issue:** the maintainer decides first. An issue without the `accepted`
  label can't be claimed, and a PR for it fails the PR checks: don't start on it.
- **Claim the issue:** comment exactly `/claim` on it and check that the bot assigned you (it
  labels it `in progress`, or says who holds it). If GitHub refused the assignment, the bot's
  "Claimed by" reply with the `in progress` label is your claim. Open a PR with `Closes #N` or `Part of #N`
  within 72 h or the claim lapses; with the PR open it lapses after 14 days without a push.
  `/unclaim` gives it back. Don't start on an issue someone else holds.
- An issue with open questions (label `question`) is not ready: ask on the issue, don't guess.
- Read the issue's "Where" files and the area's `docs/dev/*.md` before writing code.

## The branch
- From the latest `origin/develop`, one branch per issue, one topic.
- Keep the diff to what the issue asks. A follow-up you notice is a new issue, not more diff.
- With the change: its tests, `docs/usage.md` (and `README.md`'s list for a new function), the
  area's `docs/dev/*.md`, `examples/kitchen.py` for a new function, `PLAN.md` ticked.
- Run `cargo fmt`, clippy and `python build.py` before pushing
  (`.agents/skills/woodwork-tests/SKILL.md`).
- Don't bump versions.

## The pull request
- Base `develop`. Title: `Area: what the user now gets, in plain words`, present tense, e.g.
  `Drawers: the slide sits at the bottom, the middle or the top of the box side`. Area is what a
  user recognises (Cabinet, Drawers, Worktop, Cut list, Base, Edit, CI, Docs). No issue number
  (the squash merge adds it), no `feat:`/`fix:`, no emoji.
- Body: fill in `.github/pull_request_template.md`.
  - Change: the problem as a user meets it, then what they see now. Not a list of functions.
  - Validation: what you ran and what came out (measured sizes for geometry).
  - `Closes #N` (`Part of #N` when the issue stays open), or `No issue: <reason>`. The PR
    checks fail without one.
  - Before and after when the PR touches `plugin.json` or `src/`: a picture of the dialog and
    the result on `develop`, and one with your change, from the same view and the same design.
    One picture and a line `No before: <reason>` when there is nothing to compare (a new
    function); a line `No picture: <reason>` when nothing is visible (a refactor). The PR
    checks fail otherwise. `.agents/skills/woodwork-screenshots/SKILL.md` makes and uploads them;
    a file in the diff doesn't count. No private paths or names in them.
- Write the body to a file and pass `--body-file`; don't put it inline in a shell command.
- After pushing: `.agents/skills/woodwork-review-loop/SKILL.md`.
