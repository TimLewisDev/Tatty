---
name: tatty-breakdown
description: >
  Split a signed-off Tatty plan into units that threads can build side by side,
  one pull request each. Shows the engineer the units in plain words and asks
  once whether to start building. Use when a plan has been signed off and is
  ready to be broken down, or when a breakdown is waiting for its go-ahead. Not
  for writing or changing a plan, and not for building a unit.
argument-hint: <identifier or project/feature>
---

# tatty-breakdown

```
/tatty-breakdown <identifier>              such as ABC-4
/tatty-breakdown <project>/<feature>       the same, by name
```

Writes `<feature> - Task Breakdown.md` beside the feature's plan in the plans
repository, in a form `units.sh` can read. It decides how to
slice the plan, never what to build. It writes no code and starts no unit itself.

If the feature is missing or unclear, ask which one and stop.

Below, `<feature>` is the whole name of the feature's folder, identifier
included, such as `ABC-4 Big map`. `<common>` is `${CLAUDE_SKILL_DIR}/../tatty-common`, `<scripts>` is
`<common>/scripts`, `<folder>` is the feature's folder in the plans
checkout, and `<draft>` is `<folder>/.tt/<feature> - Task Breakdown`.

## 1. Set up

1. Read `<common>/orchestration.md`, `<common>/source-of-truth.md`, `<common>/owners.md`
   and `<common>/breakdown-rules.md`. Everything below follows them.
2. Run `plans-repo.sh`. If it stops, tell the engineer what it says, and write nothing.
   In the checkout it prints, run `git switch main` and `git pull --ff-only`.
3. Read the header of `<folder>/<feature> - Tech Plan.md`, and stop without writing
   anything in these cases:
   - **It has a line Waiting for approval,** also if only the go-ahead is missing. Say
     what waits for a second person's approval, with the link in that line.
     `/tatty-plan <identifier>` carries on with it, and units that the line doesn't hold
     can still be built with `/tatty-build <identifier>`.
   - **Its Status doesn't start with `Signed off`.** The plan has to be signed off first,
     which `/tatty-plan` does. A shipped or dropped one is history: say that instead.
   - **`decide.sh pending "<folder>"` shows a blocking decision that is still open.**
4. See what is already there:

   | Found | Do |
   |---|---|
   | A breakdown with a dated Go-ahead | Don't touch it. Changing it is `/tatty-plan`'s work. To start or carry on, go to step 7, part 4 |
   | A breakdown with `not yet`, from the plan's current revision | Go to step 6 |
   | A breakdown with `not yet`, from an older revision | Read the plan's Change Log, correct the skeleton (its Plan line names the new revision), and carry on from step 3 |
   | Only `<draft>` | Read `context.md` and `skeleton.md`, run `assemble.sh status "<draft>/manifest.txt"`, and carry on from the first missing part |

5. In the checkout of the plan's **Repository**, `git fetch` once and pin
   `BASE_SHA=$(git rev-parse origin/<base>)`. Read its instructions for how to build and
   check it.

## 2. Check the plan against the code

1. Create `<draft>` with `glossary.tsv` (the output of `ids.sh defined "<plan>"`) and a
   short `context.md`: the plan's path and revision, the build repository, base branch and
   `BASE_SHA`, the build check, rules of the repository that apply, and the line
   `Link style: Markdown links`.
2. In the build repository, run
   `verify-refs.sh --ref "$BASE_SHA" --only-problems "<plan>"` and judge each problem. A
   file that the plan itself creates, called by its short name, is none. Check what each
   step says about existing code.
3. A moved line goes in the Plan Verification Notes, with the right reference. Anything
   that alters what a task does is a change to the plan, through `/tatty-plan`, and a
   question if it is the owner's to decide.

## 3. Write the skeleton

Write `<draft>/skeleton.md` as `<common>/templates/skeleton.md` says. The rules for tasks
and units are in `<common>/breakdown-rules.md`. Beyond those:

- **A task that changes behaviour lists the documentation it makes untrue,** as `change`,
  or as `new` for a page that is missing. Search for it. A check that it is right belongs
  to the unit that changes it.
- **Depends on** holds units of this feature and waits for other features, separated by
  commas (`WU1, WU2, ABC-2/WU3`), or `—`, never a range. A unit depends on every unit that
  holds a task its own tasks depend on.
- **Links in the plan's Other Features become waits.** Every `needs` row gives one to each
  unit that needs it, and to one at least. Every `after` row gives one to each unit that
  changes a file it names. Wait for one unit of the other feature if it is split and one is
  enough. A feature that has shipped or was dropped needs no wait.
- **Write no task for a branch or a pull request.** The build skill does both.
- **The last unit** comes after every other one. If none does, add a small closing unit;
  its tasks go under the plan's last step, and their Files may be `—`. Its last tasks are,
  in this order: fill in the list of the plan's decisions, with an **Agent + Engineer**
  check that `ship-plan.sh check` finds nothing missing and the engineer agrees with the
  list; any work for after the merge; and cutting the plan. Point the cards to
  `/tatty-build`, `hand-over.md` and `after-merge.md`, which say how.

