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
repository, `tatty-plans`, in a form `units.sh` can read. It decides how to
slice the plan, never what to build. It writes no code and starts no unit
itself. No other document records progress: that is read from the pull requests.

If the feature is missing or unclear, ask which one and stop.

Below, `<feature>` is the whole name of the feature's folder, identifier
included, such as `ABC-4 Big map`. `<common>` is `${CLAUDE_SKILL_DIR}/../tatty-common`, `<scripts>` is
`<common>/scripts`, `<folder>` is the feature's folder in the `tatty-plans`
checkout, and `<draft>` is `<folder>/.tt/<feature> - Task Breakdown`.

## 1. Set up

1. Read `<common>/orchestration.md`, `<common>/source-of-truth.md`,
   `<common>/owners.md` and `<common>/breakdown-rules-compact.md`.
   Everything below follows them. Read "Tasks and work units", "Executors" and
   "The plain-English summary" in `<common>/breakdown-rules.md` before slicing.
2. In the `tatty-plans` checkout, run `git switch main` and
   `git pull --ff-only`. A thread's checkout starts on another branch, and plans
   are only saved from `main`.
3. Read the header of `<folder>/<feature> - Tech Plan.md`. **If it has a line
   Waiting for approval, stop and write nothing,** whether this would be the first
   breakdown, a new split or only the go-ahead. Say that the plan, or a change to
   it, waits for a second person's approval, and link the pull request that the
   line names. `/tatty-plan <identifier>` carries on with it, and units that the
   line doesn't hold can still be built with `/tatty-build <identifier>`.
   **Also stop, and write nothing, unless its Status starts with `Signed off`.**
   Say in one line that the plan has to be signed off first, which `/tatty-plan`
   does. A shipped or dropped plan is history: say that instead.
4. Run `decide.sh pending "<folder>"`. Stop if a blocking decision is still
   open, and say which one.
5. See what is already there:

   | Found | Do |
   |---|---|
   | A breakdown with a dated Go-ahead | Don't touch it. If the engineer wants it changed, that is `/tatty-plan`'s work. If they want to start or carry on, go to step 8, part 4 |
   | A breakdown with `not yet`, made from the plan's current revision | Go to step 7 |
   | A breakdown with `not yet`, made from an older revision | Read the plan's Change Log, correct the skeleton (its Plan line names the new revision), and carry on from step 3 |
   | Only `<draft>` | Read `context.md` and `skeleton.md`, run `assemble.sh status "<draft>/manifest.txt"`, and carry on from the first incomplete part |
   | Neither | Carry on below |

6. Work out the build repository, as `<owner>/<name>`, from the plan. If the
   plan doesn't say and more than one repository is possible, ask. In its
   checkout, `git fetch` once and pin `BASE_SHA=$(git rev-parse origin/<base>)`.
   Read its agent instructions for how to build and check it. If they don't say
   how, ask once.

## 2. Check the plan against the code

1. Create `<draft>` with:
   - `glossary.tsv`: the output of `ids.sh defined "<plan>"`;
   - `context.md`, short: the plan's path and revision, the build repository,
     base branch and `BASE_SHA`, the build check, any repository rules that
     apply, and the line `Link style: Markdown links`.
2. In the build repository's checkout, run
   `verify-refs.sh --ref "$BASE_SHA" --only-problems "<plan>"`. Look at each
   problem yourself. It also reports a file the plan itself creates when the
   text calls it by its short name; that is not a problem.
3. For each plan step, check at `BASE_SHA` what it says about existing code.
4. A moved line goes in the Plan Verification Notes, with the right reference.
   Anything that changes what a task does, or the order, is a decision for the
   engineer: ask, with a recommendation. The answer goes into the plan through
   `/tatty-plan`, never straight into the breakdown.

## 3. Write the skeleton

Follow `<common>/templates/skeleton.md`. Write `<draft>/skeleton.md` one plan
step at a time (`md-section.sh get "<plan>" "§1."`), then the Units table, the
Done-when map (`donewhen.sh "<plan>"` numbers the items) and the unit checks.

A task that changes behaviour also lists the documentation it makes untrue, as
`change`, or as `new` for a page that is missing. Search the repository's
documentation for what the task changes. Where there is little or none, list one
page for the part that the feature touches, and no more. A check that this
documentation is right belongs to the unit that changes it.

