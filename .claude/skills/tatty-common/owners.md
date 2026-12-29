# Who decides about a plan

The other rules point here instead of repeating it. The second approval, which a
project can ask for, has its own page, [`second-approval.md`](second-approval.md). Read
that only when `approval.sh setting "<project folder>"` prints `on`, or when the plan
has a line **Waiting for approval** in its header.

## Who is speaking

A Claude Project belongs to one person, so the engineer in a thread is the
GitHub account that the thread works for:

```
gh api user --jq .login
```

If the command fails or prints nothing, ask for their GitHub login before you
record a decision. Never guess it from a name, an email address or a commit.
Compare logins without looking at capitals.

## Who the owner is

Every plan has one owner: the login on its Owner line, right under the ID line.
Read it from the latest `main` of the plans repository. The thread that starts a
plan writes its engineer there without asking, unless they name someone else.

```markdown
- **Owner:** <login>
- **Owner:** <login> (before: <login> until <YYYY-MM-DD>, <login> until <YYYY-MM-DD>)
- **Signed off by:** <login>, <YYYY-MM-DDTHH:MM:SSZ>
```

The second form is for a plan that had other owners, the earliest first. The
third line is added at sign-off, under the Owner line. Dates and times are UTC,
from `date -u +%Y-%m-%dT%H:%M:%SZ`.

## What only the owner decides

- the sign-off, the go-ahead to build, and dropping the feature;
- whether their feature waits for another one because of a clash. They can't make
  another owner's feature wait;
- while planning, while building, and in a change to a signed-off plan, any choice
  that would alter one of these:
  - what the product's users see or can do;
  - the scope: more or less than was agreed;
  - cost, or a new dependency or service;
  - security or privacy;
  - stored data, or a format or interface that something else relies on;
  - anything else they have agreed to, or that would be hard to undo later.

Merging isn't on this list. Whoever may merge in the build repository does so, also for
the last unit.

## What Claude settles itself

Everything else, by the repository's own patterns and the smallest change that does the
job. A choice counts as this only if one answer is clearly the sensible one and it
alters nothing on the list above. If you can't tell whether it does, ask.

Say what you settled, in a line each, where the owner will read it: in the message that
asks for the sign-off, or in the pull request. Then they can still change it.

## When someone else decides

If the thread's engineer isn't the owner, their answer isn't a decision yet:

1. Tell them who the owner is, and ask once whether they want to take the plan
   over.
2. Record nothing until they clearly say that they do, or until the owner
   decides. "Ok" to something else, or giving the same answer again, isn't a
   takeover.
3. Once they have taken over, the answer they already gave counts. Don't ask for
   it again.

## Handing over and taking over

The owner can hand the plan to someone else, and another engineer can take it
over by clearly saying so. Nobody has to agree to it first.

1. Put the new login on the Owner line. Add the previous owner at the end of the
   `before` list, with today's date.
2. In the same save, put this thread's project on the Claude Project line if it works
   for the new owner, and otherwise take the line out. Do this also while units are open
   or a version waits for approval, because it is no move.
3. Change nothing else for it. A signed-off plan stays signed off, by whoever
   signed it off, and at the same revision.
4. Save with `save-plan.sh`, and say in one sentence who owns the plan now.

If the plan has a line **Waiting for approval**, the new owner has to sign off the
version that waits: see "A new owner while it waits" in
[`second-approval.md`](second-approval.md).

A thread that plans or splits the feature does this itself, also for a signed-off
plan. A building thread never edits a plan: it passes the engineer's message on
to the project, for the planning thread.

## The Claude Project

The **Claude Project** line in the plan's header names the owner's project and the thread
that plan the feature, in the form of `templates/tech-plan.md`.

- **Names and IDs come from this session's context,** such as the "project thread" link
  for pull requests. Never guess one. Without the thread's ID, leave out the second link,
  and without the project's, the line. If only the project's name is missing, use the
  plan's project folder. Leave `[` and `]` out of a name.
- **Only a planning thread that works for the plan's owner writes it,** or whoever writes
  a new Owner line. It needs no question, revision or Change Log row, also in a signed-off
  plan.

Each time a planning thread is asked something about the feature, also only a question or
later in the same thread, it first compares the line on the latest `main` with itself, by
the IDs:

| The line names | Do |
|---|---|
| This project, but not this thread | Correct the thread's link, and carry on |
| Another project | Say where the feature is planned, with the link, and stop, unless the engineer asks to move it here |
| Nothing, or is missing | Write it, and carry on |

A thread that works for someone else, or doesn't know its own project, leaves the line
alone and carries on.

While a version waits for its second approval, only a new owner changes the line. The first
save afterwards corrects it.

## A plan without an owner

A plan from before there were owners gets one: the engineer who next decides
something on it. Write the line in the same way, without a `before` list, and say
so in one sentence. Don't ask. A shipped or dropped record needs no owner.