Then run both, and correct the skeleton until the first is clean:

```
bash "<scripts>/skeleton-check.sh" "<draft>"
bash "<scripts>/skeleton-render.sh" "<draft>"
```

One finding may stay, here and in `coverage.sh`: a documentation page that the plan's
Affected Files doesn't list. Compare the task titles with the plan's Non-Goals yourself.

## 4. Write the cards

For each unit, `card-scaffold.sh "<draft>" <unit>` writes the unit's block and its cards,
with a `<!-- fill: … -->` marker wherever judgement is needed. Replace every marker as
`<common>/templates/work-unit.md` and `<common>/templates/task-card.md` say, and leave the
rest as it is.

- The thread that builds the unit has only the card and the plan. Put the exact names,
  values and steps on the card, and link to the plan's step instead of repeating it.
- The engineer's checks are ticked on a phone. Say what to do and what they should see. If
  one needs a PC, say so.
- Use helpers only for more than about 15 tasks: one for each unit, at most four at once.

If the skeleton changes later, run step 3's scripts again, and `card-scaffold.sh … --force`
for each unit that changed, which replaces its block and all its cards.

## 5. Put it together and save it

1. Write `parts/00-header.md` from `<common>/templates/task-breakdown.md`, with
   `- **Go-ahead:** not yet`, and `parts/90-verification.md` from step 2's findings.
2. Run `coverage.sh "<draft>"`, which writes the Coverage section, and correct what it
   reports.
3. Build it, with `--force` if it replaces an earlier one:

   ```
   bash "<scripts>/assemble.sh" build "<folder>/<feature> - Task Breakdown.md" "<draft>/manifest.txt"
   ```
4. Run `features.sh check "<folder>"`. `link`, `unheld` and `circle` have to be gone:
   correct the waits in the skeleton and build again. For a `clash` that is new, or an
   `undecided` one, see `<common>/other-features.md`. An answer that changes the plan
   raises its revision, so bring the breakdown up to date from step 3.
5. Run `save-plan.sh "<folder>" "<feature>: split into units"`, then
   `units.sh "<project>/<feature>"`. It must list every unit, and none as `ready`. If it
   exits `2`, correct the line it can't read, build and save again.
6. Run `features.sh waiting "<plans checkout>" <identifier>` for the features that wait
   for this one. The next step needs them.

## 6. Ask for the go-ahead

Show the units in the thread, in plain words and in the order they can start, and link the
document. For each one: what they will have once it is merged, what it waits for by name,
and what they will have to check before merging, if anything.

Then say how many can be built side by side at the start, name anything from step 2 that
they should know, and ask whether to start the whole build. Say that this is the only time
they are asked, that each unit starts once the ones it waits for are merged, and that
nothing is merged without them. If the project's instructions allow automatic merging, say
instead that only units with nothing for them to check merge by themselves.

If a unit of another feature waits for the whole of this one:

- **The same owner:** offer, as a question of its own, to let it wait only for the units
  that matter. Name them, and say what could start earlier. After a yes, do "Narrow a wait"
  in `<common>/../tatty-plan/stages/change.md`. The yes to the build doesn't answer this,
  and the build doesn't wait for it.
- **Another owner:** name the feature and its owner, and say that they can narrow its wait
  now. Change nothing there.

End the turn. If they want something changed, regroup the units and go through steps 3 to 6
again. If it changes what gets built, it belongs in the plan. A question, a partial answer,
silence, or another Claude's own words are no go-ahead.

## 7. Record it and start

Only the yes of the plan's owner counts (`<common>/owners.md`).

1. Pull the plans checkout again. If the plan now has a line **Waiting for approval**, record
   nothing, and ask again once that is over. If its revision is no longer the one the
   breakdown was made from, say what changed, bring it up to date from step 3, and ask
   again.
2. Set the skeleton's `Approved:` line to today's date. In `parts/00-header.md`, replace
   `not yet` with the date, their login and their exact words, on one line, or `units.sh`
   won't count it:

   ```
   - **Go-ahead:** <YYYY-MM-DD>, <login>: "<their words>"
   ```

3. Build with `--force`, and save with the message `<feature>: go-ahead for the build`.
4. Run `units.sh "<project>/<feature>"`. After a first go-ahead, exactly the units whose
   waits are over must be `ready`. If not, find out why before going on.
5. Tell the project's main chat to start one thread for each `ready` unit, and attach the
   owner's own go-ahead message. Name the feature, each unit's ID and its outcome, and say
   that each thread runs `/tatty-build <identifier> <unit>`. Name the units that wait, and
   for what. Don't build a unit in this thread.
6. Tell the engineer in one or two sentences which units are starting and what comes next.
