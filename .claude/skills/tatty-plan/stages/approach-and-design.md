# Stage: approach and design

Settles how the feature will be built: the approach (`A`), the decisions behind
it (`CD`, `NB`) and the outline of the steps (`§`). `SKILL.md` says how a stage
runs, is challenged and is saved.

## First question: is the work in the right place?

Always ask this before any other approach question, even when the answer looks
obvious. It can go out with the previous stage's challenges. Look first, then
recommend one:

- **Where it belongs:** this repository or app, another one, or a new one.
- **Whether something should go instead:** could the need be met by dropping or
  simplifying what exists, instead of adding to it?

Everything after it depends on the answer, so the other approach questions go in
the next list. The one exception: when only one place is possible, say why, and
ask them together.

## Choose the approach

1. Find at least two real candidates. One is the smallest change that meets the
   requirements.
2. Check each against the repository at `BASE_SHA`: what it builds on, what it
   conflicts with, which files and contracts it touches, and what is unknown.
   Do this yourself; only the challenge uses a helper. Keep your notes in
   `<draft>/research/`.
3. Write the choice as a proposal (type `Approach`), as the protocol's
   **Proposals** says, and recommend one. Prefer the repository's own patterns
   and the least change.
4. Give each real choice inside the approach its own proposal.

If no candidate can meet a requirement, stop. That is a contradiction to settle
with the engineer first.

## Design it

- **Facts.** List what the plan will rely on: files, signatures, contracts and
  existing behaviour. They come from the code and its documentation, never from
  another plan. Check each one in the code at `BASE_SHA` and write it into
  **Repo Facts Verified** with its `path:line`. Then run
  `verify-refs.sh --ref "$BASE_SHA" --only-problems "<plan>"`. For anything
  outside the repository, such as a platform or a library, check its current
  documentation and link it.
- **Statements about today, anywhere in the plan.** Each one points to a line, or
  says what was searched and at which commit. Fix or remove one that can't.
- **Outdated documentation.** Each line noted in `<draft>/research/outdated-docs.md`,
  or found now, is corrected by a step of this feature. Where it isn't clear
  whether the code or the documentation is what was meant, ask.
- **Decisions.** Go through the protocol's **Critical Decisions** list item by
  item. A blocking one gets an open proposal and a question. For a minor one,
  apply your recommendation, record it as an `NB`, and mention it in one line.
- **Pressure points.** Record each risk the facts show, and how it is handled.
- **Outline.** Write the steps in the order they depend on each other: title,
  files, and a one-line **Done when** that cites what it proves. Say which can
  run side by side.
- **Other features.** Once the outline is written, fill in **Affected Files** with
  every file that it names. Run `features.sh check "<plan folder>"`, and put each
  clash into the list that goes to the owner, as `SKILL.md`, **Other features**,
  says. If an answer or a challenge changes the files, correct the list and run it
  again.

Finish the search for decisions before you ask, so that they go out in one list.
Ask the approach and any decision that holds whichever approach is chosen
together. A decision that depends on the approach goes in the next list.

## Write

After the reply, record each choice (`proposals.sh decide`), then write the `A`,
**Rejected Alternatives** and `CD` entries, each citing its proposal, and mark
the proposals applied. Write the answer to each clash as `SKILL.md`, **Other
features**, says.

## Ready to challenge when

No blocking proposal is open, every fact and every
statement about today is checked, every requirement is proved
by some step's **Done when**, no step does something that was left out,
**Affected Files** names every file of the outline, and each clash has a row in this
plan or the other one. The challenge's stage name is `Approach and design`.

## Close

The design is agreed only when each clash has a row: `features.sh check` prints no
`clash`. An `undecided` row is enough.

Set Approach to `Closed` and save ("<Feature>: approach agreed (draft)"). Then
do the same for Technical Design ("<Feature>: design agreed (draft)").
