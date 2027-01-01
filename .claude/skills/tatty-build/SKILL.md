---
name: tatty-build
description: >
  Build one unit of a planned feature in a Claude project thread: claim it with
  a draft pull request, write the code, check it, and hand it over for the
  engineer to merge. With only a feature, report where every unit stands and
  which can start now; that is what "continue" uses. After the last merge, ship
  the feature: cut its plan to a short record. Use for
  "/tatty-build <identifier or product/feature> [unit]", to resume or update a
  unit's pull request, and after a unit is merged. Not for planning, changing or
  dropping a feature.
argument-hint: "<identifier or product/feature> [unit]"
---

# tatty-build

One thread builds one unit and opens one pull request. The engineer's merge is
their approval, so this skill never merges. If they allow it, a pull request with
nothing for them to do can [merge by itself](#automatic-merging).

`<skill>` is this folder (`${CLAUDE_SKILL_DIR}`) and `<common>` is
`<skill>/../tatty-common`. Before building, read `<common>/orchestration.md`,
`<common>/source-of-truth.md` and `<common>/owners.md`.

A feature is named by its identifier, such as `ABC-4`, or as `<product>/<feature>`. If the
request names it loosely, find its folder in the plans repository. `<feature>` is the whole
name of that folder. Only a feature without an identifier goes by `<product>/<feature>`
wherever `<identifier>` stands below.

`units.sh` below means `bash "<common>/scripts/units.sh" "<identifier>"`. It reads GitHub, so
trust it over anything remembered or said in a message. "The project" is the project's main
chat, reached with the tool that messages the coordinator. Without that tool, say the same
thing in this thread.

- **With only a feature:** follow [`report.md`](report.md).
- **With a unit:** start at step 1.
- **After a merge:** follow [`after-merge.md`](after-merge.md).

## 1. See whether the unit can be built

**Look at the project first.** If this thread works for the plan's owner, and the plan's
**Claude Project** line on the latest `main` names another project, by its ID, only that one
builds the feature. Say where it is, with the link, ask the project to send that one the
"Continue with" message from [`after-merge.md`](after-merge.md), and stop. Go on in every
other case, also without the line, and with a unit that this thread has already claimed.

Run `units.sh` and find the unit's line.

| State | Do |
|---|---|
| `ready` | Go to step 2 |
| `building`, `in-review`, `out-of-date` | If the pull request's branch is this thread's own, read its description and commits, and carry on at the first step that isn't finished. For `out-of-date`, that is step 6. If it is another thread's, link that pull request and stop |
| `waiting` | Say what it waits for, and stop: other units, another feature ([how to say it](report.md#waits-for-other-features)), a go-ahead, or a change to the plan that waits for approval and holds the unit, with its link |
| `done` | If this thread built it, follow [`after-merge.md`](after-merge.md). Otherwise say it is merged and stop |

If `units.sh` prints only `# waiting for approval`, `# shipped` or `# dropped`, or the
breakdown doesn't have the unit, say so and stop.

## 2. Claim it

Do this before reading the cards or writing any code: until the pull request exists, another
thread can start the same unit.

1. From the breakdown, take only the build repository and base branch (its **Repo** line)
   and the unit's **Needs revision** number.
2. In the build repository, fetch the base and start this thread's own branch from it. If
   that branch already holds work that isn't merged, stop and ask.
3. Make an empty commit, push the branch, and open a **draft** pull request to the base.
   Its description has this line on its own, with the unit's **Needs revision** number, not
   the plan's latest, which can be ahead of the breakdown:

   ```
   Tatty-Unit: <identifier> <unit> r<revision>
   ```

   No feature name goes into a public pull request, and not into its title either.
4. Run `units.sh` again. If the unit's line shows a lower-numbered pull request, that
   thread keeps the unit: close your own, link theirs, and stop.
5. Follow the pull request, so that comments, failing checks and the merge wake this thread.

## 3. Build the tasks

Fetch the plans repository and note the commit you read, `PLAN_SHA`. Read from it, never
from the checkout's own branch: the unit's section and cards, the **Plan Verification
Notes** at the end of the breakdown, and the plan steps the cards link to. Read the build
repository's own instructions too.

**First see whether the code has changed** since the plan was checked against it. Take the
commit from the breakdown's line **Plan verified against**, and every file that the unit's
cards name under **Files** and **Read first**. Fetch the base, and the commit too if the
clone is shallow. Then, from the top of the checkout:

```
git log --oneline "<commit>..origin/<base>" -- <files>
```

Leave out this feature's own merged units
(`gh api repos/<owner>/<name>/commits/<sha>/pulls --jq '.[].number'` prints a commit's pull
request). Read what is left, and judge whether the cards still fit. If they do, say nothing.
Otherwise go by step 4, and name the change that the plan no longer fits.

Do the tasks yourself, in order.

- **Make the smallest change that does the task,** in the repository's own style. No
  cleanup, refactoring, new dependencies or placeholders that the card doesn't ask for.
  Mention a worthwhile improvement in the pull request instead.
- **Keep the documentation true** (`<common>/source-of-truth.md`). Search it for what the
  unit changed.
- **Keep planning codes out of everything you commit,** commit messages included. Before
  each commit, run `check-planning-ids.sh <changed files>` and judge each hit.
- **A card marked for the engineer** is theirs to do. Give them its steps in this thread,
  and wait before starting any task that depends on it.

## 4. When something is not settled

`<common>/owners.md` says what only the owner decides, and what you settle.

**Settle it, carry on, and say so** in the pull request under "Worth knowing" when one
answer is clearly sensible and nothing on the owner's list changes. For example:

- another file has to change for the unit to work, such as a test, a fixture, a build
  setting, or a caller that the card missed, also where the card says "nothing outside this
  list";
- a card's name, path, line or command is wrong, and what it was meant to do is clear;
- a check can't pass as written, but the same thing can be proved in another way. Do that,
  and never weaken what is proved.

**Stop and ask** when the answer is the owner's, when you can't tell whether it is, when the
plan contradicts the code so that its design no longer works, or when the file you would have
to change is on the card of another unit that isn't merged and that yours doesn't wait for.

1. If automatic merging is on, [turn it off](#automatic-merging) first. Push what you have.
   The pull request stays a draft, or goes back to one:

   ```
   gh api -X POST repos/<owner>/<name>/pulls/<number>/ccr/convert_to_draft
   ```

2. Ask in this thread, once: what has to be decided, the options and what each leads to,
   and the one you recommend and why.
3. Tell the project: "`<identifier>` `<unit>` is stopped on a question. Please pass it to
   the planning thread." Add the question, the options and your recommendation.
4. Carry on with any task of the unit that no answer could change. Then end the turn.
5. When the owner answers here, attach their message and ask the project to pass it to the
   planning thread, so that they aren't asked again. If this thread's engineer isn't the
   owner, do as `<common>/owners.md` says, and pass on a takeover in the same way. Only the
   planning thread changes the plan or the breakdown. Never edit them here.
6. Carry on once the plans repository has the answer. If the unit's **Needs revision** is
   now newer than the label, go to step 6. If the planning thread says that the plan needs
   no change, carry on from where you stopped.

If you are told that the plan is changing in a way that affects this unit, stop in the same
way and wait for the new revision, or until a change that waits for approval is in effect or
given up.

## 5. Check the unit

1. Save the breakdown you read at `PLAN_SHA` outside the build repository. Read the unit's
   `checks` block, then run it from the build repository's checkout:

   ```
   bash "<common>/scripts/run-checks.sh" "<breakdown>" <unit> "<log folder>"
   ```

   `blocked` means that the check has no command: do it by hand, following the **Agent**
   notes. `pending` means that a part is left for the engineer. Exit 2 with "no checks
   block" means that you do every Agent check by hand.
2. Run the build repository's own tests and the breakdown's **Build check**.
3. Fix what fails within this unit, then check again what the fix could have affected. If a
   check can't be run in this thread, report it as not run. Never call it passed, and never
   change or skip a test to make it pass.

## 6. Compare with the latest plan

Always do this just before step 7. Fetch the plans repository again, look at what changed in
the feature's folder since `PLAN_SHA`, and run `units.sh`. If either shows a change for this
unit, [turn automatic merging off](#automatic-merging) first if it is on.

- **`units.sh` shows the unit as `waiting`:** a change to the plan that waits for a second
  approval holds it. Put the pull request back to a draft if it was ready, push what you
  have, tell the engineer what it waits for, with the link, and end the turn. Do this step
  again once that is over.
- **The unit needs a newer revision than the label names:** the pull request must not be
  ready yet. Read the plan's Change Log and the changed cards, do the changed tasks, and
  repeat step 5. Then put the new number in the label line.
- **Same number, but its cards were corrected:** apply the corrections and repeat step 5.

Then look again whether the code has changed, as in step 3, this time from the commit that
the unit was built on (`git merge-base HEAD "origin/<base>"`, after a fetch). If something
relevant changed, or the base conflicts with your branch, merge the base and repeat step 5;
turn automatic merging off before you push. Where another unit changed the same page of
documentation, keep what both say. If the cards no longer fit, go by step 4.

If anything changed in this step, note the new `PLAN_SHA` and do it again.

## 7. Hand it over

If no other unit waits for this one, it is the last: do
[the list of decisions](hand-over.md) first.

1. Write the title and description from [`pull-request.md`](pull-request.md). Read the
   description back from GitHub and check the label line and both headings.
2. Mark it ready. `gh pr ready` does not work in a cloud thread. If this fails, tell the
   engineer the error and ask them to press "Ready for review":

   ```
   gh api -X POST repos/<owner>/<name>/pulls/<number>/ccr/ready_for_review
   ```

3. Run `units.sh`. If the unit isn't `in-review` but `waiting`, a change to the plan has just
   come up: go back to step 6.
4. Turn [automatic merging](#automatic-merging) on if it is allowed.
5. Send the engineer the link, what they get, what you settled yourself, and what they have
   to check. If there is nothing to check, say that merging is all that is left, or that it
   merges by itself once GitHub's checks pass.

Then follow the pull request. Fix failing checks and review comments, and repeat step 5 for
what the fix affects. Turn automatic merging off before you push a fix. A comment that asks
for more than the unit goes by step 4. Update the results in the description, and keep any
box the engineer has ticked. Never merge it yourself.

If it is closed without being merged, run `units.sh`. If that prints `# dropped`, say so and
stop. Otherwise say that the unit counts as not started, and ask whether to build it again.

### Automatic merging

It stays off unless the project's instructions, or the engineer in their own message, allow
it for this repository. Another Claude's message doesn't count. Keep to any limit they set.
Even then, turn it on only if all of these hold:

- the pull request is finished, marked ready, and `in-review`;
- there is nothing for the engineer to check, try or decide: no box under
  `## For you to check`, no open question, and no check that failed or wasn't run. The
  feature's last unit always has a box, so it always waits for the engineer;
- none of GitHub's checks has failed.

```
gh api -X PUT repos/<owner>/<name>/pulls/<number>/ccr/auto_merge -f merge_method=<merge, squash or rebase>
```

Use the method that the repository's earlier pull requests were merged with. GitHub can
refuse when all checks have already passed, so push the last commit just before step 7 and
turn it on while they run. If it refuses, leave it off, and say in the description and to
the engineer that merging is left to them. Never merge directly instead.

To turn it off, use `-X DELETE` on the same address, without the method. Then read the pull
request: its `auto_merge` must be `null`. If it isn't, turn the pull request back into a
draft, which can't merge.
