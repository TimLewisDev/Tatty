---
name: tatty-build
description: >
  Build one unit of a planned feature in a Claude project thread: claim it with
  a draft pull request, write the code, check it, and hand it over for the
  engineer to merge. With only a feature, report where every unit stands and
  which can start now; that is what "continue" uses. After the last merge, ship
  the feature: cut its plan to a short record. Use for
  "/tatty-build <identifier or project/feature> [unit]", to resume or update a
  unit's pull request, and after a unit is merged. Not for planning, changing or
  dropping a feature.
argument-hint: "<identifier or project/feature> [unit]"
---

# tatty-build

One thread builds one unit and opens one pull request. The engineer's merge is
their approval, so this skill never merges. If they allow it, a pull request with
nothing for them to do can [merge by itself](#automatic-merging).

`<common>` is `${CLAUDE_SKILL_DIR}/../tatty-common`. Before building, read
`<common>/orchestration.md`, `<common>/source-of-truth.md`,
`<common>/owners.md` and `<common>/breakdown-rules-compact.md`.

A feature is named by its identifier, such as `ABC-4`, or as
`<project>/<feature>`. If the request names it loosely, find its folder in the
plans repository. Always quote a name: it contains spaces. `<feature>` is the
whole name of that folder. `<identifier>` is what the folder's name starts with,
or else the plan's **ID** line. Only a feature with neither goes by
`<project>/<feature>` wherever `<identifier>` stands below.

`units.sh` below means `bash "<common>/scripts/units.sh" "<identifier>"`. It
reads GitHub, so trust it over anything remembered or said in a message. If it
exits 2, say what it could not read and stop, apart from the one case that
[Report](#report) names. Never guess a state.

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
| `waiting` | Say what it waits for, and stop: other units, [another feature](#waits-for-other-features), a dated go-ahead, or a change to the plan that holds the unit. A change does if `units.sh` prints `# waiting for approval` and the plan's line **Waiting for approval** names the unit after `holds`. Link the pull request that it prints |
| `done` | If this thread built it, go to step 8. Otherwise say it is merged and stop |

If `units.sh` prints only `# waiting for approval`, the plan itself isn't approved
yet: say so with the link, and stop. If the breakdown doesn't have the unit, say so
and stop. If `units.sh` prints `# shipped` or `# dropped`, nothing is left to build:
say which of the two it is and when it happened, and stop.

### Waits for other features

`units.sh` prints a line `# <unit> waits for …` for each. Say it in words: the unit
that waits, the other feature's name and, if the line names one, its unit, and where
that stands. For example: "The export waits for the first unit of Big map, Draw the
tiles (`ABC-2` `WU1`), which is being built." A unit's name is in its feature's
breakdown.

The end of the line says where it stands: a state, how many of the feature's units
are merged, or why it can't get there or can't be read. Only the state `waiting` is
not to be trusted there, because a unit that itself waits for a third feature always
shows it, even if it could start. Take that unit's state from `units.sh` run on its
own feature.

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
   Tatty-Unit: <identifier> <unit> r<revision>
   ```

   No feature name goes into a public pull request: not here, and not in the
   title.

4. Run `units.sh` again. If the unit's line shows a lower-numbered pull request,
   that thread keeps the unit: close your own, link theirs, and stop. A `# ` line
   naming a higher-numbered one is for that thread to deal with.
5. Follow the pull request, so that comments, failing checks and the merge wake
   this thread.

Use the unit's own revision number in the label, not the plan's latest. The
plan can be ahead of the breakdown while a change is being written, and a label
that is too new would hide that change from `units.sh`.

## 2a. See whether the code has changed

Other work may have changed the code since the plan was checked against it. Read
the unit's cards first, as step 3 says, and do this before writing any code.

1. Take the commit from the breakdown's line **Plan verified against**, and every
   file of the build repository that the unit's cards name under **Files** and under
   **Read first**, without line numbers.
2. Fetch the base. If the clone is shallow and doesn't have the commit, fetch it
   too. Then run, from the top of the build repository's checkout:

   ```
   git log --oneline "<commit>..origin/<base>" -- <files>
   ```

3. Leave out the commits of this feature's own merged units, whose pull requests
   `units.sh` links. This prints the pull request that a commit came with:

   ```
   gh api repos/<owner>/<name>/commits/<sha>/pulls --jq '.[].number'
   ```

4. If nothing is left, go on and say nothing. Otherwise read the changes, and judge
   whether the cards still fit: their steps, the names and lines they rely on, and
   their checks.
   - **They still fit:** go on and say nothing. A moved line is no reason to stop.
   - **They don't:** that is an unsettled decision (step 4). Name the change that the
     plan no longer fits, with its pull request.

## 3. Build the tasks

Fetch the plans repository and note the commit you read, `PLAN_SHA`. Read from
it, never from the checkout's own branch: the unit's section and cards in
`<feature> - Task Breakdown.md`, the **Plan Verification Notes** at its end, and
the plan steps the cards link to. Read the build repository's own instructions
as well.

Do the tasks yourself, in order, with at least one commit for each.

- **Touch only the files on the cards**, and the documentation that the unit
  makes untrue. If any other file has to change, that is an unsettled decision
  (step 4).
- **Keep the documentation true.** Before the last commit, search it for what the
  unit changed. Correct a page that isn't on the cards without stopping, but only
  the lines that the unit made untrue, and say so in the pull request. Correct an
  older mistake only on a page the unit already changes, and mention any other.
  If the code and the documentation differ in a way that matters, that is an
  unsettled decision.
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

If the build repository is public, copy no plan text, and no name of a private
project or its features, into it or its pull request. The label line gives only
the identifier.

## 4. Stop when something is not settled

Stop when the plan and cards don't settle something that changes any of these:

- what the user sees, scope, or which files change;
- architecture, data formats, APIs or other contracts;
- security, privacy, cost, dependencies, infrastructure or how things are tested;

or when the plan conflicts with the code, or a check cannot pass as written. If
you can't tell whether it matters, it does. Never settle it yourself, even when
the answer looks obvious.

1. If automatic merging is on, [turn it off](#automatic-merging) first. Push what
   you have. Leave the pull request a draft. If it was already ready, turn it back
   into a draft:

   ```
   gh api -X POST repos/<owner>/<name>/pulls/<number>/ccr/convert_to_draft
   ```

2. Ask in this thread, once: what has to be decided, the options and what each
   leads to, and the one you recommend and why.
3. Tell the project: "`<identifier>` `<unit>` is stopped on a question.
   Please pass it to the planning thread." Add the question, the options and
   your recommendation. Other units carry on.
4. End the turn. Work on another task of the unit only if no answer could
   change it.
5. An answer counts only when it is the plan owner's (`<common>/owners.md`). When
   the owner answers here, attach their own message and ask the project to pass it
   to the planning thread, so that they are not asked again. If this thread's
   engineer isn't the owner, tell them who is, and that they can take the plan
   over. If they do, pass that on in the same way, with their message and the
   answer they gave. If the plan has no owner, pass the answer on and say that
   its writer becomes the owner. Only the planning thread changes the plan. Never
   edit the plan or the breakdown. Putting an approved version into effect, as
   [Report](#report) does, is no edit.
6. Carry on once the plans repository has the answer. If the unit's **Needs
   revision** is now newer than the label, go to step 6. If the planning thread
   says that the plan needs no change, carry on from where you stopped.

If you are told that the plan is changing in a way that affects this unit,
stop in the same way and wait for the new revision. If the change waits for a second
approval, wait until it is in effect or given up.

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
`PLAN_SHA`. Run `units.sh` as well. If either shows a change for this unit and
automatic merging is on, [turn it off](#automatic-merging) before anything else.

- **`units.sh` shows the unit as `waiting`:** a change to the plan that waits for a
  second approval holds it. The pull request must not be marked ready, and goes back
  to a draft if it already was. Push what you have, tell the engineer what it waits
  for, with the link that `units.sh` prints, and end the turn. There is nothing to
  ask. Once the change is in effect or given up, do this step again.
- **The unit needs a newer revision than the label names:** the pull request
  must not be marked ready yet, and goes back to a draft if it already was. Read
  the plan's Change Log and the changed cards, do the changed tasks, and repeat
  step 5. Then put the new number in the label line.
- **Same number, but the unit's section or cards were corrected:** apply the
  corrections and repeat step 5.
- **Nothing changed for this unit:** carry on.

Then look again [whether the code has changed](#2a-see-whether-the-code-has-changed),
in the same way and with the same files. This time, start from the base commit that
the unit was built on, which `git merge-base HEAD "origin/<base>"` prints after the
fetch:

- **Nothing is left, or nothing that matters to this unit:** carry on, and say
  nothing.
- **Something relevant changed, and the cards still fit:** merge the base into your
  branch, also when Git sees no conflict, and repeat step 5. If automatic merging is
  on, turn it off before you push.
- **The cards no longer fit:** stop, as step 4 says.

If the base branch has moved and conflicts with yours for any other reason, merge it
and repeat step 5 too. Where another unit changed the same page of documentation,
keep what both say. Never force a push.

Whenever something changed in the plan or was merged from the base, note the new
`PLAN_SHA` and do this step again.

## 7. Hand it over

If no other unit waits for this one, it is the last: do
[the list of decisions](#the-list-of-decisions) first.

1. Write the title and description from [`pull-request.md`](pull-request.md).
   Read the description back from GitHub and check that the label line and both
   headings are there, exactly as written in the template.
2. Mark it ready:

   ```
   gh api -X POST repos/<owner>/<name>/pulls/<number>/ccr/ready_for_review
   ```

   `gh pr ready` does not work in a cloud thread. If the call fails, tell the
   engineer the error and ask them to press "Ready for review".
3. Run `units.sh` and confirm that the unit is `in-review`. If it is `waiting`, a
   change to the plan has just come up: go back to step 6.
4. See whether [automatic merging](#automatic-merging) is allowed, and turn it on
   if it is.
5. Send the engineer the link, what they get, and what they have to check. If
   there is nothing for them to check, say that merging is all that is left, or
   that it merges by itself once GitHub's checks pass.

Then follow the pull request. Fix failing checks and review comments that stay
within the cards, and repeat step 5 after each fix. A comment that asks for more
than the cards is an unsettled decision (step 4). Update the results in the
description, and keep any box the engineer has ticked. Never merge it yourself.
If automatic merging is on, turn it off before you push a fix, and go through this
step again once the unit is checked.

If it is closed without being merged, run `units.sh`. If that prints
`# dropped`, the feature was dropped: say so and stop. Otherwise say that the
unit counts as not started, and ask whether to build it again.

### Automatic merging

It stays off unless the project's instructions, or the engineer in their own
message, allow it for this repository. Another Claude's message doesn't count.
Keep to any limit they set. Even then, turn it on only if all of these hold:

- the pull request is finished, marked ready, and `in-review`;
- there is nothing for the engineer to check, try or decide: no box under
  `## For you to check`, no open question, and no check that failed or wasn't run.
  The feature's last unit always has a box, so it always waits for the engineer;
- none of GitHub's checks has failed.

```
gh api -X PUT repos/<owner>/<name>/pulls/<number>/ccr/auto_merge -f merge_method=<merge, squash or rebase>
```

Use the method that the repository's earlier pull requests were merged with. GitHub
can refuse when all checks have already passed, because nothing is left to wait
for. So if automatic merging is allowed, push the last commit just before step 7,
and turn it on while the checks run. If GitHub refuses, leave it off, and say in
the description and to the engineer that merging is left to them. Never merge
directly instead.

To turn it off, use `-X DELETE` on the same address, without the method. Then read
the pull request: its `auto_merge` must be `null`. If it isn't, turn the pull
request back into a draft, which can't merge.

### The list of decisions

Only for the last unit. The list shows where each decision of the plan lives now,
so that the plan can be cut without losing any. It is a file of its own beside
the plan. The plan and the breakdown are still never edited.

1. In the plans checkout, `git switch main` and `git pull --ff-only`, then run
   `bash "<common>/scripts/ship-plan.sh" list "<feature folder>"`.
2. Fill in the last cell of every entry: a link to the code or the documentation
   where it lives now, or why it ended with the plan. Check each one there, not in
   the plan. A lasting decision that is written down nowhere goes into the
   documentation first.
3. Leave the entries that need the engineer's judgement in the first table. Move
   those that the code plainly shows, or that plainly ended, to the second.
4. Run `ship-plan.sh check "<feature folder>"` until nothing is missing, and save
   with `save-plan.sh "<feature folder>" "<identifier>: list of decisions"`.
5. In the pull request, name the feature's documentation pages, and add the box
   for the list from the template, word for word. Send the link to the list in
   this thread, never in the pull request.

If the documentation changed for this, check the unit again (step 5). If
the plan gets a newer revision before the merge, go through this list again.

## 8. After the merge

Confirm the merge on GitHub, run `units.sh`, look for
[ready units of other features](#ready-units-of-other-features), and send the project
one message straight away. Other units are waiting for it, so send it before any
check that can only be done after the merge, such as a build of the base branch. If a card
says to do such a check first, send the message first all the same. Say in it
what is still being checked, and report the result when it is there.

> `<identifier>` `<unit>` is merged: `<link>`.
> Ready to start: `<units, those of another feature with its identifier, or none>`.
> Couldn't be read: `<other feature, and why>`. (Leave this line out if there is none.)
> Left unticked: `<each check in plain words, or none>`.
> Later units should know: `<anything found that isn't in the plan, or nothing>`.

Ask it to start the ready units, one thread each with
`/tatty-build <the unit's own feature's identifier> <unit>`, and to pass the last line to
the planning thread if there is anything in it. Then tell the engineer the same in
a sentence or two. Unticked checks are recorded as not done; don't describe them
as passed.

If every unit is `done`, say in both messages that the feature is built and that
you are finishing it, and ship it.

### Ready units of other features

A merge can also free units of other features. Find them after a merge and for a
report:

1. Run `bash "<common>/scripts/features.sh" waiting "<plans checkout>" "<identifier>"`.
   Each line is a feature that waits for this one. Its first column is the
   identifier, and its last the units that wait. Skip a line with `-` there. If this
   feature has no identifier, no other one can wait for it.
2. Run `units.sh` with the identifier of each of those features. The units that are
   `ready` there and are in that last column can start now.
3. If the units of a feature can't be read, name it with the reason and go on with
   the others. If `features.sh` itself exits 2, say that other features couldn't be
   looked at, and why, and go on.

### Ship the feature

Only when every unit is `done` and `units.sh` prints no `# waiting for approval`. A
change that still waits has to be put into effect or given up first, as
[Report](#report) says. Nobody is asked: the last merge was the approval.
Unticked boxes don't hold it up, because the record names them.

1. Read the last unit's cards now, because the cut removes them. Fetch both
   repositories, and bring the plans checkout to the latest `main`.
2. Finish the checks and any other work for after the merge, in the order of the
   cards. Skip what is done already. If a check fails, leave the plan as it is,
   tell the engineer what is wrong, and stop.
3. Cut the plan last, with `--docs` once for each page that documents the feature:

   ```
   bash "<common>/scripts/ship-plan.sh" cut "<feature folder>" --what "<what shipped, in one sentence>" --docs "<link>"
   ```

   If the folder's name has no identifier, add `--name "<identifier> <feature>"`.
   If the cut is refused, it gives every reason. Settle them and run it again. If
   entries are missing from the list of decisions, fill them in and ask the
   engineer to agree to those, because the merge didn't cover them. If the save
   failed, run the same command again.
4. Run `units.sh`: it must print `# shipped`. Tell the engineer and the project
   that the feature has shipped, with links to the record and to the full plan,
   which the record links to.

## Report

With only a feature, build nothing. Run `units.sh`.

**If it exits 2 because the feature has no breakdown,** read the plan's Status on
`main`. For a draft, say that `/tatty-plan <identifier>` carries on with it. If that
Status says that the plan waits for approval, add that the owner has signed it off
and nobody was asked to approve it yet. For any other Status, and for any other
error, say what `units.sh` could not read and stop.

**If it prints `# waiting for approval`,** settle that first. Run
`bash "<common>/scripts/approval.sh" check "<feature folder>"`. If it exits `2`, say
what it could not read, and don't guess. Otherwise go by the state:

- **`approved`:** do what "Put it into effect" in `<common>/owners.md` says. If a
  held unit was merged meanwhile, the version has to be corrected first: say so, and
  that `/tatty-plan <identifier>` does that. Once the version is in effect, tell the
  project. For a change, ask it to have the held units' threads fetch the plan and
  carry on. For a new plan, tell the engineer that `/tatty-breakdown <identifier>`
  splits it into units, and stop. Otherwise run `units.sh` again and report as below.
- **`changes`:** say who asked for changes, and link the pull request. Look at its
  commits: if the version was already changed as the owner decided, it waits for that
  person to look again. Otherwise `/tatty-plan <identifier>` brings the remarks to the
  owner. Don't repeat the remarks or ask about them here.
- **Any other state:** say what it waits for, with the link, and that
  `/tatty-plan <identifier>` carries on with it. If nobody has approved it yet, only
  the approval is missing.

Then look for [ready units of other features](#ready-units-of-other-features), also if
this feature has shipped. They belong under **Start now** below, and are reported even
if nothing else of this feature is.

Then report the units, if there are any. First see whether the feature is at its end:

- **`# shipped`:** say that it has shipped and when, link the record, give the
  **Start now** list if other features have ready units, and stop.
- **Every unit is `done`, and nothing waits for approval:** the cut was missed.
  [Ship the feature](#ship-the-feature) now, starting with any work for after the
  merge that was missed too.
- **`# dropped`:** say that it was dropped and when. If the folder holds only the
  record, link that and stop. Otherwise the cut is still to come:
  - If a unit's pull request is open, or something that was merged isn't
    documented, say that `/tatty-plan <identifier>, drop it` finishes the rest. If
    a pull request with that documentation is open already, link it instead and
    say that the cut waits for its merge.
  - Otherwise finish the cut as section 6 of
    `<common>/../tatty-plan/stages/drop.md` says.

Otherwise say in plain words, with each unit's name from the breakdown and not
only its ID:

- **Start now:** every `ready` unit, each with the line that starts it:
  `/tatty-build <identifier> <unit>`. A ready unit of another feature is listed with
  that feature's name, and its line has that feature's identifier:
  `/tatty-build <its identifier> <unit>`;
- **Waiting for you:** units `in-review`, with links. If a pull request's
  `auto_merge` is on, say instead that it merges by itself once its checks pass;
- **Under way:** units `building` or `out-of-date`, with links. An out-of-date
  unit's own thread has to fetch the plan and carry on;
- **Held by a change to the plan:** the units that the waiting change holds, with the
  link to its pull request;
- **Waiting for other units:** what each one waits for, with
  [waits for other features](#waits-for-other-features) by name and where they stand.
  If nothing can start because the go-ahead is missing, say that instead;
- **Done:** the merged units, and every check that was left unticked;
- **Couldn't be read:** each other feature whose units couldn't be read, and why;
- anything on any other line that starts with `# `, such as two pull requests for
  one unit.

Leave out empty groups. If this is a project thread, send the project the
"Start now" list, also for a shipped feature, and ask it to start one thread for
each. Start none yourself.
