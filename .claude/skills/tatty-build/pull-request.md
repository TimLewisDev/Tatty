# Template: a unit's pull request

**Title:** what the change does, in a few plain words. No unit or task IDs.

**Description:**

```markdown
<any lines the project requires at the top, such as who asked for the work>

Tatty-Unit: <project>/<feature> <unit> r<revision>

<What this gives the reader, in two to four plain sentences or a short list.>

Worth knowing when reviewing:

- <a choice, limit or side effect that the diff doesn't make obvious>

## Checked by Claude

- <what was checked, and the result, such as "All tests pass: 120 passed, 0 failed">
- Not run: <a check that could not be run here, and why>

## For you to check

- [ ] <what to open and do> → <what you should see>

<any lines the project requires at the end>
```

Rules:

- **The label line is on its own line**, with no quote mark, bullet or code
  marks. `units.sh` finds the unit by it.
- **Keep the two headings exactly as written.** `units.sh` reads the unticked
  boxes under `## For you to check`.
- **One box for each engineer check**, taken from the unit's Engineer and
  Agent + Engineer checks. `units.sh` keeps only the first line of each, so put
  the whole check on that line. Longer steps can follow as an indented numbered
  list. Leave every box unticked: only the engineer ticks them.
- **If there is nothing for the engineer**, write "Nothing for this one. Merging
  it is your approval." and no box.
- **Report what happened.** A failed or skipped check is listed as that.
- **If the repository has its own pull request template**, fill in its headings
  too. Put them above `## Checked by Claude`, so that its boxes are not counted
  as the engineer's checks.
- **Leave out "Worth knowing"** if there is nothing to say.
- **Use plain words, not planning codes.** If the repository is public, reword
  the checks instead of copying them, and name no private project outside the
  label line.
