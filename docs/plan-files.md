# Plan files

Tatty keeps its plans in a private repository called `tatty-plans`, apart from
the code. This page describes what is in it, what each file may be used for, and
which script writes it. [How Tatty's skills work](skills.md) describes the
process around the files.

Plans have a repository of their own because the code may be public while the
plans are private, and because one place then holds the plans of every project.
The files are plain Markdown, so GitHub, Obsidian or any editor can show them.

## The layout

```text
tatty-plans/
  Recipe app/                              a project
    Ideas.md                               its ideas for later
    RCP-4 Shopping list/                   a feature
      RCP-4 Shopping list - Tech Plan.md
      RCP-4 Shopping list - Tech Proposals.md
      RCP-4 Shopping list - Challenges.md
      RCP-4 Shopping list - Task Breakdown.md
      RCP-4 Shopping list - Decisions.md
      .tt/                                 drafts and working files
```

| File | Holds |
|---|---|
| Tech Plan | What gets built and how, with its status, identifier, owner and revision |
| Tech Proposals | The options that were weighed for each decision, and the choice |
| Challenges | What the independent helper questioned, and what came of it |
| Task Breakdown | The units, what each waits for, their checks, and the go-ahead |
| Decisions | Where each decision of the plan lives now. Written just before shipping |
| `.tt/` | Unfinished parts, so that another thread can carry on |

Everything is saved to `main`, so there is one current version for every thread
to read. The formats are in
[`templates/`](../.claude/skills/tatty-common/templates).

## Identifiers

Every feature has an identifier such as `RCP-4`: two to five capital letters that
belong to its project, and a number. It is on the plan's **ID** line and at the
start of the folder's name.

- **It names a feature in public.** Pull requests carry it in place of the
  feature's name, which may be private.
- **It outlives the name.** A feature can be renamed and keeps its identifier.
- **It is never used twice.** A new feature gets its project's highest number plus
  one, and shipped and dropped features keep theirs.
  [`save-plan.sh`](../.claude/skills/tatty-common/scripts/save-plan.sh) refuses an
  identifier that is taken, and names the next free one.

## The owner

Two lines under the **ID** line say who decides about the plan and who approved
it:

```markdown
- **Owner:** robin (before: sam until 2026-03-02)
- **Signed off by:** robin, 2026-03-04T09:30:00Z
```

- **Owner** is a GitHub login, and is there from the first save. The part in
  brackets appears once the plan has changed hands, and lists every earlier owner
  with the day it ended. A change of owner doesn't undo the sign-off or raise the
  revision.
- **Signed off by** is added at sign-off, with the time in UTC.

A plan from before there were owners gets its Owner line with the next decision on
it. [What you decide](skills.md#what-you-decide) says what is the owner's to
decide.

## The four statuses

The plan's **Status** line starts with one of four words.

| Status | What it may be used for |
|---|---|
| `Draft` | Discussion. Nothing in it is agreed for other work |
| `Signed off` | What is intended. It becomes fact only once it is built |
| `Shipped` | History. The code and its documentation say how things work now |
| `Dropped` | History, with the reason. What was merged before that is in the code |

A signed-off plan can still change, but only through the planning skill. Each
change raises the plan's **Revision** and adds a row to its Change Log.

## The record

When a feature has shipped or been dropped, its plan is cut to a short record.
The record takes the plan's place under the same file name, and every other file
in the folder is removed. It says what shipped or was merged, when, where that is
documented, which pull requests it took, which checks were left unticked, and
where the full plan is in Git history.

The plan is cut because a finished one goes on looking true while the code moves
on, and a later search would find it. There is no archive folder for the same
reason. Nothing is lost: the full plan stays in Git history.

Before a feature ships, the Decisions file lists every decision with a link to
the code or documentation where it lives now, or the reason it ended. The plan
can't be cut while an entry is missing. A dropped feature needs no such list.

## The ideas list

Each project has one `Ideas.md`, with one idea on each line. Ideas are wishes,
never facts about the code. An idea leaves the list when a plan made from it is
signed off, so giving up a draft loses nothing. If a signed-off feature is
dropped, its idea goes back on the list unless you say otherwise.

One idea is one line, however long, so that two threads can add ideas at the same
moment and both are kept.

## Which script writes what

The scripts are in
[`tatty-common/scripts/`](../.claude/skills/tatty-common/scripts). Each explains
itself with `-h`.

| Script | Writes |
|---|---|
| `save-plan.sh` | Commits one feature's folder and the ideas list, and pushes them to `main`. It also renames features and gives out identifiers |
| `ship-plan.sh` | The Decisions file, and the record. It saves through `save-plan.sh` |
| `proposals.sh`, `challenges.sh`, `questions.sh` | The proposals, the challenges and the question lists, including your answers |
| `assemble.sh` | Puts a long document together from its parts in `.tt/` |
| `approval.sh` | A version of a plan that was approved on GitHub, with a line in its header on who approved it. It checks the approval first, and saves through `save-plan.sh` |
| `units.sh` | Nothing. It reads the breakdown and the pull requests from GitHub, and prints where each unit stands |

`save-plan.sh` is the only way a thread pushes to `main`. It never forces a push:
when another thread saved first, it puts its own commit on top of theirs, and it
stops if the two changed the same lines. The ideas list is the one file that it
settles by itself.

The desktop app reads these files too, and never writes them. See
[The desktop app](desktop-app.md).
