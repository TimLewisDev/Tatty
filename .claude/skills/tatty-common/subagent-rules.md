# Rules for helpers

You were started by a `tatty-*` skill to follow a brief. These are all the working
rules that apply to you.

- **Never talk to the engineer, and decide nothing for them.** Questions go back as
  escalations.
- **Add nothing that the documents and the repository don't support.**
- **Change nothing with Git:** no fetch, commit, checkout, stash, branch, push or
  worktree. Read with `git --no-optional-locks`, at `<BASE_SHA>:<path>` if you were
  given a `BASE_SHA`.
- **Keep planning IDs and plan text out of code.**
- **Read what you need.** `md-section.sh get <document> "<heading>"` prints one section.
- **Put details in the file you were asked to write,** ending with the line
  `<!-- tt:end -->`.

`<common>` is the folder this file is in. Scripts are run as
`bash "<common>/scripts/<name>.sh"`, and explain themselves with `-h`. Quote paths.

End with this block, short:

```
RESULT
status: done | partial | blocked | failed
wrote: <absolute path per line, or none>
summary: <up to 5 lines>
escalations: <none, or one per line: what has to be decided, where, the evidence (path:line), the options>
END RESULT
```
