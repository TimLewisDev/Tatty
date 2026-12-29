---
name: tatty-common
description: >
  Shared rules, document templates and helper scripts used by the other tatty-*
  skills. Not run directly: the other skills read the rules and call scripts/
  from here.
user-invocable: false
disable-model-invocation: true
---

# tatty-common

Support files for the `tatty-*` skills. Nothing here runs on its own. The files
started as copies from
[Tims-AI-Toolbox](https://github.com/TimLewisDev/Tims-AI-Toolbox) at `36bfa8c`;
later fixes there are not carried over automatically.

## Rules

Each rule stands in one place. The skills say which of these to read, and when.

| File | Holds |
|---|---|
| [`orchestration.md`](orchestration.md) | How to ask the engineer, drafts on disk, helpers, and Git |
| [`source-of-truth.md`](source-of-truth.md) | What counts as true, and what an old plan can be used for |
| [`owners.md`](owners.md) | What only a plan's owner decides, what Claude settles itself, and how someone takes a plan over |
| [`second-approval.md`](second-approval.md) | Only for projects that ask for a second approval |
| [`planning-rules.md`](planning-rules.md) | Writing a plan: IDs, choices, proposals and challenges |
| [`other-features.md`](other-features.md) | Only when a plan needs or clashes with another feature |
| [`breakdown-rules.md`](breakdown-rules.md) | What makes a good task and a good unit |
| [`subagent-rules.md`](subagent-rules.md) | The only rules a helper needs |

## Templates

| Template | For |
|---|---|
| `templates/tech-plan.md` | The plan, from draft to signed off |
| `templates/proposals.md` | The options weighed for each decision |
| `templates/challenges.md` | What each challenge attacked, and what came of it |
| `templates/ideas.md` | A project's list of ideas for later |
| `templates/record.md` | What stays of a plan once its feature has shipped or been dropped |
| `templates/skeleton.md` | The breakdown before its cards are written |
| `templates/task-breakdown.md` | The breakdown's header, tables and coverage |
| `templates/work-unit.md` | One unit's block |
| `templates/task-card.md` | One task's card |

## Scripts

Run them as `bash "<this folder>/scripts/<name>.sh" …`. Each prints its usage with `-h`.
They need only bash, git and standard tools; `approval.sh`, `features.sh`, `ship-plan.sh`
and `units.sh` also need GitHub's `gh`, which cloud threads have.

| Script | Use |
|---|---|
| `plans-repo.sh` | Which plans repository this thread works with, and its checkout. The other scripts ask it |
| `save-plan.sh` | The only way a thread pushes to `main` of the plans repository. Also renames a feature and gives the next free identifier |
| `plan-check.sh` | Check a finished plan. `save-plan.sh` runs it at the sign-off |
| `proposals.sh`, `challenges.sh`, `questions.sh` | The only writers of those three documents. `decide.sh` lists what is open in all of them, and `decide-lib.sh` is shared by them |
| `features.sh` | Compare the plans: clashes, links, who waits for a feature, and an overview |
| `units.sh` | Where each unit stands, read from GitHub |
| `approval.sh` | The second approval: its setting, whether one counts, and putting a version into effect |
| `ship-plan.sh` | A finished plan's list of decisions, and cutting the plan to its record |
| `ids.sh`, `donewhen.sh`, `md-section.sh` | Read a document: its IDs, its "Done when" checks, one section |
| `verify-refs.sh`, `check-planning-ids.sh` | Check a document's file references, and code for planning IDs |
| `skeleton-tsv.sh`, `skeleton-check.sh`, `skeleton-render.sh`, `card-scaffold.sh`, `coverage.sh`, `assemble.sh` | Build a breakdown from its skeleton and parts |
| `run-checks.sh` | Run a unit's `checks` block and save the results |

Exit codes: `0` clean, `1` findings (or nothing found), `2` usage or environment error.
