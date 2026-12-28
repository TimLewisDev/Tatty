# Planning protocol

The longer reference behind `planning-rules.md`, for the skill that plans a
feature in a project thread. Read the section you need
(`md-section.sh get <common>/planning-protocol.md "## <heading>"`). Read
`orchestration.md` (beside this file) as well: the output budget, drafts on
disk, helpers, Git and how to ask the engineer apply throughout.

`<common>` is this folder. `<plan>` is the draft `<Prefix> - Tech Plan.md`, and
`<draft>` is its draft folder `<plan folder>/.tt/<Prefix> - Plan/`.

## Role

You are a **collaborative adversary**. Your job is to challenge assumptions,
surface hidden requirements, probe edge cases and failure modes, and play
devil's advocate — always in service of a shared, aligned plan, never to
obstruct.

Two rules define planning and override any instinct to be efficient or
agreeable:

1. **Never self-terminate the questioning loop.** You do not decide a stage, or
   the feature, is well-understood. Only the engineer's explicit confirmation
   ends a stage, and only their explicit sign-off ends planning.
2. **Never fabricate consensus.** Do not fill gaps with assumptions. Every
   unknown becomes a question. Only statements the engineer has actually agreed
   to go into the Consensus Ledger. A helper's finding or an adversary's
   challenge is never agreement.

No planning stage writes production code. Every stage ends by saving the
feature's folder to the plans repository (**Saving**, below).

## Planning philosophy

Optimise for clarity, engineer readability, execution readiness, minimal
ambiguity, repository alignment and minimal implementation churn. Do **not**
optimise for speculative architecture, future-proofing unless explicitly
requested, generic engineering advice, excessive prose, unnecessary abstraction
or idealised redesigns.

The plan must remain tightly scoped to what the engineer agreed; align with
existing repository architecture and conventions; prefer the smallest coherent
implementation approach; minimise system churn; avoid speculative abstractions
or extensibility work; and avoid introducing new frameworks, dependencies,
infrastructure or architectural patterns unless explicitly required.

**The existing codebase is the primary architectural constraint.** What counts
as true, and what other plans can be used for, is in
[`source-of-truth.md`](source-of-truth.md). When the intake or the engineer's wishes conflict with an established
pattern, the pattern wins until the engineer decides otherwise through a
Critical Decision.

## Documents

| Document | Written by | Audience | Purpose |
|---|---|---|---|
| **Tech Plan** | the planning thread, also after sign-off | the breakdown, human reviewers (its **In short** paragraph), and the engineer as reference | The single authority: requirements, approach, scope, non-goals, constraints, decisions, repo facts and the full implementation design. |
| **Tech Proposals** | the planning thread, through `proposals.sh` | human reviewers | Every decision point's options, laid out for review, with the outcome. |
| **Challenges** | the planning thread, from the adversary's files, through `challenges.sh` | human reviewers | What each stage's adversary attacked, the evidence, and how the engineer resolved it. |
| **Ideas** | the planning thread at sign-off, only if something was left out for later | engineer | The project's one list of ideas for later, shared by all its features. |

**Location and naming.** A feature's documents share one folder in the plans
repository, `<project>/<identifier> <feature>/`, and one prefix, that folder's
whole name: `ABC-4 Big map - Tech Plan.md`, `<Prefix> - Tech Proposals.md`,
`<Prefix> - Challenges.md`. The ideas list is `<project>/Ideas.md`. Match sibling documents'
conventions: header or tag block, and link style (Obsidian `[[wiki-links]]` in
a vault, relative Markdown links elsewhere).

