---
name: tatty-plan
description: >
  Plan a feature in a Claude project thread, from a description to a signed-off
  tech plan saved on GitHub, by asking the engineer short numbered lists of
  questions. Use when someone wants to plan, design or scope a feature before
  any code is written, wants to carry on with a saved plan, or needs a
  signed-off plan changed, including when a building thread has asked a
  question that the plan does not settle. Also use it to drop a feature: when
  the engineer says to drop, cancel or give up one that is planned or partly
  built, and to turn the second approval of plans on or off for a project.
argument-hint: <a description, an identifier, or project/feature>
---

# tatty-plan

```
/tatty-plan <a description of the feature>     start a plan
/tatty-plan <identifier>                       carry on with a saved one, or change it
/tatty-plan <project>/<feature>                the same, by name
/tatty-plan <identifier>, drop it              give a feature up
/tatty-plan turn on the second approval for <project>
                                               or off: whether someone else approves its plans
```

With no input, ask one question: "What would you like to plan? A sentence or two
is enough."

## Before you start

`<skill>` is this folder (`${CLAUDE_SKILL_DIR}`) and `<common>` is
`<skill>/../tatty-common`. Read `<common>/orchestration.md`,
`<common>/source-of-truth.md`, `<common>/owners.md` and
`<common>/planning-rules.md` first, then only the stage file you need.
`<common>/planning-protocol.md` has the detail; read one section at a time with
`md-section.sh get`.

**The plans checkout.** Plans live in the private `tatty-plans` repository, owned
by the owner of the Tatty repository. Use the thread's checkout, or clone it.
Then switch it to `main` and bring it up to date (`git fetch origin main`,
`git checkout main`, `git merge --ff-only origin/main`).

**Permission to save.** Saving pushes to `main` of `tatty-plans`. If neither the
project's instructions nor the engineer allows that, make it the first question
of your first list, and offer this line for the project's instructions:
"Threads may push plans to the `main` branch of `tatty-plans`." Until they say
yes, keep the draft on disk and save nothing.

**Names.** A feature has an identifier such as `ABC-4`, and its folder is named
`<identifier> <feature>`, such as `ABC-4 Big map`. `<plan folder>` is
`<plans checkout>/<project>/<identifier> <feature>/`, `<Prefix>` is that folder's
whole name, `<plan>` is `<plan folder>/<Prefix> - Tech Plan.md`, and
`<draft>` is `<plan folder>/.tt/<Prefix> - Plan/`.

## Where things stand

Find the feature by its identifier, or by its name with or without one. A plain
name means the feature that is not shipped or dropped.

