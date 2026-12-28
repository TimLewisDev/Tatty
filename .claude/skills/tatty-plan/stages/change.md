# Changing a signed-off plan

Turns one answer into a new revision of the plan and an updated breakdown. This
is the only way a signed-off plan changes, apart from its Owner line. A
building thread never edits one: it stops, asks, and waits for the new revision.

Use it when a building thread meets something the plan does not settle, or when
the engineer wants something changed.

A shipped or dropped plan is never changed. What is wanted now is a new feature
with its own identifier: say so, and start it as `SKILL.md` says.

## 1. Read the latest

Bring the plans checkout up to date first (`SKILL.md`, **The plans checkout**),
because the plan may have changed since this thread last read it. Read the plan's
header and Change Log, the entries the question touches, and the breakdown's
**Work Units** table. If the breakdown exists, see where each unit stands:

```
bash "<common>/scripts/units.sh" "<project>/<Prefix>"
```

If the plan already answers the question, nothing changes. Go straight to step 7
and say so: the building thread waits until it hears either that the plan was
updated or that no change is needed.

## 2. Get the answer

The answer has to be the owner's. Their own words count wherever they wrote them,
including in the building thread, when that message is attached or you can read
it. If they have answered, don't ask again. If someone else answered, do as
`<common>/owners.md` says.

If they have not, ask once: what the building thread found, the options and what
each leads to, your recommendation, and which units would wait or be added. If
the building thread already asked, don't ask a second time in another place;
wait for that answer.

A change that contradicts something agreed is settled first. Show them both
statements and ask which one gives way.

## 3. Work out what it touches

- **Plan entries.** Follow the change from requirements to approach, constraints,
  decisions, steps, **Done when** checks and **Affected Files**. `grep -nw` each
  ID that changes. Read each hit and decide; a mention alone is not a reason to
  change it.
- **Units.** A unit is affected when its tasks, files or checks would come out
  differently. The unit that asked is always affected, because it is waiting for
  this revision. Name every other unit you leave alone, and be able to say why.
- **New facts.** Check any new path or behaviour in the code on the current base
  branch before it goes in. Every statement about today points to a line, or says
  what was searched and at which commit.

### Whether it needs a second approval

Run `bash "<common>/scripts/approval.sh" setting "<plans checkout>/<project>"`. If
it prints `off`, go on with section 4, and say nothing about it.

If it prints `on`, sort the change with the two lists in `<common>/owners.md`,
"What needs it". Tell the engineer in a sentence which kind it is, and why.

- **It needs none:** go on with section 4. End the text of its Change Log row with
  `No second approval: <reason>`.
- **It needs one:** go to section 8, which says how sections 4 to 7 differ.

If another change to this plan waits already, whatever the setting is, see "While
another change waits" in section 8 as well.

## 4. Change the plan

- Reword the entries. Under each, add `*Amended <YYYY-MM-DD> (rev <N>):* was
  "<old text>". <why>`. For a table row, put the note below the table and start
  it with the row's ID.
- A new entry takes the next unused ID. A removed one keeps its ID, with its text
  struck through and marked `(removed <YYYY-MM-DD>, rev <N>)`.
- A choice between real alternatives is recorded as a decided proposal and a
  `CD`. If it replaces an earlier choice, supersede that proposal.
- When a merged unit built a step, leave that step as it is. Put what is now
  missing in a new step with the next number, and say where it comes in the order.
- Raise **Revision** by one, once for each save, however many entries it changes.
  Leave the sign-off date and the **Signed off by** line, and add
  `last amended <YYYY-MM-DD>` to the Status line.
- Add a Change Log row that names the affected units: `| <N> | <date> | <what
  changed, and why>. Affects WU3, WU5 | <IDs> | <who asked, e.g. "question from
  WU3"> |`.
- Update **In short** only if what it says is no longer true.
- If the change leaves something for later, add it to `<project>/Ideas.md` as one
  line, in the same save.

The answer covers what it says. If it opens another real choice, ask that too
before you save.

### Look for new clashes

Run `features.sh check "<plan folder>"`. Ask about a clash that is new before you
save, and write the answer, as `SKILL.md`, **Other features**, says. What it prints
about units is settled in section 5.

### Make a plan wait for another one

This is how a signed-off plan gets an `after` row, whether it is the plan you are
changing or another one that the same person owns.

1. Run `units.sh` for the plan that will wait, and look at its units that change a
   shared file. One is merged if it is `done`, being built if it has an open pull
   request, draft or not, and otherwise not started.
   - **A version of that plan waits for approval:** change nothing there. The clash
     stays `undecided`.
   - **All of these units are merged:** nothing is left that could wait. Say so, and
     ask for one of the other answers.
   - **It is the plan you are changing:** it can always wait when its owner says so.
   - **It is another plan of the same owner:** it can wait if none of these units is
     being built. Merged ones don't count. If one is being built, change nothing
     there: the clash stays `undecided` until its pull request is merged or closed.
     Then write the answer that the owner gave, starting again from this step.
2. Add the `after` row with the shared files to its **Other Features**, and give it a
   new revision and a Change Log row, as above.
3. In its breakdown, add the other feature to **Depends on** of each unit that changes
   a shared file and hasn't started: `ABC-2`, or `ABC-2/WU3` if one unit of it is
   enough. Set those units' **Needs revision** to the new number. For the wait alone, a
   unit that is being built carries on and keeps its number, and a merged one stays as
   it is. A plan that isn't split yet gets its waits when it is.