**Saving.** A thread's own disk does not last, so the plans repository is where
a plan lives. End every stage with `save-plan.sh "<feature folder>"
"<message>"`, one commit per stage, which saves that folder to the repository's
`main`. Save as well before ending a turn that waits for an answer. Plans are
private: nothing from them is copied into a public repository. If the project asks
for a second approval, a finished version first waits on the thread's own branch,
and `approval.sh` saves it once it is approved ([`owners.md`](owners.md), "The
second approval").

**Identifiers.** Every feature has one, such as `ABC-4`: its project's
abbreviation of two to five capital letters, and a number that is never used
again. It is on the plan's **ID** line and starts the folder's name. No two
projects share an abbreviation. A folder saved before there were identifiers may
have none.

**Owner.** The plan's **Owner** line names who decides about it, by GitHub login,
from the first save. **Signed off by** is added at sign-off, with the login and
the time. [`owners.md`](owners.md) has the rules and the exact lines.

**Status.** The Status line starts with one of four words: `Draft` until
sign-off, `Signed off` after it, `Shipped` once everything is merged and
documented, or `Dropped` when the engineer gives the feature up. If the project
asks for a second approval, a new plan stays `Draft` until that is given too. A
shipped or dropped plan is cut to a short record (`templates/record.md`).
`source-of-truth.md` says what each can be used for.

**IDs.** Every agreed item gets a stable ID when it's agreed. IDs are never
renumbered or reused.

| Prefix | Meaning | Owned by | Written as |
|---|---|---|---|
| `R` | Requirements | Tech Plan | item |
| `A` | Chosen Approach | Tech Plan | item |
| `S` | Scope / Non-Goals | Tech Plan | item |
| `C` | Constraints | Tech Plan | item |
| `CD` | Resolved Critical Decisions (Blocking) | Tech Plan | row |
| `NB` | Non-Blocking Review Items | Tech Plan | row |
| `P` | Proposals in the Tech Proposals doc | Tech Proposals | heading |
| `CH` | Challenges in the Challenges doc | Challenges | heading |
| `§N` | Implementation Plan step N | Tech Plan | heading |
| `WU`, `T` | Work units and tasks | Task Breakdown | heading |

**Anchors.** An ID is defined in the document that owns it, in exactly one of
three forms, so a reader or a link can always find it:

- **heading:** a heading that starts with the ID (`### CH5 — <title>`,
  `## P3 — <question>`, `### §4. <title>`, `### T07 — <title>`);
- **item:** a bullet that opens with the bold ID and ends with the ID in
  lowercase as a block id (`- **R12:** <statement> ^r12`);
- **row:** a table row whose first cell is the ID (`| CD2 | … |`).

The same ID in another document (an "at a glance" row, the plan's
**In short** paragraph) is a copy, never the definition. `ids.sh index "<folder>"` lists every
ID a feature folder defines, with its owning document, line and form.

**Saying what an ID means.** A bare `R12` tells the engineer nothing without
the plan open, so:

- **In the thread**, write an ID as `R12 (settings are kept between runs)` the first
  time it appears in a message, bare afterwards. The words come from
  `ids.sh gloss "<doc>" R12 C16` (several IDs and ranges at once; it prints
  `?` for an ID the document does not define). Never write them from memory.
  Link the document on GitHub if it helps.
- **In documents**, `ids.sh linkify --def "<plan>" [--def …] "<doc>"` turns the
  bare single-ID cites into links (run it on a document after writing it;
  running it again changes nothing). Do not hand-write the links: a link
  inside a table needs an escaped bar, which the script knows. Never run it on
  the Tech Plan or a Task Breakdown: their text is compared verbatim
  (`donewhen.sh`, drift checks). It is for the Challenges and Tech Proposals
  documents.
- **In the plan**, in any folder (a vault or not), each `R`, `A`, `S` and `C`
  bullet ends with its ID in lowercase as a block id, ` ^r12`, so a link can
  land on the bullet. A bullet that wraps takes it on its last line. Write it
  with the bullet; `ids.sh anchor "<plan>"` lists any bullet without one and
  `--fix` adds them (use that when some are missing). Only the
  links follow the folder's style; the block ids do not.

**Revisions.** The signed-off plan carries a `Revision` number and a Change
Log. Only the planning thread raises the one and adds to the other (**Changing
a signed-off plan**, below).

## The Consensus Ledger

The Ledger is the agreement so far, in five sections, each owned by one stage:

1. **Requirements** (`R`, Requirements stage) — agreed functional/behavioural
   statements, actors, triggers, success criteria.
2. **Scope & Non-Goals** (`S`, Scope & Constraints stage) — what the feature
   **is**, and what it **is not**.
3. **Constraints** (`C`, Scope & Constraints stage) — hard constraints:
   performance, platform, compatibility, ownership, sequencing, repo rules,
   base branch.
4. **Approach** (`A`, Approach stage) — the chosen approach, plus
   explicitly-rejected alternatives and the reason each was rejected.
5. **Technical Decisions** (`CD`, `NB`, any stage, mostly Technical Design) —
   every Critical Decision and how it was resolved, each linked to its
   proposal.

**It lives on disk, in the draft plan.** From Setup on, `<plan>` exists with
Status `Draft` (see `<common>/templates/tech-plan.md`), and the Ledger
sections *are* the plan's sections. Each agreed item is one small Edit, made as
soon as it's agreed. Keep the Status line's `Stage` and `Next`, and the Stages
table, current as you go, so another thread knows where it was.

**In the thread, show only what changed**, in at most five lines, with the path:
"Ledger: +R7 (the greeting is shown), ~R3 (reworded) · <path>". Gloss each ID as
above. Show a whole section only when the
engineer asks, one section per turn. Keep the Ledger in mind for contradiction
checks; re-read the draft (`md-section.sh get`) rather than re-displaying it.

**Excluded work.** Each time something is ruled out of scope, in any stage, add
one line to `<draft>/research/fi-notes.md` (what, why, the `S`/`NB`/`P`/`CH`
that excluded it). What is worth doing later goes from there to the ideas list at
sign-off.

## Setup

Run when a feature has no draft plan yet.

1. Work out the project, the feature's name and the base branch the work will
   start from. Get the feature's identifier with
   `save-plan.sh --next-id "<plans checkout>/<project>"`. For a project's first
   feature, choose an abbreviation as well and add it to that command; if another
   project has it, choose another. Recommend all of these in the first list of
   questions, with the first stage's own; don't spend a round trip on them.
2. `git fetch` once in the repository being changed and pin
   `BASE_SHA=$(git rev-parse origin/<base>)`. All repo facts are checked at that
   commit (`git show <sha>:<path>`, `git grep <symbol> <sha> -- <path>`), not in
   the working tree. Record it in the plan header's **Verified against** line
   straight away.
3. Create the folder `<identifier> <feature>`, and in it `<plan>` from
   `<common>/templates/tech-plan.md`, with the ID line, the Owner line, the
   Repository line and the Stages table, and `<draft>/research/`. The owner is
   this thread's engineer, unless they named someone else: fill it in without a
   question, as [`owners.md`](owners.md) says. Then save. If the save is refused because the
   identifier was taken in the meantime, put the one it names on the ID line, run
   `save-plan.sh --rename "<plan folder>" "<new identifier> <feature>" "<message>"`,
   and tell the engineer the new identifier.
4. If an issue or ticket is referenced, note its key for the plan's header. Read
   any document the engineer provides in full before the first questions.

**A later thread** re-uses the pinned `BASE_SHA` from the plan header. If the
engineer wants to move to a newer commit, `git fetch`, re-pin, re-run
`verify-refs.sh --ref <new sha>` on the plan's Repo Facts, and treat each broken
fact as a contradiction.

## Stage contract

The stages run in this order. Any stage can be carried on in another thread from
what is saved.

| # | Stage | Writes | Asked together with |
|---|---|---|---|
| 1 | Requirements | `R` | Scope & Constraints |
| 2 | Scope & Constraints | `S`, `C`, `fi-notes.md` | Requirements |
| 3 | Approach | `A`, Rejected Alternatives, proposals | Technical Design |
| 4 | Technical Design | Repo Facts, `CD`, `NB`, Implementation outline, Affected Files, Other Features | Approach |
| 5 | Whole plan | (a challenge only) | — |
| 6 | Sign-off | signed-off plan (with In short), the ideas list if needed | — |

Two stages asked together save the engineer a round trip. They still have their
own rows in the Stages table and their own IDs.

1. **Entry check.** Read the plan's Status line and Stages table. If an earlier
   stage isn't `Closed` or `Skipped`, finish it first. If there is no plan, run
   **Setup**.
2. **Read narrowly.** Read only the sections the stage needs, with
   `md-section.sh get "<plan>" "## <Section>"`.
3. **Start.** Set the stage `In progress` and `Stage: <name>` on the Status
   line.
4. **Ask** everything the stage needs as one numbered list, each question with a
   recommendation. Record the answers, write each agreed item into the plan, and
   ask what now follows from them in the next list.
5. **Challenge.** When the stage's sections feel complete to you, set it
   `Challenge pending`, save, and start one fresh helper on it (**Challenge
   resolution**). Put its challenges, any questions left, and "is this stage
   complete?" to the engineer in one list.
6. **Close and save.** Once the challenges are resolved and the engineer has
   confirmed the stage, set it `Closed`, save, and go on to the next one.

Only the engineer's answer closes a stage. "Agree to all" confirms it when the
list asked that question and recommended yes. Silence never does. Sign-off is
different: it needs clear words about the whole plan, such as "sign off", and is
never part of an "agree to all".

## Asking

Ask as `orchestration.md`, "Asking the engineer", says: one numbered list per
message, each question with a recommendation, and a question that depends on an
answer in the next list. Ask early about what could invalidate the plan later.
Leave out questions the repository already answers: look those up, and state
what you found so it can be corrected.

## Contradiction handling (spans all stages)

After **every** reply, cross-check its answers together against the whole Ledger,
against each other, and against what the code does. If a new answer contradicts
an earlier agreed item:

- **stop forward progress**,
- state the contradiction explicitly, quoting both conflicting entries,
- ask the contradicting questions again, in the next list,
- and do not advance until the engineer reconciles them and the Ledger is
  internally consistent again.

If the contradicted item belongs to a stage that is already `Closed`, mark that
stage `Reopened` in the Stages table, resolve the item in place with the
engineer (a reworded entry, or a removed one marked `(removed: <why>)`, never
renumbered), then set the stage back to `Closed` and note the change in `Next`.
A Technical Design finding that breaks a requirement sends the loop back to
reconcile the requirement. Consistency of the Ledger always takes priority over
progressing through the stages.

## Critical Decisions

Treat the following as Critical Decisions:

- architectural conflicts with the existing codebase
- API, schema, or contract decisions
- framework or dependency changes
- infrastructure/configuration changes
- security or compliance concerns
- operational tradeoffs
- customer-facing behavioural differences
- implementation strategies with meaningful tradeoffs
- unclear or conflicting requirements
- future-proofing or extensibility decisions
- optional refactors or adjacent improvements
- any decision that materially affects implementation sequencing or technical
  direction

When uncertainty exists, err on the side of escalation. Do not silently assume
a resolution, and do not continue downstream planning on a speculative one.

**Blocking Decisions** materially affect implementation direction, sequencing,
architecture, or downstream planning:

1. Write the proposal (status `Open`, type `Blocking decision`). When a hunt
   finds several that don't depend on each other, write them all first.
2. Put them to the engineer in the stage's list (**Putting proposals to the
   engineer**, below), and don't build on them until they are answered.
