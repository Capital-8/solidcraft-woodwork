---
name: woodwork-issues
description: Use when writing a new Woodwork issue or rewriting one into a spec - the template and the checks that make it buildable by a stranger without questions.
---

# Writing a Woodwork issue someone else can build

An issue is a spec for a stranger: a contributor builds it without asking anything. What goes
wrong otherwise: two texts that disagree, numbers without a direction, "decide in the PR", no
rule for old designs. Read the code the change touches (the files under "Where") first, so the
spec fits how the plugin works. Search open and closed issues for a duplicate before writing.

## Template

```
## What
One paragraph in a woodworker's words: what the user gets.

## Why
The real-world practice or problem, with a source (video timestamp, picture, book) when there is one.

## Behaviour
- Dialog: entry, field name and title, type, choices, default, when it is shown (visible-when),
  units. Setting or per-cabinet field? Both?
- Geometry with numbers: every size with its direction (high / deep / wide), where it sits
  (flush with what, offset from what), and a worked example (e.g. a 720 x 600 cabinet, 18 mm boards:
  the rail is 564 x 100 x 18 at z = 0).
- Refusals: which inputs are refused, and the exact message (naming the fix, e.g. "make it 720
  or 784 mm"). Snapped or refused, never "either".
- Edit, Apply settings, Match selected, Base, Worktop: what each does with it.
- Old designs: a cabinet made before this keeps its look (the default is the old behaviour),
  or say what changes on its next rebuild and why that is acceptable.

## Where
The files and functions it touches (src/..., plugin.json entry, docs/usage.md section).

## Out of scope
What this issue does not do, and the follow-up issue for it if one is wanted.

## Tests
Unit (what the command list must contain) and end-to-end (body names, counts, a measured size).
Cut list effect.
```

## Before posting, check
- **No open choices.** Not "A or B, decided in the PR", not "about 100 mm". Decide now or ask
  the author first; an issue with an open question gets the label `question`, not a claim.
- **One spec.** When a comment changes the design, edit the body so it stays the spec, and say
  "body updated" in the comment.
- **One feature.** Two features in one text are two issues.
- **Platform limits checked** (`docs/dev/plugin-platform.md`): no list fields, no stored values
  in dialogs, plugin storage holds only Woodwork settings (a cabinet remembers through component
  metadata), 256 commands and 30 s per run (job entries excepted), 64 KiB packed manifest. A spec that needs more says
  how it gets around it, or links the upstream SolidCraft issue that asks for it.
- **Words match the plugin**: the field titles and body names the dialog and cut list use.
- **The title says the behaviour**, not the topic: "Back rails: two 100 mm rails instead of a
  back panel", not "Back rails".
- Post the body from a file (`gh issue create --body-file`), then read it back.