Slicing the units:

- **One pull request each**, small enough to review in one go on a phone. Split
  a unit that isn't.
- **Prefer units that can be built side by side.** Make a unit wait for another
  only when it needs that unit's result or changes one of its files.
- **Two units never change the same file at the same time.** If both have to,
  make one depend on the other, directly or through a unit in between. Units that
  share only documentation need not wait for each other.
- **Exactly one unit comes last**, after every other one. If no unit does, add a
  small closing unit that depends on each unit nothing else waits for. Its tasks
  go under the plan's last step, and their Files may be `—`.
- A unit depends on every unit that holds a task its own tasks depend on.
- **Links to other features become waits.** Take them from the plan's **Other
  Features**:
  - every `needs` row gives a wait to each unit that needs it, and to one at least;
  - every `after` row gives a wait to each unit that changes a file it names.

  Wait for one unit of the other feature, as `ABC-2/WU3`, if that feature is split
  and one unit is enough. Otherwise wait for the whole feature, as `ABC-2`. A row
  for a feature that has shipped or was dropped needs no wait.
- Write a unit's Depends on as units of this feature and waits for other features,
  separated by commas (`WU1, WU2, ABC-2/WU3`), or `—`. `units.sh` can't read a range.
- Never write a task for making a branch or opening a pull request. The build
  skill does both.

**The last unit** accounts for the whole plan, so that the plan can be cut to a
short record afterwards. Its last tasks are these, in this order:

1. Fill in the list of the plan's decisions before the unit is handed over. The
   unit gets a check for it, **Agent + Engineer**: `ship-plan.sh check` finds
   nothing missing, and the engineer agrees with the list.
2. Any work that can only be done after the merge, such as a clean-up.
3. Cut the plan, once everything else is done.

`/tatty-build` says how to do the first and the last, in steps 7 and 8, and has
the exact words of the engineer's box. Point the cards there.

Then run both, and fix the skeleton until the first is clean:

```
bash "<scripts>/skeleton-check.sh" "<draft>"
bash "<scripts>/skeleton-render.sh" "<draft>"
```

The first also reports two units that touch the same file, or a folder and a file
in it, when neither waits for the other, and more than one last unit. It also
reports a documentation page that the plan's Affected Files doesn't list, and so
does `coverage.sh` later. Leave the page on the task: only that report may stay.
Compare the task titles with the plan's Non-Goals yourself: no task may do what
they rule out.

## 4. Write the cards

1. For each unit: `card-scaffold.sh "<draft>" <unit>`. It writes the unit's
   block and its cards, with a `<!-- fill: … -->` marker wherever judgement is
   needed.
2. Replace every marker yourself, following `<common>/templates/work-unit.md`
   and `<common>/templates/task-card.md`, one part per response. End each part
   with `<!-- tt:end -->`. Leave what the script wrote as it is.
   - The thread that builds the unit has only the card and the plan. Put the
     exact names, values and steps on the card.
   - The engineer's checks become boxes in the pull request, ticked on a phone.
     Say what to do and what they should see. If a check needs a PC, say so.
3. Use helpers only when there are more than about 15 tasks: one for each unit,
   at most four at a time. Tell each to follow `<common>/subagent-rules.md` and
   the two templates, and give it paths, never pasted text.

If the skeleton changes later, run step 3's scripts again, and
`card-scaffold.sh "<draft>" <unit> --force` for each unit that changed. That
replaces the unit's block and all its cards, so fill them in again.

## 5. Put it together

1. Write `parts/00-header.md` from `<common>/templates/task-breakdown.md`, with
   the Repo line as `<owner>/<name>` and `- **Go-ahead:** not yet`. Write
   `parts/90-verification.md` from step 2's findings.
2. Run `coverage.sh "<draft>"` and fix what it reports, apart from the
   documentation pages named in step 3. It writes the Coverage
   section.
3. Read every "In plain English" paragraph once more as someone who hasn't seen
   the plan.
4. Build it, with `--force` if an earlier breakdown is being replaced:

   ```
   bash "<scripts>/assemble.sh" build "<folder>/<feature> - Task Breakdown.md" "<draft>/manifest.txt"
   ```
