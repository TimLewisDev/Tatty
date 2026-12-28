# Template: a unit's pull request

**Title:** what the change does, in a few plain words. No unit or task IDs.

**Description:**

```markdown
<any lines the project requires at the top, such as who asked for the work>

Tatty-Unit: <identifier> <unit> r<revision>

<What this gives the reader, in two to four plain sentences or a short list.>

Worth knowing when reviewing:

- <what you settled because the plan left it open, such as another file that had to change, and why>
- <a choice, limit or side effect that the diff doesn't make obvious>
- <a page of documentation corrected that the plan didn't list, or an older mistake noticed and left>

Documentation: <each page this changes, or for the last unit each page that documents the feature>

## Checked by Claude

- <what was checked, and the result, such as "All tests pass: 120 passed, 0 failed">
- Not run: <a check that could not be run here, and why>

## For you to check

- [ ] <what to open and do> → <what you should see>
- [ ] Read the list of decisions in the private plans repository → every one has a place you agree with. Merging approves the list, also if you leave this unticked

<any lines the project requires at the end>
```

Rules:

- **The label line is on its own line**, with no quote mark, bullet or code
  marks. `units.sh` finds the unit by it. It names the feature by its identifier,
  such as `ABC-4`, so that no feature name goes into a public pull request.
- **Keep the two headings exactly as written.** `units.sh` reads the unticked
  boxes under `## For you to check`.
- **One box for each engineer check**, taken from the unit's Engineer and
  Agent + Engineer checks. `units.sh` keeps only the first line of each, so put
  the whole check on that line. Longer steps can follow as an indented numbered
  list. Leave every box unticked: only the engineer ticks them.
- **The box for the list of decisions** is only for the feature's last unit, word
  for word as above, and once. Don't link the list: the repository may be public.
- **If there is nothing for the engineer**, write "Nothing for this one. Merging
  it is your approval." and no box. If automatic merging is going to be turned on,
  write "Nothing for this one. It merges by itself once its checks pass." instead.
- **Report what happened.** A failed or skipped check is listed as that.
- **If the repository has its own pull request template**, fill in its headings
  too. Put them above `## Checked by Claude`, so that its boxes are not counted
  as the engineer's checks.
- **Leave out "Worth knowing" and "Documentation"** if there is nothing to say.
- **Use plain words, not planning codes.** If the repository is public, reword
  the checks instead of copying them, and name no private project or feature.
