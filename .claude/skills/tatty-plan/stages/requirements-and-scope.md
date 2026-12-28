# Stage: requirements and scope

Settles what the feature must do (`R`), what it leaves out (`S`) and the limits
it must respect (`C`). `SKILL.md` says how a stage runs, is challenged and is
saved.

## Look up first

- Everything the engineer gave you, in full: the description, issues, documents.
- The repository's own instructions (`CLAUDE.md`, `AGENTS.md`, `README.md`), for
  rules the feature must follow.
- How the parts it touches work today: the code at `BASE_SHA`, then its
  documentation. State what you found so that it can be corrected. It is
  description, never agreement.
- Which other features are unfinished, by name, so that you can ask which of them
  this one needs. This feature may build only on one that it has a
  `needs` row for and whose plan is `Signed off`. What else another unfinished plan
  can be read for is in `<common>/source-of-truth.md`. A shipped or dropped plan is
  never a source.
- The project's `Ideas.md`. A line there may be where this feature comes from.
  Take the wish from it, never a fact about the code.

A line of documentation that the code has made untrue becomes work for this
feature's units: note it in `<draft>/research/outdated-docs.md` for the design.
If the plan stops, tell the engineer about it instead.

## Setup questions

In the first list, recommend the project, the feature's name, the code repository
and the base branch as one question, and show the identifier the feature gets and who owns the plan.
The owner is a statement that they can correct, not a question
(`<common>/owners.md`). For a project's first feature, recommend its abbreviation
there too: two to five capital letters that start every identifier of the
project. Run the protocol's **Setup** with your recommendations, so that the draft
exists. It has the **Repository** line from its first save, because other plans are
compared with it. If they choose another repository, correct that line. If they
choose another name or abbreviation, rename the feature with
`save-plan.sh --rename`.

## Ask about

**What it must do**
- Who or what starts it, and what they see when it has worked.
- What happens when something it needs is missing, empty or already done.
- What happens when it runs twice, at the same time, or is interrupted.
- The worst input it could get.
- For behaviour that exists today: is it kept, changed or replaced?

**Where it stops**
- The smallest version that is still worth having.
- What is left out, named one by one, with why.
  Give "later, each in its own plan" as an option, so that wanting something
  doesn't put it in this feature.
- What it must not break.
- Limits: platform, speed, compatibility, who owns what, order of work, and the
  repository's own rules. The base branch is always one.
- Which other unfinished features this one needs, and what from each. Name those
  that you found likely. If one is still a draft, say that this feature can't build
  on it until it is signed off.

Ask only what matters for this feature. Four to six good questions beat a full
sweep, and each needs a recommendation the engineer can simply agree to. Record
the list as `question-lists.md` says, in
`<plan folder>/.tt/<Prefix> - Questions/requirements-and-scope.md`.

## Write

- Every statement about how things work today, in the Context paragraph as in any
  entry, points to its line (`path:line`). For something that doesn't exist, say
  what you searched for and at which commit.
- One `R` for each agreed thing the feature does, worded so that someone could
  watch it and say yes or no. No design in it: "settings are kept between
  runs", not "settings are saved as JSON".
- The **In scope** line, then one `S` for each thing left out, with its **Why**.
  Add a line to `<draft>/research/fi-notes.md` for each one worth doing later.
- One `C` for each limit.
- One `needs` row in **Other Features** for each feature that this one needs, with
  what it needs from it.
- A choice between real alternatives gets a proposal (type `Requirement or
  scope`).
- Give each `R`, `S` and `C` bullet its block id (`ids.sh anchor "<plan>"`).

## Ready to challenge when

Every question is answered, every `R` can be observed, nothing in the
description is unaccounted for, and no two entries disagree. The challenge's
stage name is `Requirements and scope`.

## Close

Set Requirements to `Closed` and save ("<Feature>: requirements agreed
(draft)"). Then do the same for Scope & Constraints ("<Feature>: scope agreed
(draft)").
