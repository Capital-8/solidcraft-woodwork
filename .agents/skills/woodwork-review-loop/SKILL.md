---
name: woodwork-review-loop
description: Use after pushing a Woodwork pull request - waiting for CI and CodeRabbit, fixing failures, answering every review thread, until the maintainer merges.
---

# CI and review until it is merged

## CI
- Two workflows run on a PR: `PR checks` (base branch, issue line, picture line: fix the
  description, not the code) and `build` (fmt, clippy, unit tests, wasm build, end-to-end tests
  against the SolidCraft CLI named in `.github/workflows/build.yml`).
- Wait with one watcher, `gh pr checks <N> --watch`; no polling loops of your own.
- One check can have several runs on a commit (a cancelled one, a re-run): the newest counts.
- A red check: read the log (`gh run view <id> --log-failed`), reproduce it locally, fix the
  cause. Never loosen a test or an expected value to get green.
- Batch fixes into one push: every push restarts CI. Don't push only to catch up with
  `develop`; merge it in when there is a conflict.

## CodeRabbit
- It reviews when the PR is opened or marked ready, not on later pushes
  (`auto_incremental_review: false` in `.coderabbit.yaml`): after your fixes, comment
  `@coderabbitai review`. Its pre-merge checks (docs updated, test for the change,
  fulfils the issue, help links) are warnings worth fixing.
- Answer every thread: fix it, or reply in one line why not (it learns from the reply). Check
  each finding against the current code yourself; a push doesn't resolve an old one.
- Fix wrong results, crashes and missing tests. Decline extras the issue doesn't need and say
  they can be a follow-up.
- One round of fixes, then one more review at most. A finding from a later round blocks the
  merge only when it is Major or Critical and the maintainer agrees it is real; anything else can be
  answered "noted, follow-up" and resolved. Don't chase a review loop.
- Post replies from a file (`gh api ... --input reply.json`), then read the post back.

## Conflicts
Merge the latest `origin/develop` into the branch, or rebase and push with
`--force-with-lease`. Never force-push someone else's branch.

## Done
The done gate in `AGENTS.md`: green, every thread answered, description still true. Report
"open, not merged" and stop: the maintainer merges. Don't merge, label or approve your own PR,
and post no status comments ("still waiting").
