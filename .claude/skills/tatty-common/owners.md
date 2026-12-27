# Who decides about a plan

Read this before planning, splitting or building a feature. The other rules
point here instead of repeating it.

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

- the answers to the plan's questions, its challenges included;
- the sign-off;
- the go-ahead to build;
- a change to the plan once it is signed off, which includes the answer to a
  question from a building thread;
- dropping the feature.

Merging isn't on this list. Whoever may merge in the build repository does so,
also for the last unit.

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
2. Change nothing else for it. A signed-off plan stays signed off, by whoever
   signed it off, and at the same revision.
3. Save with `save-plan.sh`, and say in one sentence who owns the plan now.

A thread that plans or splits the feature does this itself, also for a signed-off
plan. A building thread never edits a plan: it passes the engineer's message on
to the project, for the planning thread.

## A plan without an owner

A plan from before there were owners gets one: the engineer who next decides
something on it. Write the line in the same way, without a `before` list, and say
so in one sentence. Don't ask. A shipped or dropped record needs no owner.
