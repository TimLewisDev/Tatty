# What counts as true

## The order of trust

1. The code, on the branch the work starts from.
2. The documentation in the same repository.
3. The signed-off plan of the feature that is being built.

The first two say how things work today, and the code wins. The plan says what should
change next. Nothing else is evidence of how things work: not another plan, an old
conversation or memory. What gets built is always the engineer's decision.

## What a plan can be used for

A plan's Status line starts with one of four words:

| Status | Use it for |
|---|---|
| `Draft` | Discussion only. Nothing in it is agreed for other work |
| `Signed off` | What is intended. It isn't fact until it is built |
| `Shipped` | History. How it works now is in the code and its documentation |
| `Dropped` | History. What was merged before it was dropped is in the code |

A plan may build on another unfinished plan only if it has a `needs` row for it under
**Other Features** and that plan is `Signed off`. Every other unfinished plan is read
only for its list of files, its links, its status and its owner. Never plan or build
from a shipped or dropped one, nor from its full text in Git history.

## When the code and the documentation disagree

Correct a line that is obviously outdated. When it isn't clear which of the two is
meant, and it matters, ask.

- **While planning:** make the correction part of the feature's units. If the plan
  doesn't go ahead, tell the engineer what is outdated.
- **While building:** correct the lines that your unit makes untrue, also on a page your
  cards don't list, and say so in the pull request. Correct an older mistake only on a
  page you are already changing. Otherwise mention it.

## Writing documentation

- **In the code repository,** beside what is built. None of it goes into the plans
  repository.
- **Only the present.** Edit a replaced decision in place, with a line on why it is so
  now. Keep no log of old decisions.
- **Only the part you touch,** also where there is little or no documentation.
- **Written afresh,** in the product's own terms, never with a plan's text or codes.

## Design documents

Documents in `<project>/Design/` of the plans repository say what the product is meant
to be. They are written before the code, and are never evidence of how it works. If one
disagrees with a wish of the owner's, ask.

## The ideas list

Each project has one, `<project>/Ideas.md` in the plans repository. It holds wishes,
never facts about the code. An idea may start a plan, but check in the code whatever it
says about today.
