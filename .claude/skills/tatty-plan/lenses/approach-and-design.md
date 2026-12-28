# Lens: approach and design

For the helper that follows `briefs/challenge.md`. The target is the plan's
`## Chosen Approach`, `## Rejected Alternatives`, `## Repo Facts Verified`,
`## Resolved Critical Decisions`, `## Non-Blocking Review Items`,
`## Architectural Pressure Points` and `## Implementation Plan`, and the
proposals they cite, read against the `R`, `S` and `C` entries. Attack these,
with evidence:

1. **The wrong place.** The work belongs in another repository or app, or the
   need would be met by removing something. Check whether that was weighed.
2. **A missing option.** A credible approach nobody weighed, above all doing less
   or reusing what exists.
3. **Straw men and misread precedents.** A rejected option described unfairly, or
   a precedent that does not do what the plan says.
4. **Wrong facts.** Run
   `verify-refs.sh --ref <BASE_SHA> --only-problems "<plan>"` and report each
   problem. Then check the facts that the steps lean on most. One the code
   contradicts is `blocking` if a step depends on it. Check the statements about
   today outside **Repo Facts Verified** too.
5. **Conflicts.** The approach breaks a non-goal or a constraint, or can't meet a
   requirement.
6. **Silent decisions.** A choice on the protocol's **Critical Decisions** list
   (`planning-protocol.md`) that has no `CD`, `NB` or proposal.
7. **Costs nobody recorded.** Contracts, stored data, other modules or upkeep.
8. **Order.** A step that needs something a later step creates, or steps marked
   as side by side that touch the same files.
9. **Weak checks.** A **Done when** that can't be observed, cites nothing, or
   doesn't prove what it cites. A requirement that no step proves.
10. **Risks with no handling.**
11. **Outdated documentation left alone.** A line in the part this feature
    touches that the code contradicts, and that no step corrects.
12. **Leaning on another feature.** Something the plan relies on from an unfinished
    feature that has no `needs` row under **Other Features**, or from one whose plan
    isn't signed off.
13. **Files left out.** A file that a step changes and **Affected Files** doesn't
    name. Clashes with other features are found from that list.

An accepted challenge becomes a corrected fact, a reworded entry or step, or a
new proposal, which supersedes the old one if the choice itself changes.
