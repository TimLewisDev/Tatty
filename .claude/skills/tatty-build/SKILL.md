---
name: tatty-build
description: >
  Build one unit of a planned feature in a Claude project thread: claim it with
  a draft pull request, write the code, check it, and hand it over for the
  engineer to merge. With only a feature, report where every unit stands and
  which can start now; that is what "continue" uses. Use for
  "/tatty-build <project>/<feature> [unit]", to resume or update a unit's pull
  request, and after a unit is merged. Not for planning a feature or changing
  its plan.
argument-hint: "<project>/<feature> [unit]"
---

# tatty-build

One thread builds one unit and opens one pull request. The engineer's merge is
their approval, so this skill never merges.

`<common>` is `${CLAUDE_SKILL_DIR}/../tatty-common`. Before building, read
`<common>/orchestration.md` and `<common>/breakdown-rules-compact.md`. If the
request names a feature loosely, find its exact `<project>/<feature>` folder in
the plans repository. Always quote it: names contain spaces.

`units.sh` below means `bash "<common>/scripts/units.sh" "<project>/<feature>"`.
It reads GitHub, so trust it over anything remembered or said in a message. If
it exits 2, say what it could not read and stop. Never guess a state.

- **With only a feature:** go to [Report](#report).
- **With a unit:** start at step 1.

"The project" is the project's main chat, reached with the tool that messages
the coordinator. Without that tool, say the same thing in this thread.

## 1. See whether the unit can be built

Run `units.sh` and find the unit's line.

| State | Do |
|---|---|
| `ready` | Go to step 2 |
| `building`, `in-review`, `out-of-date` | If the pull request's branch is this thread's own, carry on with it: read its description and commits, then resume at the first step that isn't finished. For `out-of-date`, that is step 6. If the branch is another thread's, link that pull request and stop |
| `waiting` | Say which units it waits for, or that the breakdown has no dated go-ahead, and stop |
| `done` | If this thread built it, go to step 8. Otherwise say it is merged and stop |

If the breakdown doesn't have the unit, say so and stop.

## 2. Claim it

Do this before reading the cards or writing any code: until the pull request
exists, another thread can start the same unit.

1. From the breakdown, take only the build repository and base branch (its
   **Repo** line) and the unit's **Needs revision** number.
2. In the build repository, fetch the base and start this thread's own branch
   from it. If that branch already holds work that isn't merged, stop and ask.
3. Make an empty commit, push the branch, and open a **draft** pull request to
   the base. Its description has this line on its own, with the unit's **Needs
   revision** number as the revision:

   ```
   Tatty-Unit: <project>/<feature> <unit> r<revision>
   ```

4. Run `units.sh` again. If the unit's line shows a lower-numbered pull request,
   that thread keeps the unit: close your own, link theirs, and stop. A `# ` line
   naming a higher-numbered one is for that thread to deal with.
5. Follow the pull request, so that comments, failing checks and the merge wake
   this thread.

Use the unit's own revision number in the label, not the plan's latest. The
plan can be ahead of the breakdown while a change is being written, and a label
that is too new would hide that change from `units.sh`.

## 3. Build the tasks

Fetch the plans repository and note the commit you read, `PLAN_SHA`. Read from
it, never from the checkout's own branch: the unit's section and cards in
`<feature> - Task Breakdown.md`, the **Plan Verification Notes** at its end, and
the plan steps the cards link to. Read the build repository's own instructions
as well.

Do the tasks yourself, in order, with at least one commit for each.

- **Touch only the files on the cards.** If another file has to change, that is
  an unsettled decision (step 4).
- **Make the smallest change that does the task**, in the repository's own
  style. No cleanup, refactoring, new dependencies or placeholders that the card
  doesn't ask for. Mention a worthwhile improvement in the pull request instead.
- **Decide only local details yourself:** names, private helpers, the structure
  inside a function, wording of logs and comments, and which existing utility to
  use.
- **Keep planning codes out of everything you commit**, commit messages
  included. Comments explain the code to someone who will never see the plan.
  Before each commit, run `check-planning-ids.sh <changed files>` and judge each
  hit: a constant that happens to be called `A1` is fine.
- **A card marked for the engineer** is theirs to do. Give them its steps in
  this thread, and wait before starting any task that depends on it.

If the build repository is public, copy no plan text and no private project
name into it or its pull request. The label line is the only exception.

## 4. Stop when something is not settled

Stop when the plan and cards don't settle something that changes any of these:

- what the user sees, scope, or which files change;
- architecture, data formats, APIs or other contracts;
- security, privacy, cost, dependencies, infrastructure or how things are tested;

or when the plan conflicts with the code, or a check cannot pass as written. If
you can't tell whether it matters, it does. Never settle it yourself, even when
the answer looks obvious.

1. Push what you have. Leave the pull request a draft. If it was already ready,
   turn it back into a draft.
2. Ask in this thread, once: what has to be decided, the options and what each
   leads to, and the one you recommend and why.
3. Tell the project: "`<project>/<feature>` `<unit>` is stopped on a question.
   Please pass it to the planning thread." Add the question, the options and
   your recommendation. Other units carry on.
4. End the turn. Work on another task of the unit only if no answer could
   change it.
5. When the engineer answers here, attach their own message and ask the project
   to pass it to the planning thread, so that they are not asked again. Only
   the planning thread changes the plan. Never edit the plan or the breakdown.
6. Carry on once the plans repository has the answer. If the unit's **Needs
   revision** is now newer than the label, go to step 6. If the planning thread
   says that the plan needs no change, carry on from where you stopped.

If you are told that the plan is changing in a way that affects this unit,
stop in the same way and wait for the new revision.

## 5. Check the unit

1. Save the breakdown you read at `PLAN_SHA` to a temporary folder outside the
   build repository. Read the unit's `checks` block, then run it from the build
   repository's checkout:

   ```
   bash "<common>/scripts/run-checks.sh" "<breakdown>" <unit> "<log folder>"
   ```

2. `blocked` means that the check has no command. Do it by hand, following
   the **Agent** notes under "How to validate". `pending` means that a part is
   left for the engineer. Exit 2 with "no checks block" means that you do every
   Agent check by hand.
3. Run the build repository's own tests and the breakdown's **Build check**.
4. Fix what fails within this unit, then check the whole unit again. If a check
   can't be run in this thread, report it as not run. Never call it passed, and
   never change or skip a test to make it pass.

## 6. Compare with the latest plan

Always do this just before step 7, however short the build was. Fetch the plans
repository again and look at what changed in the feature's folder since
`PLAN_SHA`.

- **The unit needs a newer revision than the label names:** the pull request
  must not be marked ready yet, and goes back to a draft if it already was. Read
  the plan's Change Log and the changed cards, do the changed tasks, and repeat
  step 5. Then put the new number in the label line.
- **Same number, but the unit's section or cards were corrected:** apply the
  corrections and repeat step 5.
- **Nothing changed for this unit:** carry on.

Whenever something changed, note the new `PLAN_SHA` and do this step again. If
the base branch has moved and conflicts with yours, merge it into your branch
and repeat step 5. Never force a push.

## 7. Hand it over

1. Write the title and description from [`pull-request.md`](pull-request.md).
   Read the description back from GitHub and check that the label line and both
   headings are there, exactly as written in the template.
2. Mark it ready:

   ```
   gh api -X POST repos/<owner>/<name>/pulls/<number>/ccr/ready_for_review
   ```

   `gh pr ready` does not work in a cloud thread. If the call fails, tell the
   engineer the error and ask them to press "Ready for review".
3. Run `units.sh` and confirm that the unit is `in-review`.
4. Send the engineer the link, what they get, and what they have to check. If
   there is nothing for them to check, say that merging is all that is left.

Then follow the pull request. Fix failing checks and review comments that stay
within the cards, and repeat step 5 after each fix. A comment that asks for more
than the cards is an unsettled decision (step 4). Update the results in the
description, and keep any box the engineer has ticked. Never merge, and never
turn on automatic merging.

If it is closed without being merged, say that the unit counts as not started,
and ask whether to build it again.

## 8. After the merge

Confirm the merge on GitHub, run `units.sh`, and send the project one message
straight away. Other units are waiting for it, so send it before any check that
can only be done after the merge, such as a build of the base branch. If a card
says to do such a check first, send the message first all the same. Say in it
what is still being checked, and report the result when it is there.

> `<project>/<feature>` `<unit>` is merged: `<link>`.
> Ready to start: `<units, or none>`.
> Left unticked: `<each check in plain words, or none>`.
> Later units should know: `<anything found that isn't in the plan, or nothing>`.

Ask it to start the ready units, one thread each, and to pass the last line to
the planning thread if there is anything in it. If every unit is `done`, say that
the feature is built. Then tell the engineer the same in a sentence or two.
Unticked checks are recorded as not done; don't describe them as passed.

## Report

With only a feature, build nothing. Run `units.sh` and say in plain words, with
each unit's name from the breakdown and not only its ID:

- **Start now:** every `ready` unit, each with the line that starts it:
  `/tatty-build <project>/<feature> <unit>`;
- **Waiting for you:** units `in-review`, with links;
- **Under way:** units `building` or `out-of-date`, with links. An out-of-date
  unit's own thread has to fetch the plan and carry on;
- **Waiting for other units:** what each one waits for. If nothing can start
  because the go-ahead is missing, say that instead;
- **Done:** the merged units, and every check that was left unticked;
- anything on a line that starts with `# `, such as two pull requests for one
  unit.

Leave out empty groups. If this is a project thread, send the project the
"Start now" list and ask it to start one thread for each. Start none yourself.
