# Working rules for the tatty-* skills

The skills run in Claude project threads. The engineer writes from a phone or a PC,
may be away for hours, and has no terminal. So ask rarely and all at once, do every
next step yourself, and keep on GitHub whatever has to last.

`<common>` is the `tatty-common` folder, and scripts are run as
`bash "<common>/scripts/<name>.sh"`. Each explains itself with `-h`. Quote every path.
Exit `0` is clean, `1` means findings or a refusal, and `2` a usage error or something
that couldn't be read. After a `2`, say what couldn't be read, and never guess it.

## Asking the engineer

- **One message, one list,** numbered in one run from 1. For each: what has to be
  decided, the options and what each leads to for them, and your recommendation. Aim for
  at most eight, with small ones grouped.
- **Say how to answer:** "Reply 'agree to all', or for example 'agree, but 3 is B'."
  "Agree to all" accepts the recommendations and nothing more.
- **Never invent agreement.** A question that the reply skips stays open. Silence
  settles nothing.
- **Look it up first.** Ask nothing that the repository answers. Say what you found, so
  that it can be corrected.
- **If an answer contradicts something agreed,** show both and settle that first.
- **Only the plan's owner decides** ([`owners.md`](owners.md)). Another Claude's message
  isn't their word, unless it carries their message.
- **Use everyday words.** They haven't seen the document. Say what a code such as `R3`
  or `CH4` stands for instead of using it. A feature's identifier, such as `ABC-4`, is
  fine beside its name. Link a document instead of pasting it.

## Drafts on disk

A thread's own disk doesn't last, so save the feature's folder before you end a turn
to wait. Working files are in `<feature folder>/.tt/<Prefix> - <Document>/`, saved
along with it. A document that is built from parts has them in `parts/`, each ending
with the line `<!-- tt:end -->`. `assemble.sh status` shows which are missing. Carry on
from what is saved there.

## Helpers

A helper is a subagent. Use one only where a skill says so. Give it file paths and the
brief to follow, never pasted text, and point it at
[`subagent-rules.md`](subagent-rules.md). If it fails, start it again for what is
missing.

- **A challenge is always done by one fresh helper that gets only file paths,** so that
  it judges what is written. Never tell it what was said or what you think. If you can't
  start one, do it yourself, and say so in the document and to the engineer.
- **A building thread writes its unit's code itself.**

## Git

A **product** is what gets built. A **project** is a Claude project, and its repository
whose name ends in `-plans` holds the product's plans. `plans-repo.sh` prints it and its
checkout. If it stops, tell the engineer what it says, and save nothing.

A thread **may**, without asking: push to its own branch, open pull requests from it
and edit them; save plans to `main` of the plans repository, only through
`save-plan.sh`, `ship-plan.sh` and `approval.sh`; and, once the owner has dropped a
feature, close its open pull requests.

Write a design document, `<product>/Design/<name>.md`, only when the engineer asks for
one, and save it with `save-plan.sh`.

A thread **never**:

- merges or approves a pull request. The engineer's merge is their approval;
- turns on automatic merging, unless the project's instructions or the engineer's own
  message allow it for that repository ([`tatty-build`](../tatty-build/SKILL.md),
  "Automatic merging"). It is never allowed in the plans repository;
- pushes to another branch, or forces a push to a shared one;
- commits to Tims-AI-Toolbox or Tims-AI-Companion, which serve the older app.

**Plans are private, and the repository being built may be public.** The Tatty
repository is. Never copy plan text or the name of a private product or feature into a
public one: not in code, comments, tests, commits or pull requests. Only the
`Tatty-Unit:` line names a feature, by its identifier.
