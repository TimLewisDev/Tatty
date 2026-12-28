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

- [`orchestration.md`](orchestration.md): output size, drafts on disk, helpers,
  Git, and how to ask the engineer. Read it before running a skill.
- [`source-of-truth.md`](source-of-truth.md): what counts as true, and what an
  old plan can be used for.
- [`owners.md`](owners.md): who owns a plan, what only they decide, how
  someone takes over, and how a second approval works.
- [`planning-rules.md`](planning-rules.md): the short, mandatory planning rules.
  [`planning-protocol.md`](planning-protocol.md) is the longer reference.
- [`breakdown-rules-compact.md`](breakdown-rules-compact.md): the short,
  mandatory rules for splitting and building a plan.
  [`breakdown-rules.md`](breakdown-rules.md) is the longer reference.
- [`question-lists.md`](question-lists.md): how to record and ask a list of
  questions.
- [`subagent-rules.md`](subagent-rules.md): the only rules a helper needs.

## Templates

| Template | For |
|---|---|
| `templates/tech-plan.md` | The plan, from draft to signed off |
| `templates/proposals.md` | The options weighed for each decision |
| `templates/challenges.md` | What each stage's challenger attacked, and the outcome |
| `templates/ideas.md` | A project's list of ideas for later |
| `templates/record.md` | What stays of a plan once its feature has shipped or been dropped |
| `templates/skeleton.md` | The breakdown before its cards are written |
| `templates/task-breakdown.md` | The breakdown's header, tables and coverage |
| `templates/work-unit.md` | One unit's block |
| `templates/task-card.md` | One task's card |
| `templates/critical-decision.md` | A decision put to the engineer |

## Scripts

Run them as `bash "<this folder>/scripts/<name>.sh" …`. Each prints its usage
with `-h`. They need only bash, git and standard tools;
`approval.sh`, `features.sh`, `ship-plan.sh` and `units.sh` also need GitHub's `gh`,
which cloud threads have.

| Script | Use |
|---|---|
| `approval.sh` | Read or change whether a project wants a second approval for its plans, check on GitHub whether an approval counts, and put an approved version into effect |
| `assemble.sh` | Build a document from part files; report which parts are missing or incomplete; append or insert parts |
| `card-scaffold.sh` | Write a unit's block and cards from the skeleton and the plan, with `<!-- fill: -->` markers for the rest |
| `challenges.sh` | The only writer of a Challenges document |
| `check-planning-ids.sh` | Find planning IDs in code or in a card's code blocks |
| `coverage.sh` | Check that a breakdown covers its plan, and write the Coverage section |
| `decide.sh` | List and record the decisions a feature folder is waiting for |
| `decide-lib.sh` | Shared by the scripts that own a decision document; not run directly |
| `donewhen.sh` | List a plan's "Done when" items, numbered `§N #k` |
| `features.sh` | Compare the plans: find files that two unfinished features both change, check a plan's links to other features, list who waits for a feature, and print an overview of all features. Changes nothing |
| `ids.sh` | List, cross-check, explain and link planning IDs |
| `md-section.sh` | List a Markdown document's headings, or print one section |
| `proposals.sh` | The only writer of a Tech Proposals document |
| `questions.sh` | The only writer of a question list |
| `run-checks.sh` | Run a unit's `checks` block and save the results |
| `save-plan.sh` | Save one feature's folder or a project's ideas list or settings to `main` of the plans repository, rename a feature, or give the next free identifier; the only way a thread pushes there |
| `ship-plan.sh` | List a finished plan's decisions, check that each has a place, and cut a shipped or dropped plan to its record |
| `skeleton-check.sh` | Check a skeleton against its plan |
| `skeleton-render.sh` | Write the manifest, the Work Units table and the Task Map from a skeleton |
| `skeleton-tsv.sh` | Read a skeleton as tab-separated rows; used by the other scripts |
| `units.sh` | Show where each unit of a feature stands, read from GitHub, with the checks left unticked on merged units |
| `verify-refs.sh` | Check every file path and `path:line` a document cites |

Exit codes: `0` clean, `1` findings (or nothing found), `2` usage or
environment error.
