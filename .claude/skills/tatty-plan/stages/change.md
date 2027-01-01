# Changing a signed-off plan

Turns one answer into a new revision of the plan and an updated breakdown. This is the
only way a signed-off plan changes, apart from its Owner and Claude Project lines. Use it
when a building thread meets something the plan does not settle, or when the engineer
wants something changed.

A shipped or dropped plan is never changed. What is wanted now is a new feature with its
own identifier: say so, and start it as `SKILL.md` says.

## 1. Read the latest

Bring the plans checkout up to date first. Read the plan's header and Change Log, the
entries the question touches, and the breakdown's **Work Units** table. If there is a
breakdown, see where each unit stands: `units.sh "<product>/<Prefix>"`.

If the plan already answers the question, nothing changes. Go to step 6 and say so,
because the building thread waits until it hears either way.

## 2. Get the answer

- **It is the owner's to decide** (`<common>/owners.md`): their own words count wherever
  they wrote them, also in the building thread, when that message is attached or you can
  read it. If nobody has asked them yet, ask once: what was found, the options and what
  each leads to, your recommendation, and which units would wait or be added. If the
  building thread asked already, wait for that answer.
- **It is Claude's to settle:** settle it, change the plan, and say so in step 6.

A change that contradicts something agreed is settled first: show both, and ask which one
gives way.

**If `approval.sh setting "<plans checkout>/<product>"` prints `on`,** sort the change as
"What needs it" in `<common>/second-approval.md` says, and tell the engineer in a sentence
which kind it is and why. If it needs none, end its Change Log row with
`No second approval: <reason>`. If it needs one, follow section 7. If another change to
this plan waits already, whatever the setting is, read the end of section 7.

## 3. Change the plan

Follow the change through requirements, approach, limits, decisions, steps, **Done when**
checks and **Affected Files**. `grep -nw` each ID that changes, and judge each hit. Check
every new path or behaviour in the code on the current base branch.

- Reword the entries. Under each, add `*Amended <YYYY-MM-DD> (rev <N>):* was
  "<old text>". <why>`. For a table row, put the note below the table and start it with
  the row's ID.
- A new entry takes the next unused ID. A removed one keeps its ID, with its text struck
  through and marked `(removed <YYYY-MM-DD>, rev <N>)`.
- A choice of the owner's between real options is a decided proposal and a `CD`. If it
  replaces an earlier one, supersede that proposal.
- Leave a step that a merged unit built as it is. Put what is missing in a new step with
  the next number, and say where it comes in the order.
- Raise **Revision** by one for each save. Leave the sign-off date and the **Signed off
  by** line, and add `last amended <YYYY-MM-DD>` to the Status line.
- Add a Change Log row that names the affected units: `| <N> | <date> | <what changed,
  and why>. Affects WU3, WU5 | <IDs> | <who asked, e.g. "question from WU3"> |`.
- Something left for later is one line in `<product>/Ideas.md`, in the same save.

If the answer opens another choice of the owner's, ask that too before you save. Run
`features.sh check "<plan folder>"`: a clash that is new is asked and written down first,
as `<common>/other-features.md` says.

## 4. Change the breakdown

Skip this if there is none yet. Edit the finished document, card by card.

A unit is affected when its tasks, files or checks would come out differently. The unit
that asked always is, because it waits for this revision. Be able to say why you leave
every other one alone.

- **An affected unit that is not merged:** change its tasks and checks, and set its
  **Needs revision** to the new number, also if it is being built or its pull request is
  ready.
- **A merged unit** is never reopened. Leave it exactly as it is, number included. What it
  now lacks becomes a new unit with the next number, `Needs revision` set to the new
  number, and the units it depends on. Make the units that need the new work depend on it.
- **One unit stays last.** If nothing depends on the new one, it becomes the last: it
  depends on every other unit that nothing waits for, and takes over the list of decisions
  with its box, and any work for after the last merge. Take these off the card that had
  them, unless that unit is merged.
- **IDs are stable.** Never renumber or reuse one. A split task becomes `T07a` and `T07b`.
  A removed one is marked `Dropped`, with the reason.
- Keep the **Work Units** table, the **Task Map**, **Coverage** and the header's
  `plan read: revision <N>` in step with the cards. Write unit IDs separated by commas,
  never as a range.
