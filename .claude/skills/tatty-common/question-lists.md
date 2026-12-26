# Question lists

Everything a stage needs to ask goes to the engineer as one numbered list, each
question with a recommendation, so that one reply can answer it all
(`orchestration.md`, "Asking the engineer"). A question list file records the
questions and the answers by script, so that nothing is lost between the asking
and the reply, or if another thread carries on.

`<scripts>` is `<common>/scripts`. **`questions.sh` is the only writer of a
list**: never edit one by hand. Challenges and proposals have their own
documents and scripts (`challenges.sh`, `proposals.sh`); their questions go in
the same message, but their answers are recorded there.

## 1. Write the list

The list is `<feature folder>/.tt/<Prefix> - Questions/<name>.md`, named for
what it holds (`requirements`, `scope`, `design-choices`). Create it, then add
every question at once:

```bash
bash "<scripts>/questions.sh" init "<list>" --title "<Prefix>: <what these are>" --for "<what the answers feed>" --feature "<Prefix>"
bash "<scripts>/questions.sh" add "<list>" <<'EOF'
title: <the question, in one line>
ref: <what it refers to, e.g. "Open question 3" (optional)>
context: <what the person needs to decide it: the facts, the repository's
  precedent (path:line), what each option leads to; more lines indented two spaces>
take: <your recommendation and why, in one or two sentences>
option: <key> | <title> | <what it means, its cost> | recommended
option: <key> | <title> | <detail> | note
---
title: <the next question>
...
EOF
```

- Two to four options per question, exactly one marked `recommended`. `note`
  marks an option that needs the person's words when it is chosen (a reason,
  what to write instead).
- The context must stand on its own. Explain IDs with their words from
  `ids.sh gloss`, and never write "as discussed".
- Leave out a question that depends on another answer. It goes in the next list.

## 2. Ask it

Save the feature's folder, then post one message in the thread with every open
question, numbered from 1 in the list's order: the question, the options as
`A`, `B`, `C`, and the recommendation. If the message also holds challenges or
proposals, number them all in one run and keep track of which number is which.
Say that "agree to all" takes every recommendation. Then end the turn.

## 3. Record and carry out the reply

Record every answer in one pass, with the person's own words as the note where
they gave any:

`bash "<scripts>/questions.sh" decide "<list>" Q<n> <key> [--note "<their words>"]`

`bash "<scripts>/questions.sh" list --tsv "<list>"` gives
`id state decision ref title`. A row still `open` was not answered: put it in
the next message. Check the answers against each other and against what was
agreed before. If two conflict, ask again about just those. Then do what each
answer leads to, and mark it done:

`bash "<scripts>/questions.sh" applied "<list>" Q<n> "<what was done, in a few words>"`

In a new thread, the list's states say where things stand: open questions are
asked, or waited for if they already were, and decided ones are carried out.
