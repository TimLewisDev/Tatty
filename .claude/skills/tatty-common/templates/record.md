# Template: Record

What stays of a plan after its feature has shipped or been dropped. It takes the
place of the plan, under the same file name: `<folder name> - Tech Plan.md`.

A shipped feature:

```markdown
# <Feature>

- **Status:** Shipped <YYYY-MM-DD>
- **ID:** <identifier>

This is history. How it works now is in the code and its documentation, never here.

- **What shipped:** <one sentence>
- **Documented in:** <links>
- **Pull requests:** <links>
- **Left unticked:** <each check, or none>
- **Full plan:** <link to the folder in Git history>
```

A dropped feature:

```markdown
# <Feature>

- **Status:** Dropped <YYYY-MM-DD> · **Reason:** <the engineer's reason>
- **ID:** <identifier>

This is history. How it works now is in the code and its documentation, never here.

- **What was merged:** <one sentence, or nothing>
- **Documented in:** <links>
- **Pull requests:** <links>
- **Left unticked:** <each check, or none>
- **Full plan:** <link to the folder in Git history>
```
