# Report

For `/tatty-build` with only a feature, which "continue" uses too. Build nothing.
`<common>`, `<identifier>`, `units.sh` and "the project" are what [`SKILL.md`](SKILL.md)
says.

**First look at the project,** as step 1 there says. If another project builds the feature,
do what it says in place of the report. Then only look for
[ready units of other features](after-merge.md#ready-units-of-other-features), and give
those under **Start now**. Otherwise run `units.sh`.

**If it exits 2 because the feature has no breakdown,** read the plan's Status on
`main`. For a draft, say that `/tatty-plan <identifier>` carries on with it. If that
Status says that the plan waits for approval, add that the owner has signed it off
and nobody was asked to approve it yet. For any other Status, and for any other
error, say what `units.sh` could not read and stop.

**If it prints `# waiting for approval`,** settle that first. Run
`bash "<common>/scripts/approval.sh" check "<feature folder>"`. If it exits `2`, say
what it could not read, and don't guess. Otherwise go by the state:

- **`approved`:** do what "Put it into effect" in `<common>/second-approval.md` says. If a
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

Then look for [ready units of other features](after-merge.md#ready-units-of-other-features), also if
this feature has shipped. They belong under **Start now** below, and are reported even
if nothing else of this feature is.

Then report the units, if there are any. First see whether the feature is at its end:

- **`# shipped`:** say that it has shipped and when, link the record, give the
  **Start now** list if other features have ready units, and stop.
- **Every unit is `done`, and nothing waits for approval:** the cut was missed.
  [Ship the feature](after-merge.md#ship-the-feature) now, starting with any work for after the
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

If a ready unit's feature is built in another project of the same person, which its plan's
**Claude Project** line says, add the request from [`after-merge.md`](after-merge.md)
for waking that project.

## Waits for other features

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