If the project asks for a second approval, sort the change like any other. Which files
change and the order of the work need none.

### Narrow a wait

When a unit waits for a whole feature and only some units of that feature matter to
it, its owner can agree to wait for those alone. Replace `ABC-2` in the unit's
**Depends on** with them, such as `ABC-2/WU3, ABC-2/WU4`. For a wait because of a
clash, these are all units of the other feature that change a shared file. The row in
**Other Features** stays. The plan gets a new revision and the unit's **Needs
revision** the new number.

## 5. Change the breakdown

Skip this if there is no breakdown yet. `breakdown-rules.md`, "Changing the
breakdown", has the rules. Edit the finished document only, card by card.

- **An affected unit that is not merged:** change its tasks and checks, and set
  its **Needs revision** to the new number. This holds whether its thread has not
  started, is building, or has its pull request ready.
- **A merged unit:** leave it exactly as it is, number included. If it now lacks
  something, add a new unit with the next number, its own tasks and checks,
  `Needs revision` set to the new number, and the units it depends on. Make the
  units that need the new work depend on it.
- **One unit stays last.** If no unit depends on the new one, it becomes the last:
  it depends on every other unit that nothing waits for, and takes over the list
  of decisions, with its box for the engineer and any work for after the last
  merge. Move these from the card that had them, unless that unit is merged. Then
  leave its card alone, and only give them to the new unit.
- **Every other unit:** leave its number alone, so that its thread carries on.
- Keep the **Work Units** table, the **Task Map** and **Coverage** in step with the
  cards, and the header's `plan read: revision <N>`. Write unit IDs separated by
  commas, never as a range, because `units.sh` reads them.
- Each changed or new **Done when** check stands word for word on exactly one unit
  that is not merged (`donewhen.sh "<plan>"` lists them). If a check moved, renumber
  that unit's `checks` block to match.
- The go-ahead still holds for work the engineer has just agreed to. Leave its
  line alone.

## 6. Save, then check

1. Run `ids.sh xref "<plan>" "<plan>" "<proposals>" "<challenges>" "<breakdown>"`
   and `ids.sh anchor "<plan>"`, and fix each `UNDEFINED` or missing row. Then run
   `features.sh check "<plan folder>"`: `link` and `circle` have to be gone, and
   `unheld` for each unit that hasn't started. The script can't see which have. If
   `unheld` names a unit that is being built or merged, which `units.sh` shows, leave
   it alone. It needs no wait and no question.
2. Run `units.sh` again. If an affected unit was merged in the meantime, treat it
   as merged: put it back as it was, and add a new unit instead.
3. Save the plan and the breakdown together: `save-plan.sh "<plan folder>"
   "<Feature>: revision <N>, <what changed>"`. If another thread has also raised
   the revision, take the next number and check that both changes still fit.
4. Run `units.sh` once more. An affected unit whose pull request is open, draft or
   not, shows as `out-of-date` until its thread takes up the new revision. A new
   unit shows as `ready` or `waiting`.

## 7. Tell the project

- Send the project's main chat one message that opens with which of the two it is:
  - **The plan was updated:** the feature, the new revision, what was decided in a
    sentence, the units that changed and the units that were added. Ask it to have
    the changed units' threads fetch the plan and carry on from the new revision,
    and to start any unit that is ready.
  - **No change is needed:** the unit that asked, and where the plan already gives
    the answer. Ask it to have that unit's thread carry on from where it stopped.
- If you know the thread that asked, tell it directly too.
- Tell the engineer in two or three plain lines what the plan now says, which
  parts of the build wait or are added, and that everything else carries on.

## 8. A change that needs a second approval

Follow "Asking for it" in `<common>/owners.md`, with these differences from the
sections above:

1. Do sections 4 and 5, and steps 1 and 2 of section 6, in the version on this
   thread's branch. The plan and the breakdown on `main` stay in force. An idea for
   later goes in `<draft>/ideas.md`, not in `Ideas.md`.
2. In place of the save, ask for the approval. After `holds`, the waiting line names
   each affected unit that isn't merged. A unit that only the version adds isn't
   named, because the breakdown on `main` doesn't have it.
3. Run `units.sh`. It prints the pull request first, and each held unit as `waiting`.
4. In place of section 7, tell the project which units are held, and that their
   threads should stop and wait. The others carry on. Tell the engineer the same,
   with the link and who has to approve.

**When it is approved,** run `units.sh` before `approval.sh apply`. A held unit
that is `done` was merged meanwhile. Put it back as it was in the version, add a new
unit for what it now lacks, as section 5 says, and take it off the waiting line.
Then push, and wait for a new approval.

**Once it is in effect,** do step 4 of section 6 and section 7, and say that the
held units can go on.

**If it is given up,** tell the project that the held units can go on as they were.

### While another change waits

- **The new change needs no approval, or the setting is off:** do sections 4 to 7
  on `main` as usual, so that it takes effect at once, and leave the waiting line
  there. A held unit gets its new card and stays held. Then bring the waiting
  version up to date: merge `origin/main` into its branch, and keep both changes.
  The version's revision has to be one above the one on `main` now, so correct it
  in the Status line, the notes, the Change Log, the units' **Needs revision** and
  the waiting line, there and on `main`. Push, tell the engineer that this new
  version is the one to approve, and ask the approver again.
- **It needs one too:** make it part of the version that waits, and push. Add the
  units that it affects after `holds`, in the version and on `main`. Then ask the
  approver again.
