# How Tatty's skills work

Tatty takes a feature from an idea to merged code through three skills that run
in [Claude Projects](https://code.claude.com/docs/en/claude-projects). One more
skill shows how all features stand. This page says what each skill does, what
stays with you, and why it works this way. To set up a project, see
[Set up a Claude project for Tatty](project-setup.md).

The skills are in [`.claude/skills/`](../.claude/skills), and
[reach a thread](#how-the-skills-reach-a-thread) from this repository or from a plugin.

## From an idea to shipped

| Step | Skill | What comes out |
|---|---|---|
| Plan | [`tatty-plan`](../.claude/skills/tatty-plan/SKILL.md) | A signed-off plan in the product's private [plans repository](plan-files.md#one-repository-for-each-product) |
| Split | [`tatty-breakdown`](../.claude/skills/tatty-breakdown/SKILL.md) | A breakdown: units that are one pull request each, and what each waits for |
| Build | [`tatty-build`](../.claude/skills/tatty-build/SKILL.md) | One pull request for each unit |
| Ship | `tatty-build`, after the last merge | The plan cut to a short record |
| See how all features stand, at any time | [`tatty-overview`](../.claude/skills/tatty-overview/SKILL.md) | One message: what needs you, what each feature waits for and clashes with, and how far its units are |

A feature can also be dropped until its last unit is merged. `tatty-plan` does
that: open pull requests are closed, what was merged stays and is documented,
and the plan is cut to a record too.

Another folder, [`tatty-common`](../.claude/skills/tatty-common/SKILL.md), holds
the rules, templates and scripts that the skills share. It is never run by itself.
[Plan files](plan-files.md) describes what the skills write.

## What you decide

| Decision | How you give it |
|---|---|
| What gets built | Answers to one numbered list of questions at the start, each with a recommendation |
| That the plan is right | Clear words about the whole plan, such as "sign off". "Looks fine" doesn't count. The same message lists the choices that are yours, and "sign off, but 2 is B" answers both |
| That a plan may count, if the project asks for a second approval | Someone other than the owner presses **Approve** on GitHub |
| That building may start | One go-ahead for all units, after you have seen them in plain words |
| That a unit is good | Merging its pull request, or allowing automatic merging for those with nothing to check. A check you leave unticked is recorded as not done |
| That no decision was lost | Merging the last pull request, which approves the list of where each decision lives now |
| Which feature goes first, when two change the same files | An answer in the usual list: this one waits, the other one waits, or both go ahead |
| That a feature is given up | A clear yes, after you have seen what is merged, what is open, and which other features wait for it |

Every plan has an owner, and apart from merging and the second approval, these
decisions are theirs. The
owner is whoever starts the plan, unless they name someone else, so if you work
alone it is always you. When somebody else answers a question or signs off, Claude
tells them who the owner is and asks whether they want to take the plan over. To
take over, they clearly say so. The plan then names them and keeps the earlier
owner on record, and the answer they already gave counts. An owner can also hand a
plan to someone else. The plan then stops naming the earlier owner's Claude Project, and
names the new owner's once a thread of theirs works on it. Anyone who may merge in the repository being built can merge
a unit.

A plan has one owner because two people can give two different answers to the same
question, and a thread couldn't tell which of them to follow.
[`owners.md`](../.claude/skills/tatty-common/owners.md) has the rules.

A clash between two features is a warning, and never stops a feature. You can always
decide that your own feature waits, or that both go ahead. The other one is made to wait
at once if you own it too, none of its parts that change those files is being built, and
no version of its plan waits for a second approval. Finished parts don't matter.
Otherwise the clash stays undecided for now. If the other feature belongs to someone
else, Claude gives you a sentence to pass on to them, and their answer settles it. Nobody
can make another owner's feature wait.

The second approval is off until someone turns it on for a project, so if you work
alone, nothing is added. [The second approval](#the-second-approval) says how it
works.

Claude never approves a plan, for anybody. It also never merges a pull request
itself, because your merge is the approval. Another Claude's message never counts
as your answer.

Automatic merging is off unless your project's instructions allow it. Then a pull
request that has nothing for you to check, try or decide merges by itself once
GitHub's checks pass. All others wait for you, and so does a feature's last one.
[Set up a Claude project](project-setup.md#automatic-merging) says how to allow it.

Questions come as one list instead of one at a time because you may be on a
phone and away for hours. For the same reason Claude asks you only twice while planning:
at the start, and once the whole plan is ready. It asks in between only if your answer
would change much of what comes next.

### What Claude settles itself

You decide whatever alters what users see, the scope, cost, dependencies, security or
privacy, stored data and interfaces, or something you agreed to. Claude settles the rest,
if one answer is clearly the sensible one, and tells you: in the message that asks for
your sign-off, or in the pull request. While building, that is for example another test
file that has to change. If it can't tell whether something is yours to decide, it asks.

It works this way because earlier plans stopped four to six times each, and nearly every
recommendation was accepted as it was. The waiting took far longer than the work.

## Planning

- **A plan starts from the code.** The code comes first, then the documentation
  beside it, and only then the signed-off plan of the feature being built. Every
  statement in a plan about how things work today points to a line of code or
  says what was searched. Old plans are never evidence, because they describe a
  moment that has passed.
  [`source-of-truth.md`](../.claude/skills/tatty-common/source-of-truth.md) has
  the rules.
- **A fresh helper challenges the plan, twice.** The first challenge attacks the whole
  draft: what it must do, its scope and its design. The second looks at the plan after
  the fixes. A redesign gets a third. The helper gets file paths and nothing from the
  conversation, so it judges what is written and not what was meant. A thread that checks
  its own plan tends to miss the assumptions it made itself.
- **Every challenge is answered, and you hear about all of them.** Claude works in what
  has one clear answer. What is yours to decide comes to you with a recommendation, and
  so you also see what Claude kept although a challenge questioned it.
- **A script checks the finished plan.** The first save as signed off is refused if a
  requirement has no block id, a step has no check, a file is missing from the list, a
  decision is still open, or a clash has no answer.
  [`plan-check.sh`](../.claude/skills/tatty-common/scripts/plan-check.sh) has the whole
  list. What a script can check doesn't depend on a thread remembering it.
- **Claude looks for other features that change the same files.** It asks which
  unfinished features this one needs, and compares the lists of files once the
  design is written, at the sign-off, when a feature is split and when a plan changes.
  For each clash it says which feature it would let go first, and why. It asks this
  early because the order is cheap to change while nothing is built.
- **Every step is saved to GitHub,** marked as a draft. A thread's
  own disk doesn't last, and another thread can carry on from what is saved.

### The second approval

A project can ask that someone other than the owner approves a plan before it
counts. [Set up a Claude project](project-setup.md#a-second-approval-for-plans) says
how to turn it on, and what the approver does.

- **When it is needed.** Always for a new plan. For a later change, only if it alters
  what the product's users see, the scope, data formats, security or privacy, cost,
  or dependencies. A change that needs none says why in the plan's Change Log.
- **When it is asked for.** Once the owner has signed off and the plan is written in
  full. Until the approval, a new plan can't be split into units. A signed-off plan
  stays in force while a change to it waits, and only the units that the change
  affects are held back.
- **What it covers.** Exactly the version that was approved. Any later edit of that
  version needs a new approval. The approver's remarks go to the owner, who decides
  what comes of them.
- **It happens on GitHub,** on a pull request in the plans repository, because a Claude
  Project belongs to one person and can't be shared. The approver couldn't answer in
  the owner's thread.
- **Claude saves the approved version, and nobody merges it.** A merge button checks
  none of this. So a script first checks that the approval is from someone else with
  write access, and is for the last version. It then writes into the plan who
  approved it, and closes the pull request.
- **One other person is enough,** and only for plans. The go-ahead to build and the
  choice to drop a feature need no second approval, because the plan is what needs a
  second look. This is meant for teams of up to about ten people. Larger ones can use
  it too.
- **It is an agreement, not a lock.** The scripts keep to it, but GitHub doesn't
  enforce it: anyone who can write to the plans repository can still change `main` by hand.
  GitHub can protect a branch of a private repository only on a paid plan, and Tatty
  doesn't ask for one.

## Building side by side

- **One thread builds one unit,** and writes the code itself, task by task. It
  claims the unit by opening a draft pull request before it writes anything. If
  two threads claim the same unit, the lower-numbered pull request keeps it.
- **Units of one feature that change the same file never run at the same time.** The
  breakdown makes one wait for the other. Documentation pages are the exception: the
  unit that is merged second settles a clash. For units of two features,
  [you decide](#what-you-decide).
- **A unit can wait for another feature,** or for one unit of it, and only that unit
  waits. A whole feature is there once all its units are merged or it has shipped. If
  the other feature is dropped, a unit that still needs something from it stays
  waiting until the plan is changed. A wait that was only about shared files ends.
- **The project's chat starts the threads.** When a unit is merged, its thread
  reports which units are now ready, also those of other features that waited for it.
  If a report is missed, "continue" for either feature finds them again. There is no
  timed check, because it would use up your allowance even when nothing had changed.
- **One Claude Project can wake another.** Features of one codebase can be built in
  several of your Claude Projects. If a merge frees a unit that is built in another one,
  the chat sends that project a message through
  [Claude's own messages between projects](https://code.claude.com/docs/en/claude-projects#message-another-project).
  The other project then looks at GitHub itself and starts what is ready. The first time,
  Claude asks you whether it may send the message. It reaches only your own projects, so
  a teammate still says "continue" in theirs.
- **Only the project that the plan names builds the feature.** The planning thread writes
  its project into the plan and keeps that right. If you say "continue" in another of your
  projects, Claude says where the feature is and passes it on. Otherwise two projects could
  build the same units, and a question could miss the thread that planned the feature. You can
  [move a feature](project-setup.md#one-project-or-several) while none of its units is open.
  A teammate's threads aren't held up by the line, because it is about the owner's projects.
- **Each unit is checked against the newest code.** When a thread starts, and again
  before it hands over, it looks whether other work has changed the files that its
  unit relies on. If the plan still fits, it says nothing. If not, it stops and asks.
- **A question stops only its own unit.** When the plan doesn't settle something
  that is [yours to decide](#what-claude-settles-itself), the thread asks and waits, and
  the other units carry on. Only the
  planning thread changes the plan. Its change raises the plan's revision, and every
  unit that is affected and not yet merged has to take up the new revision before
  it can be handed over. A merged unit is never reopened: what it lacks becomes a
  new unit.
- **Each unit corrects the documentation it makes untrue,** in the same pull
  request, so that the documentation can be trusted when the next plan starts.

## Why progress is read from pull requests

No file records which units are done. A pull request names its unit on one line
of its description:

```text
Tatty-Unit: ABC-4 <unit> r1
```

[`units.sh`](../.claude/skills/tatty-common/scripts/units.sh) reads these lines
and the breakdown from GitHub, and works out where every unit stands. A separate
progress file would be wrong whenever somebody forgot to update it. A pull
request can't be, because it is the work itself. The number after `r` is the
plan's revision that the unit was built from, which shows when a unit is out of
date. The line uses the feature's identifier and not its name, because the
repository being built may be public while the plans are private.

Waits for other features are worked out in the same way, from the other feature's pull
requests, and no file records them. If those can't be read, only the unit that waits
is held, and the report says why.

`units.sh -h` explains each state.

The app works out the same states on the device, from its copy of the plans and the
pull requests that it got. It only divides `in-review` further. The rules belong to
`units.sh`, and the made-up cases in [`tools/fixtures/units`](../tools/fixtures/units)
test both, so a test fails when the two differ. Whoever changes the rules in `units.sh`
also changes the cases and
[`progress.rs`](../app/plan-reader/src/progress.rs).

No index of the features is saved either. Several threads would save the same shared
file and keep running into conflicts, and it would be out of date after the next
merge. `tatty-overview` reads the plans and the pull requests each time you ask.

## What Tatty leaves to others

- **Claude Projects** runs the work: the chat, the threads, their notifications
  and following a pull request. Tatty has no chat or agent runner of its own. It
  keeps what outlasts a conversation: the plans, the sign-off and the order of
  the units.
- **GitHub** holds everything that is shared. The skills work with github.com
  only, because that is what cloud threads can reach.
- **The earlier Tatty** stays as it is, in
  [Tims-AI-Companion](https://github.com/TimLewisDev/Tims-AI-Companion) and
  [Tims-AI-Toolbox](https://github.com/TimLewisDev/Tims-AI-Toolbox). Threads never
  commit to those two. These skills began as copies from the toolbox and were cut
  down to planning and building. They live here, beside the app, so that neither
  version can break the other. The price is that a fix in one doesn't reach the
  other by itself.

## How the skills reach a thread

- **From this repository,** if the thread's project has it. A cloud thread loads the
  skills of every repository in its project, so there is nothing to install.
- **From the plugin `tatty`,** if the person has added it to their Claude account. Their
  project then doesn't need this repository.

If a thread has both, the skills from this repository count. [`CLAUDE.md`](../CLAUDE.md)
says so to every thread that has the repository.

The plugin is made of two small files.
[`marketplace.json`](../.claude-plugin/marketplace.json) makes this repository a place to
add plugins from, with this one in it, and
[`plugin.json`](../.claude/.claude-plugin/plugin.json) describes the plugin. Its root is
`.claude/`, so both ways use the same skill files and there is no second copy.

The plugin has no version on purpose: each merge to `main` then counts as a newer one. An
update brings it to everybody who added the plugin, and a mistake in a skill reaches them
in the same way. So the tests have to pass before a merge.

## Changing the skills

**Say each rule once, and keep it short.** A thread reads its rules before every piece of
work, so length costs time and attention each time. A rule that only some projects or
moments need has a page of its own, which is read only then. What a script can check
belongs in a script. The tests limit how many words each skill may load; shorten
something before you raise a limit.

The scripts use only bash, git, standard tools and GitHub's `gh`, because a cloud
thread has those by default. They have to work with `mawk`, the `awk` of a cloud
thread, which is stricter than `gawk`.
[`tools/test-skills.sh`](../tools/test-skills.sh) tests them, and GitHub runs it
with `mawk` on every pull request.

This repository is public and the plans are not. No plan text and no private
project's name goes into the code, tests, examples or pull requests here.