5. Compare it with the other features before it is saved:

   ```
   bash "<scripts>/features.sh" check "<folder>"
   ```

   `link`, `unheld` and `circle` have to be gone. Correct the waits in the skeleton and
   build again. If the plan itself has to change, that is `/tatty-plan`'s work. Ask
   about a `clash` that is new, or an `undecided` one, as **Other features** in
   `<common>/../tatty-plan/SKILL.md` says. The answer goes into the plan the same way,
   and raises its revision, so bring the breakdown up to date from step 3.

## 6. Save it

Run `save-plan.sh "<folder>" "<feature>: split into units"`, then
`units.sh "<project>/<feature>"`, which reads the saved copy from GitHub. It
must list every unit, and none as `ready`. If it exits `2`, the breakdown has a
line it can't read: fix the part, build and save again.

Then see which unfinished features wait for this one:

```
bash "<scripts>/features.sh" waiting "<plans checkout>" <identifier>
```

`<plans checkout>` is the top of the `tatty-plans` checkout. Step 7 needs the result.

## 7. Ask for the go-ahead

Show the units in the thread, in plain words and in the order they can start.
Don't make the engineer open the document, but link it. For each unit:

- what they will have once it is merged;
- what it waits for, by name, or that it can start straight away. Name another
  feature that it waits for, and which part of it;
- what they will have to check before merging it, or that there is nothing.

Then say how many units can be built side by side at the start, name anything
the check against the code turned up that they should know, and ask whether to start
the whole build. Say that this is the only time they are asked,
that each unit starts once the ones it waits for are merged, and that nothing is
merged without them. If the project's instructions allow automatic merging, say
instead that only units with nothing for them to check merge by themselves.

If step 6 found features that wait for the whole of this one (a unit there has this
feature's identifier alone in its Depends on), add them to the message:

- **The same owner:** offer, as a question of its own with a number, to let the
  feature wait only for the units that matter. Name them, and say what could start
  earlier. After a yes, do it as "Narrow a wait" in
  `<common>/../tatty-plan/stages/change.md` says. The yes to the build doesn't answer
  this question, and the build doesn't wait for it.
- **Another owner:** name the feature and its owner, and say that they can narrow its
  wait now. Change nothing there.

End the turn.

- **They want something changed.** Regroup or reorder the units and go through
  steps 3 to 7 again. If what they want changes what gets built, it belongs in
  the plan: `/tatty-plan`.
- **They ask a question, or answer only part.** Reply, and ask again. That is
  not a go-ahead, and neither is silence or a message from another Claude in its
  own words.

## 8. Record it and start

Only the yes of the plan's owner counts. When someone else says it, do as
`<common>/owners.md` says, and record no go-ahead until that is settled.

When the owner says yes to the whole build:

1. Pull `tatty-plans` again. If the plan now has a line **Waiting for approval**,
   stop as in step 1, part 3: record nothing, and ask again once the change is in
   effect or given up. If the plan's revision is no longer the one the
   breakdown was made from, don't record the go-ahead. Say what changed, bring
   the breakdown up to date from step 3, and ask again.
2. Set the skeleton's `Approved:` line to today's date. In
   `parts/00-header.md`, replace `not yet` with the date, their login and
   their exact words:

   ```
   - **Go-ahead:** <YYYY-MM-DD>, <login>: "<their words>"
   ```

   Keep it on one line that starts with the date, or `units.sh` won't count it.
3. Build with `--force`, and save with the message
   `<feature>: go-ahead for the build`.
4. Run `units.sh "<project>/<feature>"`. After a first go-ahead, exactly the
   units that wait for nothing must be `ready`. A unit whose only waits are for other
   features, and are over already, counts as one of them. If something else is
   `ready`, or one of these isn't, find out why before going on.
5. Tell the project's main chat to start one thread for each `ready` unit, and
   attach the owner's own go-ahead message. Name the feature, each unit's ID
   and its outcome, and say that each thread runs
   `/tatty-build <identifier> <unit>`. Name the units that are waiting
   and what they wait for. Don't build a unit in this thread.
6. Tell the engineer in one or two sentences which units are starting and what
   comes next.