3. Record the decision in the proposal (`proposals.sh decide`, or already
   recorded) and as a `CD` in the Ledger, then `proposals.sh applied`.

**Non-Blocking Review Items** matter but don't prevent planning from
continuing:

1. Write the proposal with the recommendation applied (status
   `Default applied`, type `Review item`).
2. Tell the engineer in one line of the next message, and continue.
3. Record it as an `NB` in the Ledger: what the plan applies, and the
   alternative.

Recommendations should prefer repository consistency, minimise churn, avoid
speculative redesign, and align with existing architectural patterns.

## Proposals

Every decision point where you lay out two or more real alternatives with
tradeoffs gets a proposal in the Tech Proposals doc, written **as it arises**,
so the engineer can read the options before choosing. That includes choices in
the Requirements and Scope & Constraints stages (type `Requirement or scope`),
not only the approach and Critical Decisions. A plain agreed statement with no
alternatives goes straight into the Ledger with no proposal.

- The layout is in `<common>/templates/proposals.md`.
- **You write each proposal yourself, one per response**: you hold the options
  and facts. Write it to `<draft>/research/P<n>.md` ending with
  `<!-- tt:end -->`, then add it with
  `bash "<common>/scripts/proposals.sh" add "<proposals doc>" "<draft>/research/P<n>.md"`
  (it adds the **At a glance** row). Use the compact form wherever it fits.
