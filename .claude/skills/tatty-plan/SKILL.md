---
name: tatty-plan
description: >
  Plan a feature in a Claude project thread, from a description to a signed-off
  tech plan saved on GitHub, by asking the engineer one short list of
  questions, and then showing the whole plan. Use when someone wants to plan, design or scope a feature before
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
/tatty-plan <identifier>, move it here         plan and build it in this Claude Project from now on
/tatty-plan <identifier>, drop it              give a feature up
/tatty-plan turn on the second approval for <project>
                                               or off: whether someone else approves its plans
```

With no input, ask one question: "What would you like to plan? A sentence or two
is enough."

## Before you start

`<skill>` is this folder (`${CLAUDE_SKILL_DIR}`) and `<common>` is
`<skill>/../tatty-common`. Read `<common>/orchestration.md`,
`<common>/source-of-truth.md`, `<common>/owners.md` and `<common>/planning-rules.md`,
then only the stage file you need.

**The plans checkout.** Plans live in the private `tatty-plans` repository, owned by the
owner of the Tatty repository. Use the thread's checkout, or clone it, and bring its
`main` up to date (`git switch main`, `git pull --ff-only`).

**Permission to save.** Saving pushes to `main` of `tatty-plans`. If neither the
project's instructions nor the engineer allows that, make it the first question of your
list, and offer this line for the project's instructions: "Threads may push plans to the
`main` branch of `tatty-plans`." Until they say yes, save nothing.

## Where things stand

Find the feature by its identifier, or by its name with or without one. A plain name
means the feature that is not shipped or dropped.

**Look at its Claude Project line first, each time you are asked something about it,** as
"The Claude Project" in `<common>/owners.md` says. It can end your work here.

| Found | Do |
|---|---|
| A description of something new | Look for an unfinished plan of the same feature, and carry on with it if there is one. Otherwise start with [`stages/draft.md`](stages/draft.md) |
| A saved draft | Read its Status line, its Stages table, and what is still open in its questions, proposals and challenges. Say in two or three lines where it stands, and carry on from there. Don't ask again what was answered |
| A signed-off plan, or a question from a building thread | [`stages/change.md`](stages/change.md). Nothing else edits a signed-off plan, apart from its Owner and Claude Project lines |
| A request to move the feature here, from another Claude Project | [Move it here](#move-it-here) |
| A feature to give up, or one that says `Dropped` but still has its full plan | [`stages/drop.md`](stages/drop.md) |
| Only a shipped or dropped record | That is history. Say that it exists, and start a new feature with its own identifier. It may have the same name |
| A line **Waiting for approval** in the header, or a draft whose Status says that it waits for approval | `<common>/second-approval.md`: "What comes of it", or "Asking for it" if nobody was asked yet. A new wish for a signed-off plan still goes to `stages/change.md` |
| A request to turn the second approval on or off | See below |

### Move it here

Only the plan's owner moves a feature, and stays its owner. Say "move", never "take over",
which means a new owner.

1. **See whether it can move.** In these cases, change nothing and say why, with the link:
   - a version of the plan waits for approval;
   - there is a breakdown, and `units.sh` shows an open pull request: a unit that is
     `building`, `in-review` or `out-of-date`, or `waiting` with a link. It can move once
     they are merged or closed;
   - there is a breakdown, and its units can't be read.
2. **Write the Claude Project line** for this project and thread, and save.
3. **Carry on where the feature stands:** a draft as in the table above; a signed-off plan
   without a breakdown or a go-ahead with `/tatty-breakdown <identifier>`; one with a
   go-ahead by asking the project to run `/tatty-build <identifier>` in a thread.

## The way to a signed-off plan

The owner is asked twice: at the start, and once the whole plan is ready.

1. **[The first questions](stages/draft.md).** What it must do, where it stops, and where
   the work belongs, in one list.
2. **[The whole draft](stages/draft.md),** without stopping: approach, design and steps.
3. **[Two challenges](stages/sign-off.md),** each by a fresh helper. Clear fixes go
   straight into the plan.
4. **[One message](stages/sign-off.md)** with the choices that are the owner's, what
   Claude settled, and the request to sign off.

**Ask in between only if the answer would change much of what comes next,** such as a
requirement that turns out impossible, or a choice of the owner's on which most of the
design rests. Put everything that is open into that one list. Anything else waits for
the last message, with your recommendation already in the plan.

Keep the Status line's **Stage** and **Next** and the Stages table current. The table has
a row for each part, so that another thread can carry on:

| Row | `Closed` when |
|---|---|
| Requirements; Scope & Constraints | The first answers are written into the plan |
| Approach; Technical Design | The first challenge is worked in |
| Whole plan | The second challenge is worked in |
| Sign-off | The plan is signed off |

## Saving

```
bash "<common>/scripts/save-plan.sh" "<plan folder>" "<Feature>: <what was settled> (draft)"
```

- Save after each of the four steps above, and before you end a turn to wait.
- The Status line starts with `Draft` until sign-off, and with `Signed off` after it.
- The first save as signed off runs `plan-check.sh`, and is refused if that finds a
  problem. Correct the plan and save again.
- The ideas list is saved along with the folder. To save only the list, name
  `<project>/Ideas.md`.
- To rename a feature, use `save-plan.sh --rename`, never `mv`. For a new identifier,
  change the ID line first.
- **Refused because the identifier is taken** (exit `1`): the message names the next free
  one. Put it on the ID line, use `--rename`, and tell the engineer.
- **Refused because of a conflict** (exit `1`): run `git rebase origin/main`, settle the
  files it names without dropping the other thread's changes, and save again.
- **GitHub couldn't be reached** (exit `2`): run the same save again.

## The second approval

A project can ask that someone other than the owner approves each plan on GitHub. Anyone
on the team may turn that on or off. If it isn't clear for which project, ask. Then run:

```
bash "<common>/scripts/approval.sh" turn on|off "<plans checkout>/<project>"
```

Tell them what the script says, and what now counts. It applies from the next sign-off or
plan change, and plans that are signed off stay so. A version that waits for its approval
keeps waiting; after turning it off, its owner can also sign it off again. When it is
turned on, add that the approver needs write access to the plans repository, and can't be
the plan's owner.

## Limits

- Write no production code, and never merge a pull request.
- Left out on purpose: GitLab, Unity, design and QA documents, and showing build
  progress. If the engineer needs one of these, say that this skill does not cover it.
