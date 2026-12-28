# Template: Task Breakdown

The final document is assembled from parts (see `skeleton.md` for the
manifest). Each part below ends with `<!-- tt:end -->` in the draft; the
marker is stripped when the document is built.

The **Go-ahead** line stays `not yet` until the engineer approves the build. It
then holds the date and their words: `- **Go-ahead:** <YYYY-MM-DD>, <login>:
"<their words>"`. The **Repo** line names the repository on GitHub, never a path
on one computer.

## `parts/00-header.md`

```markdown
<header or tag block matching sibling docs>

# <Feature>: Task Breakdown

- **Tech plan:** <link> (plan read: revision <N>, <YYYY-MM-DD>)
- **Also:** Tech Proposals <link> · Challenges <link>
- **Repo:** `<owner>/<name>` · base `<branch>`
- **Go-ahead:** not yet
- **Plan verified against:** `<base>` @ `<short sha>` on <YYYY-MM-DD>
- **Build check:** <how the agent builds or compile-checks, from the repo's instructions or the engineer; or "engineer only">
- **ID key:** <each prefix the plan uses and where it is defined>

## Overview
<Plain English, 3–6 sentences: what's being built, in what order, and when there
is first something to see.>
```

## `parts/10-work-units.md`

```markdown
## Work Units
| ID | After this unit you can… | Tasks | Validated by | Depends on |
|---|---|---|---|---|
```

**Depends on** holds what the unit waits for, separated by commas, or `—`: units of
this feature (`WU1`), a whole other feature (`ABC-2`), or one unit of another
feature (`ABC-2/WU3`). Never a range.

## `parts/20-task-map.md`

```markdown
## Task Map
| ID | Task | Executor | Depends on | Work unit | Plan step | Traces to |
|---|---|---|---|---|---|---|

<Which tasks can run in parallel within a unit, or "None: every unit runs its tasks in order.">

## Units and Tasks
```

## `parts/30-<WU>.md` and `parts/31-<WU>-<task>.md`

The unit block (`work-unit.md`), then its cards (`task-card.md`) in ID order.

## `parts/80-coverage.md`

```markdown
## Coverage
| Plan step | Tasks | Its "Done when" items validated in |
|---|---|---|

| Plan ID | Tasks |
|---|---|

| Affected file | Created / changed by |
|---|---|

Not covered by design: see the plan's Non-Goals (<link>).
```

## `parts/90-verification.md`

```markdown
## Plan Verification Notes
| Plan reference | Checked on `<base>` | Result | Resolution |
|---|---|---|---|
```
