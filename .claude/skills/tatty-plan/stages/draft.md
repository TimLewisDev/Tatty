# The first questions and the draft

## 1. Look first

- Everything the engineer gave you, in full.
- The repository's own instructions (`CLAUDE.md`, `AGENTS.md`, `README.md`).
- How the parts it touches work today: the code, then its documentation. Pin
  `BASE_SHA=$(git rev-parse origin/<base>)` after one fetch, and read everything at that
  commit. State what you found, so that it can be corrected. It is never agreement.
- The project's `Ideas.md`. A line there may be where this feature comes from. Take the
  wish from it, never a fact about the code.
- Which other features are unfinished, by name: this one may need one of them.

A line of documentation that the code has made untrue becomes work for this feature.

## 2. Ask

One list. Four to six good questions beat a full sweep.

**The setup, as one question:** the project, the feature's name, the code repository and
the base branch, as you recommend them. Show the identifier too
(`save-plan.sh --next-id "<plans checkout>/<project>"`), and who owns the plan
(`<common>/owners.md`), as statements that they can correct. A project's first feature
also needs an abbreviation: two to five capital letters that no other project uses.

**What it must do:**
- who or what starts it, and what they see when it has worked;
- what happens when something it needs is missing, empty or already done, and when it
  runs twice, at the same time, or is interrupted;
- for behaviour that exists today: is it kept, changed or replaced?

**Where it stops:**
- the smallest version that is still worth having;
- what is left out, one by one. Offer "later, each in its own plan", so that wanting
  something doesn't put it in this feature;
- limits: what it must not break, platform, speed, compatibility, order of work;
- which unfinished features it needs, and what from each. It can only build on one whose
  plan is signed off.

**Whether the work is in the right place.** Always look at this, also when it seems
obvious: does it belong in this repository or app, another or a new one? Could the need
be met by dropping or simplifying something instead? Ask if there is a real choice.
Otherwise state it.

**A choice of the owner's on which most of the design rests,** if you can see it already.

Before you ask, create the draft, so that nothing is lost: the folder
`<identifier> <feature>`, the plan from `<common>/templates/tech-plan.md` with its
Status, ID, Owner, Repository and Claude Project lines and the Stages table, and the list
of questions. Save, send the message, and end the turn. If they choose another repository,
correct that line. If they choose another name, use `save-plan.sh --rename`.

## 3. Write what was agreed

- One `R` for each thing the feature does, worded so that someone could watch it and say
  yes or no. No design in it: "settings are kept between runs", not "settings are saved
  as JSON".
- The **In scope** line, then one `S` for each thing left out, with why. Note what is
  worth doing later in `<draft>/research/fi-notes.md`.
- One `C` for each limit. The base branch is always one.
- One `needs` row in **Other Features** for each feature that this one needs.

Check the answers against each other and the code. Then save, and go on without asking,
unless something contradicts or is impossible.

## 4. Choose the approach

Weigh at least two real candidates. One is the smallest change that meets the
requirements. Check each against the code at `BASE_SHA`: what it builds on, what it
conflicts with, which files and interfaces it touches, and what is unknown. Prefer the
repository's own patterns. Write the choice as a proposal of the type `Approach`, with
why the others were rejected.

If the approaches differ in something that is the owner's to decide, that is their
choice. Ask now only if the design would come out quite differently, and otherwise go on
with your recommendation.

## 5. Design it

- **Facts.** Write what the plan relies on into **Repo Facts Verified**, each with its
  `path:line`. For anything outside the repository, such as a platform or a library,
  check its current documentation and link it.
- **Choices.** Find them all, and settle or record each as
  `<common>/planning-rules.md`, "Choices", says.
- **Risks** the facts show, each with how it is handled.
- **Steps,** in the order they depend on each other, in full as the template shows. Each
  holds what its builder needs: signatures, constants, exact strings, precedents at
  `path:line`, and a **Done when** list of checks that someone can observe, each citing
  what it proves. Say which steps can run side by side. If a choice that is still the
  owner's would rewrite a step, outline that step only: title, files, and one line of
  **Done when**.
- **Outdated documentation** that you found gets a step that corrects it.
- **Affected Files** names every file of the steps. Then run
  `features.sh check "<plan folder>"`. If it prints something, read
  `<common>/other-features.md`. A clash goes into the last message.
- **Open Items.**

Save ("<Feature>: whole draft"), and go on with [`sign-off.md`](sign-off.md).
