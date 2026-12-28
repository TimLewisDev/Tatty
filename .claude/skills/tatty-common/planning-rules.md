# Planning rules

How a plan is written and kept, for `tatty-plan`. `<plan>` is
`<Prefix> - Tech Plan.md`, `<proposals>` `<Prefix> - Tech Proposals.md`, `<challenges>`
`<Prefix> - Challenges.md`, and `<draft>` `.tt/<Prefix> - Plan/`, all in the feature's
folder. `<Prefix>` is that folder's whole name, such as `ABC-4 Big map`.

## What a good plan is

- **Tight.** It does what was agreed, with the smallest coherent change that fits the
  repository's own patterns. No speculative abstraction, no unasked-for refactoring, no
  test, rollout or monitoring plan unless someone wanted one.
- **In proportion.** A small feature gets a small plan.
- **Proved.** Every statement about how things work today, in any section, points to its
  line (`path:line`) at `BASE_SHA`, or says what was searched and at which commit.
- **Honest.** Nothing is recorded as agreed that the owner hasn't agreed to. What Claude
  settled is recorded as that.

## IDs

Every agreed item gets a stable ID, never renumbered or reused. The templates show the
form of each.

| Prefix | Is | In |
|---|---|---|
| `R` | A requirement | Tech Plan |
| `S` | Something left out | Tech Plan |
| `C` | A limit to respect | Tech Plan |
| `A` | The chosen approach | Tech Plan |
| `CD` | A decision that shapes the build | Tech Plan |
| `NB` | A smaller choice, settled with the recommendation | Tech Plan |
| `§N` | A step of the implementation | Tech Plan |
| `P` | A proposal: the options for one decision | Tech Proposals |
| `CH` | A challenge | Challenges |
| `WU`, `T` | A unit and a task | Task Breakdown |

`R`, `A`, `S` and `C` bullets end with their lowercase ID as a block id (` ^r12`), which
`ids.sh anchor --fix "<plan>"` adds. `ids.sh gloss "<document>" R12` prints what an ID
says. Keep IDs out of code snippets.

## Choices

[`owners.md`](owners.md) says which choices are the owner's and which you settle.
Look for both kinds on purpose: conflicts with the existing code, interfaces and stored
data, dependencies, configuration, security, running costs, behaviour that users
notice, the order of the work, and unclear or conflicting requirements.

- **The owner's:** a proposal, and a question with your recommendation. Its answer
  becomes a `CD`, or an `R`, `S`, `C` or `A` that cites the proposal.
- **Yours, but it shapes the build:** a `CD`, with why.
- **Yours, and small:** an `NB`, with the alternative.

A **proposal** lays out two to four real options and what each costs. Write one for the
approach and for each choice that is the owner's, in the compact form of
`templates/proposals.md` wherever that is enough. Write it to
`<draft>/research/P<n>.md`, then:

```
proposals.sh add "<proposals>" "<part>"
proposals.sh decide "<proposals>" P<n> <A-D|other> --by "<who>" [--note "<why>"]
proposals.sh applied "<proposals>" P<n>          once the plan says it
```

`proposals.sh` is the only writer of that document. If one decision replaces another,
use `supersede`.

## Questions

Record the first list of questions, and its answers, with `questions.sh`
(`init`, `add`, `decide`, `applied`), in
`<feature folder>/.tt/<Prefix> - Questions/requirements-and-scope.md`. Then another
thread can carry on if this one is gone. A choice with a proposal, and a challenge, are
recorded in their own documents and not here.

## Challenges

`challenges.sh` is the only writer of that document. Create it from
`templates/challenges.md` the first time.

1. `challenges.sh append "<challenges>" "<the helper's file>"`. Link the new section
   from the plan's Stages table.
2. Judge every challenge on its evidence, against the code and what was agreed. Concede
   what is right. Record your view of each: `challenges.sh take "<challenges>" CH<n>
   <accept|rebut|defer|dismiss>`, with one to three sentences on stdin. `dismiss` is
   only for minor ones, which take `accept` or `dismiss`.
3. Sort them:
   - **Yours to settle:** the answer is clear, and alters nothing that is the owner's to
     decide. Record it
     (`challenges.sh decide "<challenges>" CH<n> <option> --note "Settled by Claude: <why>"`),
     correct the plan, and mark it: `challenges.sh applied "<challenges>" CH<n> "<the IDs
     it changed>"`. Rebutting one needs evidence in the note, not only an opinion.
   - **The owner's:** it stays open, and goes into the next list with your
     recommendation. Record their answer the same way, with their words as the note.
4. Every challenge that you settled is told to the owner in the message that asks for
   the sign-off, the rebutted and the deferred ones too. Never leave one out or soften
   it.

Something that is worth doing later, from a challenge or from what is left out, is one
line in `<draft>/research/fi-notes.md`. The sign-off takes it to the ideas list.
