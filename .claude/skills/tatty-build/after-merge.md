# After the merge

`<common>`, `<identifier>`, `units.sh` and "the project" are what [`SKILL.md`](SKILL.md)
says.

Confirm the merge on GitHub, run `units.sh`, look for
[ready units of other features](#ready-units-of-other-features), and send the project one
message straight away, because other units are waiting for it. A check that can only be done
after the merge comes later: say that it is still running, and report its result.

> `<identifier>` `<unit>` is merged: `<link>`.
> Ready to start: `<units, those of another feature with its identifier, or none>`.
> Couldn't be read: `<other feature, and why>`. (Leave this line out if there is none.)
> Left unticked: `<each check in plain words, or none>`.
> Later units should know: `<anything found that isn't in the plan, or nothing>`.

Ask it to start the ready units, one thread each with
`/tatty-build <the unit's own feature's identifier> <unit>`, and to pass the last line to
the planning thread if there is anything in it. If a ready unit belongs to another feature,
add this, so that the work starts in the right place. That feature's plan names its project
on the **Claude Project** line. Only if it has none, go by what you know:

> If `<other feature>` is built in another of the engineer's projects, send that project this message
> instead of starting the unit here: "Continue with `<other identifier>`: it has units
> that can start now. Please run `/tatty-build <other identifier>` in a thread, and start
> what it lists." If you
> can't tell which project that is, or can't send it, tell the engineer to say "continue"
> there.

The other project looks at GitHub itself, so the message only wakes it up. It reaches only
projects of the same person. If the other feature has another owner, tell the engineer to
let them know.

Then tell the engineer the same in a sentence or two. Unticked checks are recorded as not
done; don't describe them as passed.

If every unit is `done`, say in both messages that the feature is built and that
you are finishing it, and ship it.

## Ready units of other features

A merge can also free units of other features. Find them after a merge and for a
report:

1. Run `bash "<common>/scripts/features.sh" waiting "<plans checkout>" "<identifier>"`.
   Each line is a feature that waits for this one. Its first column is the
   identifier, and its last the units that wait. Skip a line with `-` there. If this
   feature has no identifier, no other one can wait for it.
2. Run `units.sh` with the identifier of each of those features. The units that are
   `ready` there and are in that last column can start now.
3. If the units of a feature can't be read, name it with the reason and go on with
   the others. If `features.sh` itself exits 2, say that other features couldn't be
   looked at, and why, and go on.

## Ship the feature

Only when every unit is `done` and `units.sh` prints no `# waiting for approval`. A
change that still waits has to be put into effect or given up first, as
[`report.md`](report.md) says. Nobody is asked: the last merge was the approval.
Unticked boxes don't hold it up, because the record names them.

1. Read the last unit's cards now, because the cut removes them. Fetch both
   repositories, and bring the plans checkout to the latest `main`.
2. Finish the checks and any other work for after the merge, in the order of the
   cards. Skip what is done already. If a check fails, leave the plan as it is,
   tell the engineer what is wrong, and stop.
3. Cut the plan last, with `--docs` once for each page that documents the feature:

   ```
   bash "<common>/scripts/ship-plan.sh" cut "<feature folder>" --what "<what shipped, in one sentence>" --docs "<link>"
   ```

   If the folder's name has no identifier, add `--name "<identifier> <feature>"`.
   If the cut is refused, it gives every reason. Settle them and run it again. If
   entries are missing from the list of decisions, fill them in and ask the
   engineer to agree to those, because the merge didn't cover them. If the save
   failed, run the same command again.
4. Run `units.sh`: it must print `# shipped`. Tell the engineer and the project
   that the feature has shipped, with links to the record and to the full plan,
   which the record links to.
