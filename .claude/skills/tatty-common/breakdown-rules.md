# Breakdown rules

Shared by the skill that splits a plan into units and the skill that builds
one. Read only the sections you need
(`md-section.sh get <common>/breakdown-rules.md "## <heading>"`). `<common>` is
the `tatty-common` folder.

## Authority order

1. Existing codebase, on the plan's base branch
2. The documentation in its repository
3. Explicit engineer instructions
4. The Tech Plan
5. The Task Breakdown

The first two only say how things are today. What gets built is the engineer's
decision, as the plan records it. [`source-of-truth.md`](source-of-truth.md) has
the rules, and what to do when the code and its documentation disagree.

A card never overrides the plan. If a card and the plan disagree, the plan
wins. If the plan and the codebase disagree, escalate a Critical Decision. Only
the planning thread changes the plan or the breakdown (see "Changing the
breakdown"). Putting a version into effect that was approved on GitHub is no such
change, and any thread may do it ([`owners.md`](owners.md), "Put it into effect").

## The breakdown and progress

| What | Where | Changes |
|---|---|---|
| **Task Breakdown** | beside the plan, `<Prefix> - Task Breakdown.md` | rarely, only through the planning thread |
| **Progress** | the build repository's pull requests | by itself, as they are opened and merged |

No document records progress. Each unit is built in one pull request, whose
description names the unit and the plan revision it was built from, on a line of
its own:

`Tatty-Unit: <identifier> <unit> r<revision>`

The identifier is the feature's own, such as `ABC-4`. Only a feature whose folder
name has none is named as `<project>/<folder>` instead.

| State | Meaning |
|---|---|
| Done | Its pull request is merged |
| Out of date | Its pull request is open, but names an older revision than the unit needs |
| Building | Its pull request is an open draft |
| In review | Its pull request is open and ready |
| Ready | No pull request, the go-ahead is given, every unit it depends on is done, and every wait for another feature is over |
| Waiting | Anything else, also a unit that waits for another feature, or that a waiting change to the plan holds back |

A unit can wait for a whole other feature (`ABC-2`) or for one unit of it
(`ABC-2/WU3`). The whole feature is there once all its units are merged or it has
shipped, and the one unit once it is merged. `units.sh` says which feature or unit
is still missing, and where that one stands. `units.sh -h` says what happens when
the other feature is dropped.

The breakdown's header holds the build repository as `<owner>/<name>`, never a
path on one computer, and the **Go-ahead** line: `not yet` until the engineer
approves the build, then the date and their words. One go-ahead covers every
unit. Each unit's table has a **Needs revision** number, the oldest plan
revision it may be built from.

Match the sibling documents' conventions: header or tag block, and link style
(Obsidian `[[wiki-links]]` in a vault, relative Markdown links elsewhere).

## Tasks and work units

There are two levels, and they have different jobs:

- A **task** is the unit of *implementation*. Tasks carry **no validation**. A
  task is finished when its Steps are done.
- A **work unit** is the unit of *validation* and of review: a group of
  consecutive tasks, built by one thread in one pull request, whose results are
  tested together. **All checks happen at work-unit level**, once every task in
  the unit is finished. That includes compile checks, test runs, checks in the
  running app or a tool, and the plan's "Done when" items.

### What "atomic" means for a task

A task is atomic when **all** of these hold:

- **One concern.** It can be stated in one sentence without "and also".
- **One reviewable change.** Its diff can be reviewed in one sitting.
- **Written to leave the project whole.** The code compiles afterwards and
  nothing that worked before breaks. No task needs a later task in order to
  compile. (This is confirmed when the unit is checked, not per task.)
- **Self-contained.** Someone given only the card, plus the files under "Read
  first", can do it without reading the rest of the breakdown.
- **One executor.** Agent work and work that needs a human in a tool are
  separate tasks.
- **No open design choices.** Everything a design choice needs is decided in
  the plan or on the card. If it isn't, escalate before writing the card.

Split a plan step into several tasks when it creates a contract and its
consumers that can compile in stages; mixes code with content authored in a
tool; spans more than one module or assembly; or wouldn't fit in one review.
Don't split when the pieces can't compile apart, or the split just mirrors files
one-to-one with no gain in reviewability. A task whose output can only be
observed through a later task belongs in the same work unit as that later task.

### What makes a good work unit

- **One pull request.** Small enough to review and merge in one go.
- **Testable as a whole.** Every one of its checks can be run once its last
  task is finished, without any task from a later unit.
- **Complete for its checks.** Every task its checks need is in this unit or in
  one it depends on.
- **Leaves the project whole.** After its last task the code compiles and
  nothing that worked before is broken.
- **Something to notice.** Its outcome can be described to a non-technical
  reader as "after this unit you can…".
- **Traceable failures.** Prefer 2–5 tasks; a single-task unit is fine when that
  task is testable alone.
- **Consecutive.** Its tasks are consecutive in ID order, and every task
  belongs to exactly one unit.
- **No shared files with a unit built at the same time.** If two units change
  the same file, make one depend on the other. Otherwise prefer units that can
  be built side by side. Documentation is the exception (`README.md`,
  `CLAUDE.md`, `AGENTS.md` and anything in a `docs/` folder): units may share a
  page, and the one merged second settles a clash.
- **Documents what it changes.** A unit's pull request also updates the
  documentation that the unit makes untrue.

**A feature has exactly one last unit**, which every other unit comes before,
directly or through others. Add a small closing unit if there is none. The last
one also accounts for every decision in the plan, so that the plan can be cut
once it is merged.

Draw unit boundaries where the engineer would naturally stop to test. Group
checks that need the same engineer action into the same unit.

## Executors

| Executor | Use for | While building |
|---|---|---|
| **Agent** | Code and text files the agent can write. | The building thread does it itself. |
| **Engineer** | Work that must be done in a tool (an editor, a designer tool, an admin console), and anything the plan or the repository's instructions say must not be hand-edited. | The thread gives the card's Steps as a list, waits, and carries on from what the engineer reports. |

| Validated by | Use when |
|---|---|
| **Agent** | Every check can be run by the agent (a build or compile check, a search, reading a file). |
| **Agent + Engineer** | At least one check needs the engineer (behaviour seen in the running app or a tool). The agent runs its checks first, then lists the rest in the pull request as boxes to tick before merging. |

**The repository's rules decide executors and validation.** Read its agent
instructions (`AGENTS.md`, `CLAUDE.md` or equivalent) before deciding either.
Where they cover something below, they win over these defaults:

- **Tool-managed files.** Files a tool generates or owns are authored in that
  tool, so authoring them is an **Engineer** task unless the plan and the
  engineer explicitly say otherwise. The agent never writes generated files.
- **Build and compile checks.** Find out how the agent can build or
  compile-check the code in a cloud thread, and what needs a human. If the
  repository's instructions don't say, ask the engineer once, and record the
  answer in the breakdown's header (**Build check**).
- **Things that must arrive together.** If the build ignores something until
  another piece exists, create them in the same task, or at least the same
  unit.
- **Git.** Follow the repository's rules for branch names, commit messages and
  pull request descriptions.

## The plain-English summary

Every work unit and every task card opens with **In plain English**, written
for a non-technical colleague such as a producer or designer:

- 2–4 short sentences. For a task: what it adds or changes and why it's
  needed. For a unit: what someone can do or see once it's built. If nothing is
  visible yet, say so and say what it makes possible.
- No code names, file paths, class names or acronyms. If a term can't be
  avoided, explain it in the same sentence.
- Describe outcomes, not mechanics.

Good: *"Adds the place where each user's saved filters are kept, so they're
still there next time the app opens. Nothing is visible yet; a later task adds
the screen that uses them."*

Bad: *"Implements `FilterStore` with `Load`/`Save` over a
`Dictionary<string, FilterSet>` serialised to JSON."*

## Changing the breakdown

Once the go-ahead is given, only the planning thread changes the breakdown, and
always together with the plan. A building thread that finds something wrong
stops, asks in its own thread with a recommendation, and carries on when the
new revision is saved.

- IDs are stable. Never renumber or reuse a task or unit ID.
- Split a task into `T07a`, `T07b`. Give a new task the next unused number and
  place it in the Task Map by dependency and in its unit.
- Mark a removed task `Dropped` with the reason. Never delete a card.
- When a plan revision changes a unit that is not merged, raise its **Needs
  revision** to the new number. Leave every other unit's number alone.
- **Never reopen a merged unit.** What it now lacks becomes a new unit, with its
  own dependencies.
- Edit only the affected cards and rows (`md-section.sh get` to read them);
  never rewrite the whole breakdown.
- A changed path or line reference that does not alter the work needs no new
  revision. The building thread uses the right one and says so in its pull
  request.

## Critical Decisions

Escalate when:

- the plan conflicts with the codebase on its base branch;
- a plan step can't be made atomic without choosing between designs;
- the plan is ambiguous in a way that changes a task's content, boundary or
  order;
- a plan "Done when" item can't be met as written by any unit;
- a helper returns an escalation of type `blocking` or `question`;
- anything on the planning protocol's Critical Decisions list comes up.

Placing a plan check on a later unit than its plan step, because that's where
it can first be observed, is normal grouping, not a Critical Decision.

A Blocking Decision stops the unit it affects; the other units carry on. A
Non-Blocking Review Item is named in the pull request and work continues.
Present a decision with `<common>/templates/critical-decision.md`. The planning
thread records the answer in the plan.

## Shared guardrails

- Slice the design; never change it.
- Never make things up. Every card and unit detail traces to the plan or to
  code verified on the base branch. Unknowns become questions.
- Check only at work-unit level, and never call a single task done on its own.
- If a check fails, fix it in the same unit and run all of the unit's checks
  again. Report what failed and what is still not done.
- Keep planning IDs out of code: never put them in a snippet's code comments on
  a card, and never write them while building. `check-planning-ids.sh` finds
  them.
- Git follows `orchestration.md`, "Git": a thread commits to its own branch and
  opens its pull request, and never merges one. The engineer's merge is their
  approval, unless they allowed automatic merging; boxes left unticked are reported as not done.
- Never copy plan text or a private project's name into a public repository or
  its pull requests.
