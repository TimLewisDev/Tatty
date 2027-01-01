# Set up a Claude project for Tatty

Tatty plans a feature with you, splits it into units, and has Claude build each
unit in its own thread. Every unit arrives as one pull request, and nothing is
finished until you merge it, unless you allow [automatic merging](#automatic-merging).
You can do your part from a phone or a computer.

- **To start with a product,** follow the steps below. Steps 1 and 3 are needed again for
  each further product, step 2 only once.
- **To join a product that others already plan with Tatty,** go to [Join a team](#join-a-team).

Nothing has to be installed on your computer.

## 1. Have two repositories on GitHub

Each product has its own two:

| Repository | What it is for |
|---|---|
| The code, such as `acme/recipe-app` | Where the pull requests are opened, and where the documentation of what is built goes |
| The plans, such as `acme/recipe-app-plans` | The product's plans. Its name has to end in `-plans`, which is how Claude finds it |

Make the plans repository private. Create both with a README, because that gives them a
`main` branch. They can belong to any account or organization.

**The access that is needed:**

- **You, and everybody who joins,** need write access to both. Everyone who can read the
  plans repository sees every plan in it, so products that not everybody may see need a
  plans repository each.
- **Claude** needs its GitHub App on both. Connect your GitHub account to Claude, and install
  the [Claude GitHub App](https://github.com/apps/claude) on them. In an organization, an
  owner has to do or approve that.
  [Set up GitHub access](https://code.claude.com/docs/en/claude-projects#set-up-github-access)
  has the steps.
- **Tatty's own repository** is public. Nobody needs access to it or a copy of it.

If you have designs or a description of what the product is meant to be, they can go into the
product's [`Design/` folder](plan-files.md#design-documents) in the plans repository, where
Claude reads them when it plans.

## 2. Add Tatty's skills to your Claude account

The skills that Claude follows are a plugin. Each person adds it once, for all their
projects:

1. On claude.ai, open [**Customize > Plugins**](https://claude.ai/customize/plugins).
2. Choose **Add > Add marketplace**, and enter `TimLewisDev/Tatty`.
3. Select the plugin `tatty` that now appears, and then **Add**.
4. Turn on **Sync automatically** for the marketplace, so that newer versions of the skills
   reach you by themselves.

On a Team or Enterprise plan, an Owner decides whether members can add plugins of their own.
If you can't, ask them to allow it.

## 3. Set up a Claude project

Create a project at [claude.ai/code](https://claude.ai/code), under **Projects**, with
**New project**. Then paste this into its chat, with your own two repositories in the first
line:

```text
Add the repositories acme/recipe-app and acme/recipe-app-plans to this project. Then set the project instructions to exactly the text below.

Features are planned and built with Tatty's skills. The plans are in the plans repository, whose name ends in -plans. Start and pass on what its threads ask for, within these rules:

- The code says how things work today, and then the documentation beside it. A plan only says what should change next, and a shipped or dropped plan is history.
- Plan or drop a feature: one thread with /tatty-plan <product>/<feature>. Overview: /tatty-overview <product> in a thread.
- Build only when the breakdown in the plans repository has a dated Go-ahead line. It covers every unit, so don't ask me again. One thread for each ready unit, side by side and named after it, with /tatty-build <product>/<feature> <unit>. Never a second thread for the same unit.
- "Continue", from me or another of my projects: run /tatty-build <product>/<feature> in a thread, then start the units it lists.
- If those units belong to a feature that is built in another of my projects, send that project the message the thread gives you instead.
- Questions go to the planning thread, and so does my answer, with my message attached. Don't answer for me.
- Threads may push plans to the main branch of the plans repository, using Tatty's save script. Everywhere else, a thread pushes only to its own branch.
- Never merge a pull request or turn on automatic merging. I merge, and that is my approval.
```

Claude may ask you to confirm. If it can't do either part, do it yourself: the
repositories are in **Project settings > Environment**, and the instructions, which are
everything after the first paragraph, in **Project settings > General**.

Keep only one repository whose name ends in `-plans` in a project. With several, Claude
can't tell which one is meant, and saves nothing.

Every cloud thread started after that has the skills and follows the instructions. Threads
that are already running don't.

To see the plans on your PC or phone, [get Tatty's app](../README.md#get-the-desktop-app) and
[add the product](desktop-app.md#products) there. Each person does that on each of their
devices.

**If you set up a project with an earlier version of this text,** it goes on working. The
earliest one lacks the part about another of your projects. Without it, say "continue" in
the other project yourself.

## Join a team

Whoever joins works in a Claude project of their own, with the same two repositories:

1. Ask for write access to the product's code repository and its plans repository. Connect
   your GitHub account to Claude, as in
   [Set up GitHub access](https://code.claude.com/docs/en/claude-projects#set-up-github-access).
   The Claude GitHub App is usually on both repositories already.
2. [Add Tatty's skills](#2-add-tattys-skills-to-your-claude-account) to your Claude account.
3. [Set up a Claude project](#3-set-up-a-claude-project) with the same two repositories and
   the same text.
4. If you want the app, [add the product](desktop-app.md#products) in it.

You then see the same plans as everybody else, and what you plan is saved beside them. Each
plan has [an owner](skills.md#what-you-decide), who decides about it. If a thread of yours has
a question about a teammate's plan, it names the owner, and you pass the question on. After
a merge that frees one of your units, say "continue" in your project's chat.

## Work on Tatty itself

This is only for people who change Tatty. Their project has the repository `Tatty` and its
plans repository, `tatty-plans`, and the same text. It doesn't need the plugin, because
threads load the skills from the `Tatty` repository. If both are there,
[the repository's own count](skills.md#how-the-skills-reach-a-thread).

## Working in projects

### One project or several

The plans on GitHub are what your projects have in common. A Claude project is only a
place to work, so have as many as suit you, for the same product too. Each project of a
product sees every plan of it, and Tatty warns about clashes and starts waiting units across
all of them.

- **Give a feature its own project** if it is large, runs for weeks, or needs notes and
  instructions of its own. Archive the project once the feature has shipped.
- **Let small features share one,** such as one for each area of the product.
- **In a team, everyone has their own,** because a Claude project belongs to one person.

Plan and build a feature in the same project, so that a building thread's question
reaches the thread that planned it. The plan names that project, and in your other projects
Claude tells you where the feature is instead of working on it.

**To move a feature to another of your projects,** open the feature in Tatty's app, press
[**Hand over**](desktop-app.md#the-message-that-hands-a-feature-over) and choose the project.
Then paste the message into that project's chat. If the app doesn't offer the project, for
example because it is new and no unfinished plan names it yet, write there yourself, with the
feature's identifier: `/tatty-plan ABC-4, move it here`. Claude carries on where the feature
stands, and from then on its units and their questions belong to that project. You stay the
plan's owner. The other project needs the same plans repository, and the one being built.

A feature can't move while one of its units has an open pull request, or while a version of
its plan waits for a second approval. The app then offers only the feature's own project
and says why, and Claude tells you what it waits for and changes nothing.

### Automatic merging

With the text above, you merge every pull request. To let those that have nothing
for you to check merge by themselves, replace the line that starts with "Never
merge a pull request" with this one, and name your own repository:

```text
- Never merge a pull request directly. In acme/recipe-app, turn on auto-merge for a finished pull request that has nothing for me to check, try or decide. Otherwise leave auto-merge off: I merge, and that is my approval. In every other repository, never turn on auto-merge.
```

In that repository on GitHub, turn on **Settings > General > Allow auto-merge**, and
make the checks that must pass required for the base branch. GitHub waits only for
required checks, and without any it may refuse automatic merging. A pull request
that can't merge by itself waits for you as before.

## Using it

1. In the project's chat, describe a feature and ask for it to be planned. A
   thread asks you one numbered list of questions. The list also settles the feature's
   identifier, such as `ABC-4`: its product's abbreviation and a number that is never
   used again. Next you get the whole plan, already challenged twice, with the choices
   that are left for you. Reply "sign off", or for example "sign off, but 2 is B".
2. The plan is split into units. You see the list and give one go-ahead for all
   of them.
3. Threads build the units that don't wait for anything. Each pull request has a
   section called **For you to check**. Tick what you have checked, then merge.
   A box you leave unticked is recorded as not done. Each pull request also
   corrects the documentation that it makes untrue.
4. Each merge starts the units that were waiting for it, also those of other
   features. If nothing happens after a merge, say "continue" in the project's chat,
   which finds them too. If the waiting feature is built in another of your projects,
   Claude sends a message there, and asks you the first time whether it may. If it can't,
   or the feature is a teammate's, "continue" has to be said there.
5. The feature's last pull request has a box for the list of decisions. The list
   is in the plans repository, and shows where each decision in the plan lives now.
   Merging approves the list, also if you leave the box unticked.
6. After that merge, the feature has shipped. Its plan is cut to a short record
   that links to the full plan in Git history, and you get both links. From then
   on, the code and its documentation say how the feature works.

You see the identifier in the name of the feature's folder in the plans repository, in
Tatty's app, and on the `Tatty-Unit:` line of its pull requests. You can use
it wherever you would use the feature's name.

To see how everything stands, ask in the project's chat for an overview of all
features. You get one message: first what needs you, then each unfinished feature with
what it waits for, what it clashes with and how far its units are, and last what is
finished.

To give a feature up, say in the project's chat that you want to drop it. You see
what is merged and what is open, and are asked once. What was merged stays, the
open pull requests are closed, and the plan is cut to a record too.

Ideas for later are kept in one list for each product, `Ideas.md` in its folder in
the plans repository.

If a thread meets something that the plan doesn't settle and that is
[yours to decide](skills.md#what-claude-settles-itself), it stops and asks you in that
thread. The other units carry on. It settles smaller things itself, and names them in the
pull request.

## A second approval for plans

In a team, a product can ask that someone other than the plan's owner approves a plan
before it counts. It is off until you ask for it, for each product by itself.

**To turn it on,** write in the project's chat or in one of its threads: "Turn on the
second approval for Recipe app." Turn it off in the same way. Either counts from the
next sign-off or plan change. Plans that are signed off already stay signed off, and
a plan that waits for its approval keeps waiting.

**When you sign off a plan,** Claude asks who should approve it. Give their GitHub
login, and GitHub notifies them. Without one you get a link to pass on.

**The approver** needs a GitHub account with write access to the plans repository,
and no Tatty or Claude project of their own. They:

1. Open the link, and read the plan that the description links to.
2. Open **Files changed**, then **Review changes**, and choose **Approve**. A comment
   alone doesn't count as an approval. To ask for something else, they choose
   **Request changes** and write what.
3. Leave the page open and don't merge it. Claude puts the plan into effect and
   closes the page.

Claude brings remarks to the plan's owner, who decides what changes. Each new version
needs a new approval. If nothing happens after an approval, say "continue" in the
project's chat.

[How the second approval works](skills.md#the-second-approval) says which changes
need it, and what it doesn't protect against.

## If something doesn't work

- **A thread doesn't know a `/tatty-…` skill:** the plugin is missing from your
  Claude account, or the thread is older than it. Check that `tatty` is in the list under
  **Customize > Plugins** and turned on, then start a new thread.
- **"There is no plans repository in this Claude project":** add it under **Project settings >
  Environment**. Its name has to end in `-plans`. Then start a new thread.
- **"There is more than one plans repository":** the message names them. Take all but this
  product's out of the project, and start a new thread. A second product needs a project of
  its own.
- **A thread asks whether it may save a plan:** the instructions from step 3 are
  missing, or the thread started before you saved them.
- **A sign-off can't be saved:** a check found a fault in the plan. The thread corrects it
  and saves again, and asks you only if that needs a decision.
- **No unit starts:** the breakdown has no go-ahead yet, every remaining unit waits
  for a pull request that you haven't merged or for another feature, or a
  change to the plan waits for its second approval. "Continue" tells you which.
- **A finished feature still shows as signed off:** say "continue". That finishes
  what was missed after the last merge.