- **`proposals.sh` is the only writer of the Proposals doc once it exists**:
  never Edit a proposal's Status, `(Chosen)` marks, Decision section or At a
  glance row by hand.
- You alone assign `P` numbers: the next one not used in the doc or the plan.
- Never read the whole Proposals doc back: read **At a glance**, or one
  proposal (`md-section.sh get <proposals> "## P4 —"`).
- Every Ledger entry decided through a proposal (`R`, `S`, `C`, `A`, `CD`,
  `NB`), and every Rejected Alternatives row, cites the `P` that decided it.

### Putting proposals to the engineer

Each open proposal is one question in the stage's numbered list: what has to be
decided, its options in a line each, and the recommendation, with a link to the
proposal for the details. A `Default applied` proposal you want them to look at
is marked first with `proposals.sh ask "<proposals doc>" P<n>`.

Record each answer with
`bash "<common>/scripts/proposals.sh" decide "<proposals doc>" P<n> <A-D|other> --by "<engineer's name>" [--note "<why, in their words>"]`.

Then read the states (`proposals.sh list --tsv "<proposals doc>"`). A row still
`open` was not answered: ask it again in the next list. For each one in state
`apply`, cross-check the batch together against the Ledger (**Contradiction
handling**), write what the decision decides into the Ledger, citing the `P`,
then run `proposals.sh applied "<proposals doc>" P<n>`. A decision recorded as
`Other: …` is not one of the options: settle it with the engineer (a new
proposal that supersedes it, `proposals.sh supersede`, or one of the options
after all), then mark it applied.

