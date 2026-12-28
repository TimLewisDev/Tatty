# The list of decisions

Only for the last unit. The list shows where each decision of the plan lives now,
so that the plan can be cut without losing any. It is a file of its own beside
the plan. The plan and the breakdown are still never edited.

1. In the plans checkout, `git switch main` and `git pull --ff-only`, then run
   `bash "<common>/scripts/ship-plan.sh" list "<feature folder>"`.
2. Fill in the last cell of every entry: a link to the code or the documentation
   where it lives now, or why it ended with the plan. Check each one there, not in
   the plan. A lasting decision that is written down nowhere goes into the
   documentation first.
3. Leave the entries that need the engineer's judgement in the first table. Move
   those that the code plainly shows, or that plainly ended, to the second.
4. Run `ship-plan.sh check "<feature folder>"` until nothing is missing, and save
   with `save-plan.sh "<feature folder>" "<identifier>: list of decisions"`.
5. In the pull request, name the feature's documentation pages, and add the box
   for the list from the template, word for word. Send the link to the list in
   this thread, never in the pull request.

If the documentation changed for this, check the unit again (`SKILL.md`, step 5). If
the plan gets a newer revision before the merge, go through this list again.