- Each changed or new **Done when** check stands word for word on exactly one unit that is
  not merged (`donewhen.sh "<plan>"` lists them). Renumber a `checks` block to match.
- Leave the go-ahead line alone. It covers work the engineer has just agreed to.

### Make a plan wait

This is how a signed-off plan gets an `after` row, this one or another of the same owner.

1. Run `units.sh` for the plan that will wait, and look at its units that change a shared
   file. This plan can always wait when its owner says so. Another one can if none of
   these units has an open pull request and no version of it waits for approval. If it
   can't, change nothing there: the clash stays `undecided` until that is over. If all of
   these units are merged, nothing is left that could wait, so ask for another answer.
2. Add the `after` row with the shared files, with a new revision and a Change Log row.
3. In its breakdown, add the other feature to **Depends on** of each unit that changes a
   shared file and hasn't started: `ABC-2`, or `ABC-2/WU3` if one unit of it is enough.
   Raise those units' **Needs revision**. A unit that is being built carries on as it is.

### Narrow a wait

When a unit waits for a whole feature and only some units of it matter, its owner can
agree to wait for those alone. Replace `ABC-2` in its **Depends on** with them, such as
`ABC-2/WU3, ABC-2/WU4`. For a wait because of a clash, these are all units there that
change a shared file. The row in **Other Features** stays. The plan gets a new revision,
and the unit's **Needs revision** that number.

## 5. Check and save

1. Run `plan-check.sh "<plan folder>"` and correct each `problem` that this change brought
   in, then `features.sh check` again: `link` and `circle` have to be gone, and `unheld`
   for each unit that hasn't started.
2. Run `units.sh` again. If an affected unit was merged in the meantime, put it back as it
   was, and add a new unit instead.
3. Save the plan and the breakdown together: `save-plan.sh "<plan folder>" "<Feature>:
   revision <N>, <what changed>"`. If another thread also raised the revision, take the
   next number and check that both changes still fit.
4. Run `units.sh` once more. An affected unit with an open pull request shows as
   `out-of-date`, and a new one as `ready` or `waiting`.

## 6. Tell the project

Send the project's main chat one message, and the thread that asked too if you know it:

- **The plan was updated:** the feature, the new revision, what was decided, and the units
  that changed or were added. Ask it to have the changed units' threads fetch the plan and
  carry on, and to start any unit that is ready.
- **No change is needed:** the unit that asked, and where the plan gives the answer. Ask
  it to have that thread carry on.

Tell the engineer in two or three plain lines what the plan now says, what you settled
yourself, and which parts of the build wait or are added.

## 7. A change that needs a second approval

Follow "Asking for it" in `<common>/second-approval.md`, with these differences:

1. Do sections 3 and 4, and steps 1 and 2 of section 5, in the version on this thread's
   branch. The plan and the breakdown on `main` stay in force. An idea for later goes in
   `<draft>/ideas.md`.
2. In place of the save, ask for the approval. After `holds`, the waiting line names each
   affected unit that isn't merged, apart from one that only the version adds.
3. Run `units.sh`. It prints the pull request first, and each held unit as `waiting`.
4. Tell the project which units are held, and that their threads should stop and wait. Tell
   the engineer the same, with the link and who has to approve.

**When it is approved,** run `units.sh` before `approval.sh apply`. If a held unit was
merged meanwhile, treat it in the version as section 4 says, take it off the waiting line,
push, and wait for a new approval. **Once it is in effect,** do section 6, and say that the
held units can go on. **If it is given up,** tell the project that they go on as they were.

### While another change waits

- **The new change needs no approval, or the setting is off:** do sections 3 to 6 on `main`
  as usual, and leave the waiting line there. A held unit gets its new card and stays held.
  Then bring the waiting version up to date: merge `origin/main` into its branch and keep
  both changes. Its revision has to be one above the one on `main` now, so correct it in
  the Status line, the notes, the Change Log, the units' **Needs revision** and the waiting
  line, there and on `main`. Push, and ask the approver again.
- **It needs one too:** make it part of the version that waits, and push. Add the units it
  affects after `holds`, in the version and on `main`. Then ask the approver again.
