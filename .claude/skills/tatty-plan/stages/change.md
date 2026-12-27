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
   and `ids.sh anchor "<plan>"`, and fix each `UNDEFINED` or missing row.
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
