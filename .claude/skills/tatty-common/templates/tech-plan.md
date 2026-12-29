# Template: Tech Plan

While the plan is a draft, its header has this Status line, these lines under it, and the
**Stages** table:

```markdown
- **Status:** Draft (not signed off; not for breakdown) · **Stage:** <stage> · **Next:** <the next step, in a few words>
- **ID:** <identifier>
- **Owner:** <login>
- **Repository:** `<owner>/<name>`
- **Claude Project:** [<name>](https://claude.ai/code/project/<id>) · [planning thread](https://claude.ai/code/project/<id>?thread=<id>)

**Stages** (draft only; removed at sign-off)

| Stage | Status | Output | Challenges |
|---|---|---|---|
| Requirements | Not started | Requirements (`R`) | |
| Scope & Constraints | Not started | Scope / Non-Goals (`S`), Constraints (`C`) | |
| Approach | Not started | Chosen Approach (`A`), Rejected Alternatives | |
| Technical Design | Not started | Repo Facts, `CD`/`NB`, Implementation Plan | |
| Whole plan | Not started | the whole draft | |
| Sign-off | Not started | signed-off plan (with In short), the ideas list | — |
```

- **Stage statuses:** `Not started` · `In progress` · `Challenge pending` · `Closed` ·
  `Reopened` · `Skipped`. The Challenges cell links the section in the Challenges document.
- **ID, Owner and Repository** are there from the first save. `owners.md` has the exact
  form of the Owner line. `save-plan.sh --next-id` gives the next free identifier.
- **Claude Project** names the project and the thread that plan the feature, also from the
  first save. `owners.md`, "The Claude Project", says who writes it, and what to leave out.
- **The section headings** below are there from the first save too, empty. **In short**
  holds only `_(written at sign-off)_` until then.

If the project asks for a second approval, these lines can be in the header too.
`second-approval.md` says how each gets there.

```markdown
- **Status:** Draft (waiting for approval; not for breakdown) · **Stage:** Second approval · **Next:** the approval on GitHub
- **Waiting for approval:** [#<n>](<link>) · revision <N> · holds WU3, WU5
- **Approved by:** <login>, <YYYY-MM-DDTHH:MM:SSZ>, revision <N>, [#<n>](<link>) at `<short sha>`
```

- **The Status** is only for a new plan, from the owner's sign-off until the approval. The
  Signed off by line is there from then on too.
- **Waiting for approval** is there while a version waits, on `main` and in that version,
  under the Signed off by line. `revision` is the version's own. `holds` names the units
  that a change holds back, separated by commas. Leave out ` · holds …` when there are
  none, as for a new plan.
- **Approved by** is written by `approval.sh apply`, and never by hand.

The signed-off plan:

```markdown
<header or tag block matching sibling docs>

# <Feature>: Tech Plan

- **Status:** Signed off <YYYY-MM-DD> · **Revision:** 1 (see Change Log)
- **ID:** <identifier>
- **Owner:** <login>
- **Signed off by:** <login>, <YYYY-MM-DDTHH:MM:SSZ>
- **Idea:** <the line taken off the ideas list; omit if there was none>
- **Tech Proposals:** <link> · **Ideas left for later:** <link to the project's Ideas.md; omit if this plan added none>
- **Challenges:** <link>
- **Ticket:** <issue key; omit this line if there isn't one>
- **Repository:** `<owner>/<name>`
- **Claude Project:** [<name>](https://claude.ai/code/project/<id>) · [planning thread](https://claude.ai/code/project/<id>?thread=<id>)
- **Base branch:** `<base>` · **Verified against:** `<base>` @ `<short sha>` on <YYYY-MM-DD>
- **ID key:** `R` Requirements · `A` Chosen Approach · `S` Scope / Non-Goals · `C` Constraints · `CD` Resolved Critical Decisions · `NB` Non-Blocking Review Items · `P` Tech Proposals · `CH` Challenges · `§N` Implementation Plan step N

**Context.** <What is being built, for whom, and why now. Links to parent
documents.>

## In short
<Written at sign-off. One paragraph, 3–5 sentences in plain words: what is
being built, for whom, what it lets them do, and the overall approach. It
summarises the plan and adds, infers and reinterprets nothing. It ends with the
IDs it covers, once, in parentheses.> (<IDs>)

---

## Requirements
### <short group heading>
- **R1:** <agreed statement> ^r1

## Chosen Approach
- **A1:** <agreed statement> (P1) ^a1

**Implied consequences, agreed:** <if any>

## Rejected Alternatives
| Alternative | Why rejected | Proposal |
|---|---|---|

## Scope / Non-Goals
**In scope:** <IDs, with a one-line summary>

**Not in scope:**
- **S1:** <statement> ^s1
  - Why: <reason>

## Other Features
| Feature | Link | Files or reason |
|---|---|---|
| ABC-2 | needs | <what this feature needs from it> |
| ABC-5 | after | `<path>`, `<path>` |
| ABC-6 | beside | `<path>` |
| ABC-7 | undecided | `<path>` · asked: ABC-7 goes after this one |

## Constraints
### <short group heading>
- **C1:** <statement> ^c1

## Repo Facts Verified
Checked on `<base>` @ `<short sha>` on <YYYY-MM-DD>. Paths are relative to the repo root.
- <fact>: `<path>:<lines>`

## Resolved Critical Decisions
| # | Decision | Outcome | Proposal |
|---|---|---|---|

## Non-Blocking Review Items
| # | Item | Applied in plan | Alternative | Proposal |
|---|---|---|---|---|

## Architectural Pressure Points
| Area | Pressure | Handling |
|---|---|---|

## Implementation Plan
**Prerequisites:** <ticket, branch, setup, or "none">

<Step order, and which steps can run in parallel.>

### §1. <title>
**Files:**
- new `<path>`: <purpose>
- change `<path>`: <what changes>

**Work:** <signatures, constants, snippets, precedent `path:line`>

**Done when:**
- <observable check> (<IDs it proves>)

## Affected Files
| File | Status | Assembly / area |
|---|---|---|
| `<path>` | new · changed · **unchanged** | |

## Open Items (don't block)
- <item, or "None">

## Change Log
| Rev | Date | Change | IDs | Source |
|---|---|---|---|---|
| 1 | <YYYY-MM-DD> | Signed off | — | planning thread |
```

**Other Features** has one row for each link to another feature. Keep the column
names and the four words exactly as they are, because they are read by machine.

| Link | Means | Third cell |
|---|---|---|
| `needs` | This feature waits for the other one, or for a unit of it | The reason |
| `after` | They clash, and this one waits | The files |
| `beside` | They clash, and both go ahead | The files |
| `undecided` | They clash, and nobody has answered yet | The files, and the order that was asked for, if any |

- Two features clash when both change the same file in the same repository.
  Documentation that both change is no clash.
- The first cell is the other feature's identifier alone, because a name can
  change. Which units wait is in the breakdown.
- An `undecided` row settles nothing for its files. An `after` or `beside` row in
  either plan wins over it for the files that it names, and the `undecided` row is
  removed when its plan is saved next.
- `· asked: …` is there only if an owner has asked for an order. It reads
  `ABC-7 goes after this one` or `this one goes after ABC-7`.
- A feature can have a `needs` row and a clash row. Two clash rows for one feature
  name different files.
- A plan without links leaves the table empty.
