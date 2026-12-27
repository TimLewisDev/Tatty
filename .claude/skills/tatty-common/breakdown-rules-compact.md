# Mandatory breakdown and building rules

The short, working version for the skills that split a plan and build it.
`breakdown-rules.md` is the longer reference.

## Authority

1. Existing codebase at the plan's base revision.
2. The documentation in its repository.
3. Explicit engineer instructions.
4. Tech Plan.
5. Task Breakdown.

The first two only say how things are today; the engineer decides what gets
built. `source-of-truth.md` has the rules.

A card never overrides the plan. A conflict between plan and code is a Critical
Decision.

## Tasks and work units

- A task has one concern, one executor and no open design choice.
- A work unit is a group of consecutive tasks, one pull request, and the level
  at which everything is checked.
- A unit contains everything its checks need and leaves the project whole.
- Two units that change the same file depend on one another. They may share a
  documentation page: the one merged second settles a clash.
- A feature has exactly one last unit, which every other unit comes before.

## Building

- One thread builds one unit, and writes the code itself, in task order.
- Progress is worked out from the pull requests. Nothing else records it.
- The pull request names its unit: `Tatty-Unit: <identifier> <unit> r<revision>`.
- Touch only the files on the cards, and the documentation lines that the unit
  makes untrue. Keep planning IDs out of code.
- A failed check is fixed in the same unit, and the whole unit is checked again.
- Before marking the pull request ready, fetch the plan again and compare the
  unit's `Needs revision` with the revision that was built.

## Escalation

- Stop on anything unsettled that changes scope, contracts, task boundaries,
  order, checks or design. Ask in the thread, with a recommendation. Other
  units carry on.
- Only the planning thread changes a signed-off plan or its breakdown. There are
  two exceptions: a thread that plans or splits the feature may write the plan's
  Owner line, and any thread may put an approved version into effect with
  `approval.sh apply` (`owners.md`).
- Do not delete or renumber recorded IDs, and never reopen a merged unit.

## Safety

- Slice the approved design; do not redesign it.
- Do not make up missing facts.
- A thread commits to its own branch, pushes it and opens its pull request. It
  never merges one and never pushes to another branch, except to save a
  feature's folder or the ideas list to the plans repository with
  `save-plan.sh`, or to put an approved version of a plan into effect.
- Never copy plan text or a private project's name into a public repository or
  its pull requests.
- Do not start building before the breakdown has a dated go-ahead.
