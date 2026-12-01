---
name: woodwork-takeover
description: Use when finishing someone else's Woodwork pull request - keeping the author's credit while you complete it.
---

# Finishing someone else's PR

- Only when the author has stopped or agreed; say on their PR that you are taking it over.
- Cherry-pick their commits onto your branch from the latest `origin/develop`, so they stay the
  author of their work.
- Your commits that build on theirs carry a trailer with their GitHub noreply address:
  `Co-authored-by: <name> <id+login@users.noreply.github.com>` (the id:
  `gh api users/<login> --jq .id`). This noreply address is the one email allowed in a commit.
- The PR body credits them, `Builds on #N by <login>`; when yours is open, comment on theirs pointing to yours
  and close it, or ask them or a maintainer to close it if you can't.
- Then the usual rules: `.agents/skills/woodwork-contributing/SKILL.md`.
