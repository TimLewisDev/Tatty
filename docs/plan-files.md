# Plan files

Tatty keeps a product's plans in a private repository of their own, apart from
the code. This page describes what is in it, what each file may be used for, and
which script writes it. [How Tatty's skills work](skills.md) describes the
process around the files.

Plans have a repository of their own because the code may be public while the
plans are private, and because one place then holds all the plans of the product,
also if its code is in several repositories.
The files are plain Markdown, so GitHub, Obsidian or any editor can show them.

## One repository for each product

**A product is what gets built in the end,** with its own code and its own plans. **A
project is always a Claude project,** in which you work on a feature or a goal of a product.

Each product has its own plans repository, so that only the people who work on the
product can read its plans. Its name ends in `-plans`, such as `recipe-app-plans`, and
any account or organization can own it. The plans for Tatty itself are in one called
`tatty-plans`.

The skills find it by that ending, among the repositories of the Claude project.
[`plans-repo.sh`](../.claude/skills/tatty-common/scripts/plans-repo.sh) does this for
all of them. If the Claude project has no such repository, or more than one, Claude
names what it found and saves nothing, because it can't tell which one you mean. A code repository
shouldn't have a name with that ending.

## The layout

```text
recipe-app-plans/
  Recipe app/                              the product
    Ideas.md                               its ideas for later
    Settings.md                            whether its plans need a second approval
    Design/                                what the product is meant to be
      Vision.md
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
| Tech Proposals | The options that were weighed for the approach and for each choice of the owner's, and the outcome |
| Challenges | What the independent helper questioned, what came of it, and whether Claude or the owner settled it |
| Task Breakdown | The units, what each waits for, their checks, and the go-ahead |
| Decisions | Where each decision of the plan lives now. Written just before shipping |
| `.tt/` | Unfinished parts, so that another thread can carry on |
| `Design/` | The product's [design documents](#design-documents). It belongs to no feature |

A plans repository usually has one product folder. It can have several, and then the
scripts read all of them.

What counts is on `main`, so there is one current version for every thread to read.
Drafts are saved there too. Only a finished version that waits for a second approval
is somewhere else: on a branch, in a pull request. The formats are in
[`templates/`](../.claude/skills/tatty-common/templates).

## Identifiers

Every feature has an identifier such as `RCP-4`: two to five capital letters that
belong to its product, and a number. It is on the plan's **ID** line and at the
start of the folder's name.

- **It names a feature in public.** Pull requests carry it in place of the
  feature's name, which may be private.
- **It outlives the name.** A feature can be renamed and keeps its identifier.
- **It is never used twice.** A new feature gets its product's highest number plus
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

## The Claude Project

A line under the **Repository** line names the Claude Project in which the feature is
planned and built, and the thread that plans it:

```markdown
- **Claude Project:** [Recipe app](https://claude.ai/code/project/chan_01AB) · [planning thread](https://claude.ai/code/project/chan_01AB?thread=cmsg_01CD)
```

- **You never have to write it.** The planning thread does, from the first save on, and
  corrects it when another thread of the same project carries on. That needs no new
  revision, also in a signed-off plan.
- **It names another project only once you have moved the feature there.**
  [One project or several](project-setup.md#one-project-or-several) says how.
- **It is about the owner's projects,** because a Claude project belongs to one person. When
  the plan gets a new owner, the line names their project, or is taken out until a thread of
  theirs works on the plan.
- **While a version waits for a second approval,** the line stays as it is, unless the
  owner changes, because an edit of the plan would undo the approval.
- **Part of it can be missing.** A thread that doesn't know its own address leaves out the
  second link, or the whole line. Older plans without the line stay valid, and get it the
  next time their planning goes on.

[`owners.md`](../.claude/skills/tatty-common/owners.md) has the rules.

## Links to other features

A line in the plan's header names the GitHub repository whose code the plan
changes. It is there from the first save:

```markdown
- **Repository:** `acme/recipe-app`
```

The section **Other Features** says how the plan relates to features that aren't
finished yet. Two features clash when both change the same file in the same
repository. Documentation that both change is no clash.
[`features.sh`](../.claude/skills/tatty-common/scripts/features.sh) finds the clashes
by comparing the lists of files in the plans.

```markdown
## Other Features
| Feature | Link | Files or reason |
|---|---|---|
| RCP-2 | needs | The list of ingredients that it adds to each recipe |
| RCP-5 | after | `src/list.js`, `src/store.js` |
| RCP-6 | beside | `src/settings.js` |
| RCP-7 | undecided | `src/print.js` · asked: RCP-7 goes after this one |
```

| Link | Means |
|---|---|
| `needs` | This feature can't do without the other one, or a part of it, and waits for it. The last cell says why |
| `after` | The two clash, and this feature waits for the other one |
| `beside` | The two clash, and both go ahead anyway |
| `undecided` | The two clash, and nobody has decided yet. If an owner has asked for an order, it follows after `asked:` |

- **One answer holds for both features.** An `after` or `beside` row in either plan
  settles the files that it names, also if the other plan still says `undecided`.
- **Only the identifier is given,** because a feature can be renamed.
- **Older plans need no change.** A plan without the line or the section stays
  valid, and has no links of its own. A clash that another plan names still counts for
  both.

## The second approval

`Settings.md` is there only if the product's second approval was ever turned on. It
says whether it is on, and who changed that last:

```markdown
- **Second approval:** on · changed by robin, 2026-03-01T08:00:00Z
```

[`approval.sh`](../.claude/skills/tatty-common/scripts/approval.sh) writes it. A
product without the file has the second approval off. If the line can't be read, the
scripts stop with an error and don't take it as off.

While a version waits, the plan on `main` has a line that links its pull request:

```markdown
- **Waiting for approval:** [#12](https://github.com/acme/recipe-app-plans/pull/12) · revision 2 · holds WU3, WU5
```

- **A new plan** stays a `Draft` on `main`, and its Status says that it waits for
  approval. The line has no `holds`.
- **A change** leaves the signed-off plan on `main` in force. The units after `holds`
  can't be handed over until the change is in effect or given up.

Once it is approved, the version replaces the plan on `main`, and a new line under
**Signed off by** takes the place of the waiting one. It names the approver, the
time, the revision, the pull request and the commit that was approved:

```markdown
- **Approved by:** kim, 2026-03-05T10:15:00Z, revision 2, [#12](https://github.com/acme/recipe-app-plans/pull/12) at `1a2b3c4`
```

[How the second approval works](skills.md#the-second-approval) has the reasons.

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
can't be cut while an entry is missing, or while a change to it waits for approval.
A dropped feature needs no such list.

## The ideas list

Each product has one `Ideas.md`, with one idea on each line. Ideas are wishes,
never facts about the code. An idea leaves the list when a plan made from it is
signed off, or with a second approval, when the approved plan takes effect. So
giving up a draft loses nothing. If a signed-off feature is
dropped, its idea goes back on the list unless you say otherwise.

One idea is one line, however long, so that two threads can add ideas at the same
moment and both are kept.

## Design documents

The Markdown files in a product's `Design/` folder say what the product is meant to be,
such as a vision or how a screen should look. You write them yourself, or ask a thread to.
Claude writes one only when you ask for it. The folder has no folders in it.

Claude reads the ones that a new feature touches before it plans that feature, and says
which it read. They are written before the code, so they are never evidence of how the
product works today. What is built is documented in the code repository, beside the code.

## Which script writes what

The scripts are in
[`tatty-common/scripts/`](../.claude/skills/tatty-common/scripts). Each explains
itself with `-h`.

| Script | Writes |
|---|---|
| `save-plan.sh` | Commits one feature's folder and the ideas list, or a product's settings, or one document in its `Design/` folder, and pushes them to `main`. It also renames features and gives out identifiers. It refuses a first sign-off that lacks the second approval its product asks for, or in which `plan-check.sh` finds a problem |
| `ship-plan.sh` | The Decisions file, and the record. It saves through `save-plan.sh` |
| `proposals.sh`, `challenges.sh`, `questions.sh` | The proposals, the challenges and the question lists, including your answers |
| `assemble.sh` | Puts a long document together from its parts in `.tt/` |
| `approval.sh` | A product's `Settings.md`, and a version of a plan that was approved on GitHub, with a line in its header on who approved it. It checks the approval first, and saves through `save-plan.sh` |
| `plan-check.sh` | Nothing. It checks a finished plan for what a script can see, such as a step without a check |
| `plans-repo.sh` | Nothing. It finds the plans repository of the Claude project, for the skills and the other scripts |
| `units.sh` | Nothing. It reads the breakdown and the pull requests from GitHub, and prints where each unit stands |
| `features.sh` | Nothing. It reads the plans from `main`, apart from one that is being checked before it is saved, and finds features that change the same files and links that lead nowhere. It also lists who waits for a feature, and prints an overview |

`save-plan.sh` is the only way a thread pushes to `main`. It never forces a push:
when another thread saved first, it puts its own commit on top of theirs, and it
stops if the two changed the same lines. The ideas list is the one file that it
settles by itself.

The desktop app reads these files too, and never writes them. From the breakdown it
takes the units, to show how far each feature is. See
[The desktop app](desktop-app.md).
