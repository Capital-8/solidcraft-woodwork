---
name: woodwork-review-loop
description: Use after pushing a Woodwork pull request - waiting for CI and CodeRabbit, fixing failures and real review findings, until the maintainer merges.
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
- It reviews once, when the PR is opened or marked ready (`auto_incremental_review: false`
  in `.coderabbit.yaml`). Don't ask for another review after your fixes. Its pre-merge checks
  (docs updated, test for the change, fulfils the issue, help links) are warnings worth fixing.
- Act only on findings about crashes, wrong results, data loss, security, or a missing test
  for the change. Check each one against the current code yourself, fix it, and resolve the
  thread. No reply is needed.
- Everything else (style, naming, wording, refactoring, extras the issue doesn't need):
  resolve it without a reply. Each reply makes another comment, and the PR gets hard to read.
- Reply only to decline a crash, wrong-result or data-loss finding: one line why, posted from a
  file (`gh api ... --input reply.json`), then read the post back.

## Conflicts
Merge the latest `origin/develop` into the branch, or rebase and push with
`--force-with-lease`. Never force-push someone else's branch.

## Done
The done gate in `AGENTS.md`: green, real findings fixed, description still true. Report
"open, not merged" and stop: the maintainer merges. Don't merge, label or approve your own PR,
and post no status comments ("still waiting").
