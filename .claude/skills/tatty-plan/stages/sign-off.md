# Challenges and sign-off

## 1. Two challenges

| | When | Lens | Stage name |
|---|---|---|---|
| First | The draft is complete: requirements, scope, approach and steps | `lenses/draft.md` | `Draft` |
| Second | The first one's fixes are in the plan | `lenses/whole-plan.md` | `Whole plan` |

A third one, with the second lens and the name `Redesign`, only if the plan was
redesigned after the second: another approach, or steps that were replaced and not just
corrected. Skip one only if the owner says so. Its rows then read
`Closed (challenge skipped: <reason>)`.

For each:

1. Save, so that the helper reads what is on disk.
2. Start one fresh helper with a short prompt that holds only this: "Read
   `<skill>/briefs/challenge.md` and follow it", the stage name, `BASE_SHA`, the first
   free `CH` number, and the absolute paths of the lens, the plan, its proposals and
   challenges, the documents the engineer provided, the repository, `<common>`, and the
   output file `<draft>/challenges/<stage name>.md`. Say nothing about the conversation
   or your own view.
3. Check that the file ends with `<!-- tt:end -->`.
4. Follow `<common>/planning-rules.md`, "Challenges". Settle what is yours, correct the
   plan, and keep what is the owner's for the message below. If a challenge shows that
   the plan can't work without an answer from the owner, ask now.
5. Close the rows, and save.

## 2. Check it

Write **In short**: three to five plain sentences that add nothing to the plan, ending
with the IDs they cover. Then run this, and correct every `problem` apart from the Stages
table and what waits for the owner's answers. Judge each `look`:

```
bash "<common>/scripts/plan-check.sh" "<plan folder>" --repo "<repository>"
```

## 3. The one message

Set Sign-off to `In progress`, save, and send:

- the link to the plan on GitHub;
- what gets built, in three to five plain sentences or bullets, and what is left out;
- **what they have to choose,** as one numbered list: each open choice of theirs, a
  clash with another feature, and each challenge that only they can settle. Each has your
  recommendation, which the plan already follows;
- **what you settled,** in short lines: the choices worth knowing, what the challenges
  changed, and what you kept or put off although a challenge questioned it, with why;
- anything not proven yet;
- the request: "If you're happy with the whole plan, reply **sign off**, which also takes
  my recommendations. Or, for example, 'sign off, but 2 is B'. Or tell me what to change."

If `approval.sh setting "<plans checkout>/<project>"` prints `on`, add that someone else
has to approve the plan on GitHub afterwards, and ask for that person's GitHub login.
Without one, the owner gets a link to pass on.

**What counts.** Only clear words from the plan's owner about the whole plan, such as
"sign off" or "I approve the plan". "Agree to all", "looks fine", a thumbs-up and silence
do not. When the reply is warm but unclear, ask once: "Is that your sign-off for the
whole plan?" A yes to that counts.

**"Sign off, but …"** counts if what they want is exact, or one of the options you gave,
and the plan needs no redesign for it. Make the change, and say what you changed.
Otherwise it is a change first: make it, have it challenged again if it is a redesign,
and send the message again with only what is new.

## 4. Complete it

Do this in the same turn. Until the last step the Status stays `Draft`, with
`Next: complete the plan (signed off by <login>, <time>)`, so that another thread can
finish without asking again. `<time>` is when the owner wrote the words that count, in
UTC, such as `2026-03-04T09:30:00Z`.

**If the project asks for a second approval,** read `<common>/second-approval.md`, and do
the steps below in the version that waits, as "Asking for it" there says.

1. Record the owner's answers in the proposals and challenges, and work them into the
   plan. Write out any step that was only outlined. If that brings up a new choice of
   theirs, stop and ask. List smaller things you filled in when you report back.
2. Run `plan-check.sh` again as above, until no problem but the Stages table is left. A
   clash that is new is asked first.
3. Set the Status line to `Signed off <YYYY-MM-DD> · **Revision:** 1 (see Change Log)`.
   Add `- **Signed off by:** <login>, <time>` under the Owner line, delete the Stages
   table, fix the header's links, and add the first Change Log row.
4. Only now, because any save takes the list along, bring `<project>/Ideas.md` up to date
   (from `templates/ideas.md` if there is none). Add each idea from `fi-notes.md` that is
   worth doing later. If this feature came from an idea, copy that line to the plan's
   **Idea** line and take it off the list.
5. Save ("<Feature>: signed off at revision 1").

Tell the engineer that the plan is finished, with its link. Offer to split it into units
that threads can build, which is `tatty-breakdown`, and start that when they say yes.
Nothing is built before a separate go-ahead at its end.
