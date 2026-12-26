# Set up a Claude project for Tatty

Tatty plans a feature with you, splits it into units, and has Claude build each
unit in its own thread. Every unit arrives as one pull request, and nothing is
finished until you merge it. You can do your part from a phone or a computer.

Setting up takes three steps, once for each project. Nothing has to be
installed.

## 1. Have three repositories on GitHub

| Repository | What it is for |
|---|---|
| `Tatty` | The skills that Claude follows. Threads only read it |
| `tatty-plans` | Your plans. Make it private, and give it a `main` branch by adding a README |
| The one being built, such as `acme/recipe-app` | Where the pull requests are opened |

`Tatty` and `tatty-plans` must belong to the same GitHub account, because the
skills look for the plans beside `Tatty`. If the `Tatty` you are reading belongs
to someone else, fork it and use your fork.

Claude needs access to all three. Connect your GitHub account to Claude, and
install the [Claude GitHub App](https://github.com/apps/claude) on them.
[Set up GitHub access](https://code.claude.com/docs/en/claude-projects#set-up-github-access)
has the steps.

## 2. Add them to a project

Create a project at [claude.ai/code](https://claude.ai/code), under **Projects**,
and add the three repositories under **Context**. In a project you already have,
add them in **Project settings > Environment**.

Every cloud thread started after that loads the skills from `Tatty` by itself.
To use them in another project, add the same repositories there and repeat
step 3.

## 3. Paste the instructions

Open **Project settings > General > Project instructions** and paste this:

```text
Features are planned and built with the skills in the Tatty repository.

Threads:
- Threads may push plans to the main branch of tatty-plans, using the Tatty skills' save script. Everywhere else, a thread pushes only to its own branch.
- Never merge a pull request or turn on automatic merging. I merge, and that is my approval.

Project chat:
- To plan a feature, start one planning thread for it with /tatty-plan <project>/<feature>.
- Start building only when the feature's breakdown in tatty-plans has a dated Go-ahead line. That go-ahead covers every unit, so don't ask me again.
- Start one thread for each ready unit, side by side. Name the thread after the unit, and give it /tatty-build <project>/<feature> <unit>. Never start a second thread for a unit that has one.
- When a thread reports that a unit is merged, start the units it lists as ready. Pass anything it says about later units to the planning thread.
- When I say "continue", run /tatty-build <project>/<feature> in a thread, then start the units it lists.
- When a building thread is stopped on a question, pass the question to the planning thread, and my answer once I give it, with my own message attached. Don't answer for me.
- When the planning thread says which units a change affects, tell those units' threads to fetch the plan and carry on.
```

The instructions reach threads that start after you save them, not threads that
are already running.

## Using it

1. In the project's chat, describe a feature and ask for it to be planned. A
   thread asks you questions, a numbered list at a time, until you sign off the
   plan.
2. The plan is split into units. You see the list and give one go-ahead for all
   of them.
3. Threads build the units that don't wait for anything. Each pull request has a
   section called **For you to check**. Tick what you have checked, then merge.
   A box you leave unticked is recorded as not done.
4. Each merge starts the units that were waiting for it. If nothing happens
   after a merge, say "continue" in the project's chat.

If a thread meets a decision that the plan doesn't settle, it stops and asks you
in that thread. The other units carry on.

## If something doesn't work

- **A thread doesn't know a `/tatty-…` skill:** check that `Tatty` is in the
  project's repositories, then start a new thread. Threads that were already
  running don't pick it up.
- **A thread asks whether it may save a plan:** the instructions from step 3 are
  missing, or the thread started before you saved them.
- **No unit starts:** the breakdown has no go-ahead yet, or every remaining unit
  waits for a pull request that you haven't merged. "Continue" tells you which.