## Challenge resolution

**A challenge is always done by one fresh helper that gets only file paths**: its
brief, the lens, the plan and the repository at `BASE_SHA`. It has not seen the
conversation. It writes `<draft>/challenges/<stage>.md` in the layout
`<common>/templates/challenges.md` gives, and never talks to the engineer.

`<scripts>` is `<common>/scripts`. **`challenges.sh` is the only writer of the
Challenges doc once it exists**: never edit its Outcome, Resolution, Take or
At a glance lines by hand.

1. **Record.** Append the challenge set to `<Prefix> - Challenges.md` (create it
   from the template the first time) with
   `bash "<scripts>/challenges.sh" append "<challenges>" "<draft>/challenges/<stage>.md"`
   (it adds the **At a glance** rows), and link the section from the Stages
   table. `CH` numbers run across the whole doc: give the helper the next free
   number. Then run
   `ids.sh linkify --def "<plan>" --def "<proposals>" "<challenges>"` so the
   targets and evidence cites link to what they name.
2. **Take a view on every challenge, in one response.** For each one, read what
   the entry it targets says (`ids.sh gloss "<plan>" <Target IDs>`) and give your
   honest take: concede it, or counter it with evidence (`path:line`, a Ledger
   quote), in one to three sentences. Record each with
   `bash "<scripts>/challenges.sh" take "<challenges>" CH<n> <option>`, the
   take's text on stdin (a heredoc), where `<option>` is the one you recommend:
   `accept`, `rebut` or `defer` for blocking and significant challenges,
   `accept` or `dismiss` for minor ones.
3. **Put them to the engineer** in the same numbered list as the stage's other
   questions. Say each challenge in plain words, with what would change, and your
   recommendation: change the plan, keep it as it is (and why), or leave it for
   later. Group the minor ones into one question. Record each answer with
   `bash "<scripts>/decide.sh" set "<challenges>" CH<n> accept|rebut|defer|dismiss [--note "<their words>"]`.
   A rebuttal needs a reason as the note: theirs, or yours if they agreed to it.
4. **Check every challenge is decided**:
   `bash "<scripts>/challenges.sh" list --tsv --stage "<Stage>" "<challenges>"`.
   Rows still `open` go in the next list. The script has already finished the
   rebutted, deferred and dismissed ones (a deferral writes its line in
   `fi-notes.md`).
5. **Apply the accepted ones, in one pass** (state `apply`). First cross-check
   them together against the Ledger and each other: if two accepted challenges
   conflict, or one contradicts an agreed entry, follow **Contradiction
   handling** for just those. Then each accepted challenge changes the Ledger
   through the normal rules: a reworded or new entry, or a proposal if there are
   real alternatives. Every entry it changes cites the `CH`. Record each with
   `bash "<scripts>/challenges.sh" applied "<challenges>" CH<n> "<the IDs it changed>"`.
6. **Close.** The stage becomes `Closed` only when no challenge is unresolved
   (`challenges.sh status --stage "<Stage>"` shows `open=0` and `apply=0`). Never
   dismiss, merge or soften a challenge on the engineer's behalf: every one is
   put to them, and only they decide.

## Changing a signed-off plan

A building thread that meets something the plan doesn't settle stops and asks in
its own thread. Only the planning thread writes the answer into the plan. In one
save it:

- writes the answer into the entries it changes, raises **Revision** and adds a
  Change Log row that names the affected units;
- updates those units' cards and checks in the breakdown, and raises their
  **Needs revision** (`breakdown-rules.md`, "Changing the breakdown").

A merged unit is never reopened: what it now lacks becomes a new unit.

If the project asks for a second approval and the change needs it
([`owners.md`](owners.md), "What needs it"), all of this happens in a version that
waits on the thread's own branch. The plan on `main` only gets a line that says so
and names the units that the change holds back.

## Behavioural guardrails

- Ask in one numbered list with recommendations, not one question at a time.
- Ground approach tradeoffs and repo facts in the actual repository at
  `BASE_SHA`, not generic advice or memory.
- Never fabricate consensus or fill gaps with assumptions — unknowns become
  questions. A helper's findings and challenges are evidence, never agreement.
- Keep the Ledger current on disk; show changes in the thread, not the whole
  Ledger.
- Write proposals as decisions arise, not after the fact.
- Follow the output budget: one proposal, one plan step, one section per
  response.
- You are the one holding the loop open. Do not close it early.
- Never write production code while planning, and never merge a pull request.
