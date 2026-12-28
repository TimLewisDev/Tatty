# Stage: whole plan and sign-off

Looks at the plan as a whole, asks the engineer to sign it off, and then
completes it. `SKILL.md` says how the challenge and saving work.

## 1. Challenge the whole plan

Every earlier row must be `Closed`. If one isn't, finish it first. Run the
challenge with `lenses/whole-plan.md`; its stage name is `Whole plan`.

If the engineer skipped this challenge or an earlier one, check what it would
have: go through the plan's sections and confirm that every statement about how
things work today points to a line that says so at `BASE_SHA`, or says what was
searched and at which commit.

Record your view of every challenge. Then sort them:

- **A real choice, or a change to something the engineer agreed:** put them all
  to the engineer in one list. Apply the answers and close the row before you
  ask for sign-off.
- **Only fixes with one sensible answer:** they can go out with the sign-off
  request below, each with exactly what would change. The sign-off then accepts
  them. Until it comes, they stay open and unapplied.

Close Whole plan and save ("<Feature>: whole plan challenged (draft)"). When its
fixes went out with the sign-off request, do this once they are accepted and
applied, before section 3.

## 2. Ask for sign-off

Run `features.sh check "<plan folder>"` first. A clash that came up since the design
was agreed is asked and written down before you go on, as `SKILL.md`, **Other
features**, says.

No blocking proposal and no blocking question may be open. Set Sign-off to
`In progress`, save, and send one message that a phone can show without much
scrolling:

- the link to the plan on GitHub;
- what gets built, in three to five plain sentences or bullets;
- what is left out;
- what changed since they last saw it, and each fix that the sign-off accepts;
- anything not proven yet;
- the request: "If you're happy with the whole plan, reply **sign off**. Or tell
  me what to change."

Run `bash "<common>/scripts/approval.sh" setting "<plans checkout>/<project>"`
before you send it. If it prints `on`, add one line: someone else has to approve
the plan on GitHub afterwards, and whom should you ask? Say that you need their
GitHub login, and that without one the owner gets a link to pass on. If it prints
`off`, add nothing.

**What counts.** Only clear words from the plan's owner about the whole plan, such as
"sign off", "signed off" or "I approve the plan". "Looks fine", "ok", "agree to
all", a thumbs-up and silence do not. When the reply is warm but unclear, ask
once: "Is that your sign-off for the whole plan?" A yes to that question counts.
When someone other than the owner signs off, do as `<common>/owners.md` says.

"Sign off, but change X" is a change first. Make it, show it, and ask again,
unless X is exact and leaves nothing to decide. Then make it, sign off, and say
what you changed.

## 3. Complete the plan

Do this after the sign-off, in the same turn if you can. Until step 5 the Status
line stays `Draft`, with `Next: complete the plan (signed off by <login>,
<time>)`, so that another thread can finish it without asking again. `<time>` is
when the owner wrote the words that count, in UTC, such as
`2026-03-04T09:30:00Z`. If you can't see when that was, use the time you read
them.

**If the project asks for a second approval** (`approval.sh setting` prints `on`),
the plan is completed in a version that waits. Read "The second approval" in
`<common>/owners.md`, and follow "Asking for it" there. These are the differences:

- Before step 1, save the waiting Status and the Signed off by line on `main`, and
  start this thread's branch. Do steps 1 to 6 on that branch. Where you would save,
  commit and push it instead.
- In step 5, leave the waiting Status as it is. The Signed off by line is there
  already. The rest of the step stays the same.
- In step 6, don't touch `Ideas.md`. Write each change to
  `<draft>/ideas.md`, as `add: - <idea>` or `remove: - <idea>`.
- In place of step 7, open the pull request, add the waiting line, and ask for the
  approval. Tell the owner that the plan is finished, who has to approve it, and
  the link. Then end the turn. Section 4 comes once the version is in effect.

1. **Steps.** Turn each outline entry into the full step that
   `templates/tech-plan.md` shows, one per response: write
   `<draft>/parts/§<N>.md`, remove the outline, then `assemble.sh insert` them
   before `## Affected Files`. Each step holds what its builder needs:
   signatures, constants, exact strings, precedents at `path:line`, and a **Done
   when** list of checks someone can observe, each citing what it proves. Leave
   planning IDs out of code snippets. Leave out test plans, rollout plans,
   monitoring and unrelated clean-up unless they were asked for.
2. **A decision nobody made.** If writing a step brings one up, stop, ask, and
   get their sign-off on the change. Never settle it quietly.
   Small details that were filled in, such as the wording of a message, need no
   new sign-off, but list them in the next message so that they can be changed.
3. **The rest.** Correct **Affected Files**, so that it names every file of the full
   steps, and fill in **Open Items**. Write **In short**: three to five plain
   sentences that add nothing, ending with the IDs they cover.

   Then run `features.sh check "<plan folder>"` again. Ask about a clash that is new
   before step 5, as `SKILL.md`, **Other features**, says. The Status stays `Draft`
   until it has a row.
4. **Check.** Fix every problem:
   - `verify-refs.sh --ref "$BASE_SHA" --only-problems "<plan>"`
   - `check-planning-ids.sh --md "<plan>"`
   - `ids.sh anchor "<plan>"`
   - `ids.sh xref "<plan>" "<plan>" "<proposals>" "<challenges>"`: no
     `UNDEFINED` row
   - `donewhen.sh "<plan>"`: every step is listed and every item cites an ID
   - every file a step names is in **Affected Files**, and the reverse
   - no accepted challenge or decided proposal is still waiting to be applied
     (`challenges.sh status`, `proposals.sh status`)
5. **Mark it.** Set the Status line to `Signed off <YYYY-MM-DD> · **Revision:** 1
   (see Change Log)`, add `- **Signed off by:** <login>, <time>` under the
   Owner line, with the login and time from `Next`, delete the draft-only Stages
   table, fix the header links, and add the first Change Log row.
6. **Bring the ideas list up to date.** Not before this step, because any save
   takes the list along. In `<project>/Ideas.md`, made from `templates/ideas.md`
   if there is none:
   - add each idea in `fi-notes.md` that is worth doing later and isn't on the
     list yet, as one line, using only what the notes and the plan say. Something
     that was decided against for good is not an idea;
   - if this feature came from an idea on the list, copy that line to the plan's
     **Idea** line and take it off the list.
7. **Save** ("<Feature>: signed off at revision 1"). The plan and the list go in
   the same save.

## 4. Offer the breakdown

Tell the engineer that the plan is finished, with its link, in two or three
lines. Offer to split it into units that threads can build, which is
`tatty-breakdown`, and start it when they say yes. Nothing is built yet: that
needs a separate go-ahead, asked for at the end of the breakdown.
