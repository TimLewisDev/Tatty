# Links and clashes with other features

Read this when a plan needs another unfinished feature, or when
`features.sh check "<plan folder>"` prints something.

A plan names every feature that it needs or clashes with in its section **Other
Features**. `templates/tech-plan.md` has the form of each row, and
[`source-of-truth.md`](source-of-truth.md) says which plans it may build on. The check
reads this plan from the disk and the others from GitHub, so save another plan before
you check against it.

| It prints | Do |
|---|---|
| `files` | Fill in **Affected Files** first |
| `clash` | Ask who goes first, as below |
| `undecided` | See "An undecided clash" |
| `link` | A row or a unit names something that isn't there, or needs a feature that was dropped. Correct a wrong name. Otherwise ask the owner what this feature does without it |
| `unheld` | A unit has to wait for the other feature and doesn't. Give it the wait if it hasn't started. If `units.sh` shows that it is being built or merged, leave it alone |
| `circle` | These units wait for each other, so none could start. Ask which wait gives way |

## Asking about a clash

It is one question in the list that goes to the owner: the other feature by name, the
files in a few words, and three answers: this feature waits, the other one waits, or
both go ahead. A clash is a warning, and never stops a feature by itself. Recommend, in
this order:

1. that both go ahead, if the changes are small and in different places;
2. that the feature further along goes first: being built (`units.sh` shows it), then
   signed off, then draft;
3. that the one goes first for which fewer units would have to wait.

If a wait would hold up units that could start now, say so first, and until when.

## Writing the answer

| Answer | Row |
|---|---|
| This feature waits. Its owner can always decide that | `after` in this plan. If it is split already, each unit that changes the files and hasn't started gets a wait |
| Both go ahead | `beside` in this plan |
| The other one waits. It has the same owner and is still a draft | `after` in the other plan, saved at once |
| The other one waits. It has the same owner and is signed off, and no unit of it that changes the files has an open pull request | `after` in the other plan, as "Make a plan wait" in [`change.md`](../tatty-plan/stages/change.md) says |
| The other one waits, in any other case: it has another owner, a unit that changes the files has an open pull request, or a version of it waits for approval | `undecided` in this plan, with the order that was asked for |

- **If every unit that changes the files is merged** in the feature that should wait,
  nothing is left that could wait. Say so, and ask for one of the other answers.
- **For the last row,** say what the answer waits for: the other owner, for whom you
  give this one a sentence to pass on; the pull request, until it is merged or closed;
  or the approval.
- **A row in a signed-off plan,** this one included, is a change to that plan, with a
  new revision. A draft just gets its row.
- **When both plans change,** save each with `save-plan.sh`, the other plan first. Then
  run the check again.

## An undecided clash

The check prints it in both features' threads, with the order that was asked for.

- **Ask only an owner who hasn't asked for an order yet,** and tell them which one the
  other owner asked for.
- **If one person owns both plans** and what stood in the way is over, write the answer
  they already gave.
- **Once the pair has an answer,** take the `undecided` row for those files out of this
  plan. Leave another owner's plan alone: the answer wins over a row there.
