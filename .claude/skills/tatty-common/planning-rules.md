# Mandatory planning rules

The short, working version for planning skills. `planning-protocol.md` is the
longer reference.

## Stages

- Read the plan's Status line and Stages table before acting.
- Set the active stage to `In progress` before work and keep `Next` current.
- Write each agreed item into the plan as soon as it is agreed.
- Ask everything a stage needs as one numbered list, each question with a
  recommendation. A question that depends on an answer goes in the next list.
- A challenge is always done by one fresh helper that gets only file paths. Its
  challenges go to the engineer in the same list as the next questions.
- Record the answers through the scripts, apply them in one pass, then mark
  them applied.
- A stage closes only when the engineer has confirmed it and no blocking
  challenge is open.
- End every stage by saving the feature's folder to the plans repository.
- Planning ends only when the engineer clearly signs off the whole plan.

## Authority and contradictions

- `source-of-truth.md` says what counts as true: the code, then its
  documentation. A `Draft`, `Signed off`, `Shipped` or `Dropped` plan is never
  evidence of how things work.
- `owners.md` says whose words decide: only the owner's.
- The existing codebase is the primary architectural constraint.
- Never invent agreement. Unknowns become questions.
- When a reply comes in, check its answers together against everything agreed.
- Stop when an answer contradicts an agreed item, and settle that first.

## Decisions and proposals

- Escalate architectural, API or contract, dependency, security, operational,
  behavioural, sequencing, extensibility and other consequential choices.
- Blocking decisions need an open proposal and the engineer's choice.
- Non-blocking review items may use the recommendation that fits the
  repository, but must be recorded.
- Every real alternative and its outcome is recorded in Tech Proposals through
  `proposals.sh`, never by hand.

## Citing IDs

- In the thread, write a plan ID the first time as `R12 (what it says)`, bare
  afterwards. Take the words from `ids.sh gloss "<doc>" R12 C16`, never from
  memory. If it prints `?` the ID is not defined: say so, do not guess.
- In a document, `ids.sh linkify` makes the cites links; do not hand-write them.
- `R`, `A`, `S` and `C` bullets end with their lowercase ID as a block id
  (` ^r12`); `ids.sh anchor` checks them. Each ID is defined once, in the
  document that owns it.

## Safety

- A planning thread writes no production code.
- It saves the feature's folder and the project's ideas list to the plans
  repository's `main` with `save-plan.sh`. It never merges a pull request and never pushes to another
  thread's branch.
- Never copy plan text or a private project's name into a public repository.
- Do not silently change a closed stage.
