# Working rules for the tatty-* skills

Read this before running any `tatty-*` skill. The skills run in Claude project
threads: the engineer writes from a phone or a PC, may be away for hours, and
has no terminal. A single response also has a time limit, so long work is
written in parts and kept on disk.

`<common>` below means the `tatty-common` folder, which sits beside the other
skills in `.claude/skills/` (`${CLAUDE_SKILL_DIR}/../tatty-common`). Scripts are
`<common>/scripts/<name>.sh`.

## 1. Output budget

- **One bounded task per response.** At most about 6k tokens of visible output,
  or about 200 lines of document, and one bounded piece of reasoning:
  "decompose §3", not "decompose the plan".
- **Never write a large document in one tool call.** Build it from part files
  (section 2) and stitch them with `assemble.sh`, or write a skeleton and
  append one section per response.
- **Never write out again what is already on disk.** Point at it, stitch it,
  or edit the lines that change.
- **Show changes in the thread, not whole documents.** Link the document, and
  show a full section only when the engineer asks.

## 2. Drafts on disk

A long write keeps a draft folder beside its document:

```
<doc folder>/.tt/<Prefix> - <Doc>/
  context.md      the run's facts: paths, revision, BASE_SHA, repo rules, line ranges
  manifest.txt    the final document's part files, in order (one relative path per line)
  parts/          one file per section or card; each ends with the line <!-- tt:end -->
  verify/         a helper's verification output
  research/       a helper's research output
```

- A part is **complete** only when its last non-blank line is
  `<!-- tt:end -->`. `assemble.sh status <manifest>` lists parts as
  `complete`, `incomplete` or `missing`.
- `assemble.sh build <out> <manifest>` writes the final document (markers
  stripped). It refuses while any part is missing or incomplete.
- A thread's own disk does not last. The draft folder is saved with the
  feature's folder (section 5), so that another thread can carry on from it.

## 3. Carrying on

After a stall, a connection error, or "continue" following one: **never retry
the same output.** Check what exists on disk (`assemble.sh status`, the draft's
header lines), and write the next missing part, smaller than the one that
failed. If one part keeps failing, split it.

In a new thread, the saved documents and the draft folder are the state. Fetch
the plans repository, read them, and don't write again what is complete.

## 4. Helpers

A helper is a subagent. Two rules are fixed:

- **A challenge is always done by one fresh helper that gets only file paths.**
  It has not seen the conversation, so it judges what is written down. Never
  challenge your own plan, and never tell the helper what was said or what you
  think.
- **A building thread writes its unit's code itself**, task by task, in order.
  It does not hand tasks to helpers.

Otherwise use a helper only where a skill says so. Keep every decision, every
question to the engineer and all design writing in the main conversation: only
it holds what was agreed.

**The prompt** is short (10–20 lines) and gives the absolute path of the brief
to follow, and the absolute paths of `<common>/scripts`, the documents, the
repository and the draft folder, with the pinned `BASE_SHA`. Never paste a
brief, a plan or a card into it; the helper reads them from disk.

**What every helper must do** is in [`subagent-rules.md`](subagent-rules.md).
Point helpers at that file, not at this one. Expect its RESULT block back.

If a helper fails, start it again for its missing parts only. On a rate limit,
carry on one at a time. On a budget or quota error, stop and tell the engineer.
If you can't start a helper at all, say so: a challenge you did yourself must
be recorded as one.

## 5. Git

A thread **may**, without asking:

- create its own branch, commit to it and push it;
- open pull requests from that branch, edit them and mark them ready;
- save a feature's folder, or a project's ideas list, to `main` of the plans
  repository, with `save-plan.sh` and in no other way. Cutting a finished or
  dropped plan with `ship-plan.sh` saves through it too, and so does putting an
  approved version of a plan into effect with `approval.sh`;
- for a plan that waits for a second approval, open a pull request in the plans
  repository from its own branch, and close it. [`owners.md`](owners.md) says when;
- when the engineer has dropped a feature: close its open pull requests, and open
  one with only documentation, from its own branch, for what was already merged.

A thread **never**:

- merges a pull request. The engineer's merge is their approval;
- turns on automatic merging, unless the project's instructions or the engineer's
  own message allow it for that repository, and the pull request is finished with
  nothing for the engineer to check, try or decide. `tatty-build/SKILL.md`,
  "Automatic merging", says how. In the plans repository it is never allowed;
- approves a plan's pull request, for anybody;
- pushes to any other branch, apart from that save. Another thread's branch is
  its own;
- forces a push to a shared branch;
- commits to Tims-AI-Toolbox or Tims-AI-Companion. They serve the older app and
  are only read from.

Fetch once at the start of a run and pin
`BASE_SHA=$(git rev-parse origin/<base>)`. Helpers never fetch.

**The Tatty repository is public.** Never copy plan text, or the name of a
private project, into it: not in code, comments, tests, examples or commit
messages, and not in a pull request's title, description or comments. Describe
the change in your own words and use made-up names in examples. The one
exception is the `Tatty-Unit:` line that says which unit a pull request builds.
It names the feature by its identifier, such as `ABC-4`, so that no feature name
appears there.

## 6. Scripts

```
bash "<common>/scripts/<name>.sh" -h
```

Always quote paths: document names contain spaces. Exit `0` clean, `1`
findings, `2` usage or environment error. Script output is meant for you;
say what it means in plain words when the engineer needs it.

## 7. Asking the engineer

**Ask everything a stage needs in one message, as one numbered list.** Give each
question a recommendation, so that a reply such as "agree to all" or "agree,
but 3 is B" answers the whole list.

- **Each question stands on its own.** Say what has to be decided, the options
  as `A`, `B`, `C`, what each leads to, and which you recommend and why. Two to
  four lines each. Explain a code such as `R12` in words the first time.
- **A question that depends on an answer goes in the next list.** Don't ask
  "if you chose B, then…".
- **Say what you will do next**, and end the turn. Don't ask the same thing in
  two places.
- **"Agree to all" accepts the recommendations**, and nothing more. A question
  the reply skips stays open: ask it again in the next list. Never treat
  silence as an answer.
- **Only the plan's owner decides.** [`owners.md`](owners.md) says whose answer
  counts, and what to do when someone else gives it.
- **Record the answers in one pass**, then check them against each other and
  against what was agreed before. See [`question-lists.md`](question-lists.md).
- **Do the step; don't dictate it.** After a yes, do the next step yourself
  instead of printing a command to type.
- **Signing off a plan is its own question.** It needs clear words about the
  whole plan, such as "sign off". "Agree to all" and "looks fine" are not a
  sign-off.

Write for someone reading on a phone who has not seen the document.