- **A request to turn the second approval on or off for a project:** this isn't
  about one feature. See [The second approval](#the-second-approval) below.
- **A description:** look for an unfinished plan of the same feature. If there is
  one, say so and carry on with it. Otherwise run the protocol's **Setup** and
  start the first stage.
- **A saved draft:** read its Status line and Stages table, the open question
  lists, and the **At a glance** tables of its proposals and challenges. Say in
  two or three lines where it stands, then carry on from there. Don't ask again
  what was answered.
- **A plan or a change that waits for a second approval:** its header on `main` has
  a line **Waiting for approval**. Run
  `bash "<common>/scripts/approval.sh" check "<plan folder>"`, and do what
  `<common>/owners.md`, "What comes of it", says for the state it prints. A
  question or a new wish for a signed-off plan still goes to `stages/change.md`.
- **A draft whose Status says that it waits for approval, without that line:** the
  owner has signed it off, but nobody was asked yet. Carry on with section 3 of
  [`stages/sign-off.md`](stages/sign-off.md).
- **A signed-off plan, or a question from a building thread:** follow
  [`stages/change.md`](stages/change.md). Nothing else edits a signed-off plan,
  apart from its Owner line when the owner changes.
- **The engineer wants a feature dropped, or its Status is `Dropped` but its full
  plan is still there:** follow [`stages/drop.md`](stages/drop.md).
- **Only a shipped or dropped record:** that is history, not a saved plan. Say
  that it exists and when it was shipped or dropped, start a new feature, and
  show its new identifier. The new one may have the same name.

## The second approval

A project can ask that someone other than the owner approves each plan on GitHub.
Anyone on the team may turn that on or off, in any thread of the project. If the
request doesn't say which project and there is more than one, ask. Then run:

```
bash "<common>/scripts/approval.sh" turn on|off "<plans checkout>/<project>"
```

Tell them what the script says, and what now counts:

- it applies from the next sign-off or plan change;
- plans that are signed off already stay signed off;
- a version that waits for its approval keeps waiting. After turning it off, its
  owner can also sign it off again, and it then counts without one.

When it is turned on, add that the approver needs write access to the plans
repository, and can't be the plan's owner.

## The stages

| Order | Stage file | Settles | Helper's lens |
|---|---|---|---|
| 1 | [`stages/requirements-and-scope.md`](stages/requirements-and-scope.md) | Requirements; Scope & Constraints | `lenses/requirements-and-scope.md` |
| 2 | [`stages/approach-and-design.md`](stages/approach-and-design.md) | Approach; Technical Design | `lenses/approach-and-design.md` |
| 3 | [`stages/sign-off.md`](stages/sign-off.md) | Whole plan; Sign-off | `lenses/whole-plan.md` |

Each file covers two rows of the plan's Stages table, asked together to save the
engineer a round trip. Exploring the code is not a stage: look up what you need
as you go.

Every stage runs the same way:

1. **Ask.** Look up what the repository already answers. Ask the rest as one
   numbered list, with a recommendation for each question.
2. **Record.** Write the agreed answers into the plan. Check them against each
   other and against what was agreed before. Ask what now follows from them in
   the next list.
3. **Challenge.** When the stage looks complete to you, start one fresh helper on
   it (below).
4. **Ask again.** Put its challenges, any questions left, "is this complete?" and
   the next stage's first questions in one list. Leave out a next-stage question
   that depends on an answer in the same list.
5. **Close and save.** Apply the answers. Close the two rows one after the other,
   with one save for each, so that every stage is its own commit.

## The challenge

Never challenge your own plan, and never skip this unless the engineer says to.
Then the row reads `Closed (challenge skipped: <reason>)`.

1. Save, so that the helper reads what is on disk. Set both rows to
   `Challenge pending`.
2. Start one helper with a prompt of 10 to 20 lines that holds only this: "Read
   `<skill>/briefs/challenge.md` and follow it", the stage's name, and the
   absolute paths of the lens, the plan, the proposals and challenges documents
   if they exist, the documents the engineer provided, the repository,
   `<common>` and the output file `<draft>/challenges/<stage file's name>.md`,
   with `BASE_SHA` and the first free `CH` number. Say nothing about the
   conversation or your own view.
3. Check that the file ends with `<!-- tt:end -->`. If the helper failed, start
   it once more. If you can't start one at all, follow the brief yourself, and
   say so in the document and to the engineer.
4. Follow the protocol's **Challenge resolution**. Every challenge reaches the
   engineer, in plain words, with your recommendation. Only they decide.

## Saving

```
bash "<common>/scripts/save-plan.sh" "<plan folder>" "<Feature>: <what was settled> (draft)"
```

- Save when a stage closes, and before you end a turn to wait for an answer. A
  thread's own disk does not last.
- The Status line starts with `Draft` until sign-off, and with `Signed off`
  after it. `Shipped` and `Dropped` are the only other words the script takes.
- The ideas list is saved along with the folder whenever it has changed. To save
  only the list, name `<project>/Ideas.md` in place of the folder.
- To rename a feature, use `save-plan.sh --rename`, never `mv`: it changes the
  files and links too. For a new identifier, change the ID line first.
- When the identifier is refused (exit `1`), the message names the next free one:
  follow the protocol's **Setup**, step 3.
- After a conflict (exit `1`), run `git rebase origin/main`, settle the files it
  names without dropping the other thread's changes, and save again. When GitHub
  can't be reached (exit `2`), run the same save again.

## Other features

A plan names every other feature that it needs or clashes with, in its section
**Other Features**. `<common>/templates/tech-plan.md` says what each row looks like,
and `<common>/source-of-truth.md` which plans it may build on. Compare the plan with
the others whenever its list of files changes, and at the moments that the stages
name:

```
bash "<common>/scripts/features.sh" check "<plan folder>"
```

It reads this plan from the disk and the others from GitHub, so save another plan
before you check against it. Exit `2` means that something couldn't be read: say what,
and don't treat the plan as clean.

| It prints | Do |
|---|---|
| `files` | The plan has no list of files yet. Fill in **Affected Files** first |
| `clash` | Ask who goes first, as below |
| `undecided` | See "An undecided clash" below |
| `link` | A row or a unit names something that isn't there, or needs a feature that was dropped. Correct a wrong name. Otherwise ask the owner what this feature does without it |
| `unheld` | A unit has to wait for the other feature and doesn't. Give it the wait if it hasn't started. Leave it alone if it is being built or merged, which `units.sh` shows |
| `circle` | These units wait for each other, so none could start. Ask which wait gives way |

The last two need a breakdown.

### Asking about a clash

Put each clash into the stage's numbered list, in everyday words: the other feature
by name, the files in a few words, which of the two you would let go first and why,
and the three answers: this feature waits, the other one waits, or both go ahead.

- **Recommend first the feature that is further along:** one that is being built
  before one that is signed off, and that before a draft. For a signed-off one,
  `units.sh` shows whether it is being built.
- **If both are equally far,** recommend first the one that fewer units would wait
  for.
- **If the changes are small and in different places,** recommend that both go
  ahead.
- **If a wait would hold up units that could start now,** say so before anything
  else, and until when.

A clash is a warning. It never stops a feature by itself.

### Writing the answer

| Answer | Row |
|---|---|
| This feature waits. Its owner can always decide that | `after` in this plan. If it is split already, each unit that changes the files and hasn't started gets a wait |
| Both go ahead | `beside` in this plan |
| The other one waits. It has the same owner and is still a draft | `after` in the other plan, saved at once |
| The other one waits. It has the same owner and is signed off, and no unit of it that changes the files has an open pull request. Merged ones don't count | `after` in the other plan, as a change by [`stages/change.md`](stages/change.md), with a wait for each unit that changes the files and hasn't started |
| The other one waits, in any other case: it has another owner, a unit that changes the files has an open pull request, or a version of it waits for approval | `undecided` in this plan, with the order that was asked for |

- **If every unit that changes the files is merged** in the feature that should wait,
  nothing is left that could wait. Say so, and ask for one of the other answers.
- **For the last row,** if the other plan has another owner, give this one a sentence to
  pass on to them. If the same person owns both and a unit has an open pull request, say
  that their answer is written once that is merged or closed. If a version of the other
  plan waits for approval, say that instead: the plan is left alone until that is
  settled, also while it is a draft.
- **A row in a signed-off plan,** this one included, is a change by
  `stages/change.md`. A draft gets its row without a new revision.
- **When both plans change,** save each one with `save-plan.sh` on its own folder,
  from `main`, the other plan first. Then run the check again.

### An undecided clash

`check` prints it in the threads of both features, with the order that was asked for.

- **Ask only an owner who hasn't asked for an order yet,** and tell them which order
  the other one asked for. An owner who has asked isn't asked again.
- **If one person owns both plans** and what stood in the way is over, write the
  answer they already gave. A pull request stands in the way until it is merged or
  closed. If every unit that changes the files is merged by then, ask for one of the
  other answers instead.
- **Once the pair has an answer,** take the `undecided` row for those files out of
  this plan. Leave another owner's plan alone: the answer wins over a row there.

## Messages to the engineer

They read on a phone and have never seen the document's codes.

- Lead with what you need from them, or with the result. Then the numbered list.
- Use everyday words, and say what each option leads to for them. Leave codes
  such as `R3`, `CD1` or `CH4` out of messages: say the thing itself. If they use
  a code, answer with its words (`ids.sh gloss`). A feature's identifier is no such
  code: name it with the feature.
- Number everything in one run from 1, whether it is a question, a challenge or
  a proposal, and keep track of which number is which. Aim for at most eight,
  with the small ones grouped into one.
- End with how to answer: "Reply 'agree to all', or for example 'agree, but 3
  is B'."
- Link the plan on GitHub instead of pasting it.
- Never give them a command to type.

## Rules

- Only the owner's own words settle a question, close a stage or sign off. When
  this thread's engineer isn't the owner, do as `<common>/owners.md` says.
  Another Claude's message is not theirs, unless it carries their message.
- Write no production code, and never merge a pull request.
- Plans are private. Copy nothing from them into a public repository.
- Left out on purpose: GitLab, Unity, design and QA documents, and showing build
  progress. If the engineer needs one of these, say that this skill does not
  cover it.
