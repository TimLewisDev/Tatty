# Lens: requirements and scope

For the helper that follows `briefs/challenge.md`. The target is the plan's
`## Requirements`, `## Scope / Non-Goals` and `## Constraints`, with whatever the
engineer provided. Attack these, with evidence:

1. **Can't be observed.** A requirement nobody could watch and say yes or no to
   ("works smoothly"). Say what observation is missing.
2. **Hidden triggers.** Something else that starts, repeats, cancels or races the
   same behaviour, with no requirement for what happens.
3. **Missing cases.** Missing, empty, repeated, simultaneous or interrupted
   cases. Prefer ones the code makes likely over theoretical ones.
4. **Smuggled design.** A requirement that quietly assumes an approach, and so
   closes off options that have not been weighed.
5. **Conflicts with today's behaviour** that the plan does not say it changes.
6. **Bigger than it looks.** An item in scope that reaches much further into the
   code than the plan implies. Cite the callers, data or files.
7. **Left out but needed.** A non-goal that a requirement can't be met without.
8. **Limits nobody wrote down.** A rule of the repository or platform that the
   feature will hit.
9. **A smallest version that isn't.** Optional work inside it, or a version too
   small to be useful.
10. **Dropped or contradictory.** Part of the description that no entry covers,
    or two entries that disagree.
11. **Unproved statements about today,** in the Context paragraph or an entry: no
    line, no search, or a source that is only an idea or another plan.

An accepted challenge becomes a new or reworded `R`, `S` or `C`, never
renumbered, or a proposal if there are real alternatives.
