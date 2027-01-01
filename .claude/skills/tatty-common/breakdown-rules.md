# Rules for units and tasks

For the skills that split a plan and that build it.

## Authority

The plan says what gets built, and a card never overrides it. If the plan and the code
disagree in a way that matters, ask. Only the planning thread changes a signed-off plan or
its breakdown, with two exceptions: a thread that plans or splits the feature may write
the Owner line, and the Claude Project line as [`owners.md`](owners.md) says, and any
thread may put an approved version into effect with `approval.sh apply`.

## The breakdown and progress

`<Prefix> - Task Breakdown.md` stands beside the plan. No document records progress: it is
worked out from the pull requests in the build repository. Each names its unit, and the
plan revision it was built from, on a line of its own:

`Tatty-Unit: <identifier> <unit> r<revision>`

Only a feature whose folder name has no identifier is named as `<product>/<folder>`
instead. `units.sh` prints each unit's state, and `units.sh -h` explains them. A unit can
wait for units of its own feature, for a whole other feature (`ABC-2`) or for one unit of
it (`ABC-2/WU3`).

## Tasks

A task is what gets *implemented*. It is a good one if:

- it has one concern and one executor, and can be reviewed in one sitting;
- the code compiles after it, without a later task;
- someone with only the card, the plan steps it links to and the files under "Read first"
  can do it;
- nothing about it is still to be decided.

Split a plan step that creates an interface and its users that can compile in stages, that
mixes code with work in a tool, or that wouldn't fit in one review. Don't split only to
mirror files.

## Units

A unit is what gets *checked* and reviewed: consecutive tasks, usually two to five, built
by one thread in one pull request. No task is checked on its own.

- **Whole.** Every task that its checks need is in it or in a unit it depends on. After it
  the code compiles, and nothing that worked before is broken.
- **Something to notice.** It can be described as "after this unit you can…".
- **Small enough** to review in one go on a phone.
- **Side by side where possible.** It waits for another unit only if it needs that one's
  result or changes one of its files. Two units that change the same file never run at the
  same time. Documentation is the exception (`README.md`, `CLAUDE.md`, `AGENTS.md` and
  anything in a `docs/` folder): the unit merged second settles a clash.
- **True documentation.** It corrects the documentation that it makes untrue.
- **Exactly one last unit,** which every other unit comes before. It also accounts for
  every decision in the plan, so that the plan can be cut once it is merged.

## Executors

| Executor | Use for |
|---|---|
| **Agent** | Code and text files. The building thread writes them |
| **Engineer** | Work in a tool, such as an editor or an admin console, and anything the repository says must not be edited by hand. The thread gives them the steps and waits |

A check is **Agent**, **Engineer**, or **Agent + Engineer**, where the agent does its part
first and the rest becomes a box to tick in the pull request. Prefer checks that the agent
can run. The repository's own instructions win over these defaults, also on how to build
and check it. If they don't say how, ask once, and record it in the breakdown's header.

## The plain-English summary

Every unit and every card opens with **In plain English**, for a colleague who doesn't
write code: two to four short sentences on what someone can do or see afterwards, or what
it makes possible if nothing is visible yet. No code names, file paths or acronyms, and
outcomes instead of mechanics.

Good: *"Adds the place where each user's saved filters are kept, so they're still there
next time the app opens. Nothing is visible yet; a later task adds the screen that uses
them."*
