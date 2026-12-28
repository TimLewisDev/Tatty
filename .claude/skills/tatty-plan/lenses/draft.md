# Lens: the draft

For the helper that follows `briefs/challenge.md`. The target is the whole draft plan and
its proposals, read against what the engineer provided. Attack these, with evidence.

**What it must do, and where it stops**

1. **Can't be observed.** A requirement nobody could watch and say yes or no to.
2. **Missing cases.** Something else that starts, repeats, cancels or races the same
   behaviour. Missing, empty, simultaneous or interrupted cases. Prefer those the code
   makes likely.
3. **Smuggled design.** A requirement that assumes an approach nobody weighed.
4. **Changes nobody mentioned.** A conflict with today's behaviour, or with a rule of the
   repository or platform.
5. **The wrong size.** An item that reaches much further into the code than the plan
   implies, optional work in the smallest version, or something left out that a
   requirement needs.
6. **Dropped or contradictory.** Part of the description that no entry covers, or two
   entries that disagree.

**How it is built**

7. **The wrong place, or a missing option.** The work belongs elsewhere, the need would
   be met by removing or reusing something, or a rejected option is described unfairly.
8. **Wrong facts.** Run `verify-refs.sh --ref <BASE_SHA> --only-problems "<plan>"`, then
   check the facts that the steps lean on most. One the code contradicts is `blocking` if
   a step depends on it. A precedent has to do what the plan says it does.
9. **Silent choices.** A choice that is the owner's by `<common>/owners.md`, and that the
   plan makes without saying so. Costs nobody recorded: interfaces, stored data, other
   modules, upkeep.
10. **Order.** A step that needs something a later one creates, or steps marked as side
    by side that touch the same files.
11. **Weak checks.** A **Done when** that can't be observed or doesn't prove what it
    cites, or a requirement that no step proves.
12. **Risks with no handling.**
13. **Left alone.** Outdated documentation in the part it touches that no step corrects,
    a file that a step changes and **Affected Files** doesn't name, or something it relies
    on from an unfinished feature without a `needs` row, or whose plan isn't signed off.
