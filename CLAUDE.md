# Tatty

Tatty is a set of skills for planning and building features in Claude Projects,
and an app for Windows and Android that shows the plans.

## In every project

Claude reads this file in every project that includes this repository, also when
the work is on another codebase. This part holds there too.

- The code says how things work today, and then the documentation beside it. If
  the two disagree, the code is right about today. Ask when it matters which of
  them was meant.
- A plan in the plans repository, `tatty-plans`, only says what should change
  next. It isn't fact until it is built, and a draft isn't agreed yet.
- A shipped or dropped plan is history. Never use it, or its full text in Git
  history, as evidence of how things work.

[`source-of-truth.md`](.claude/skills/tatty-common/source-of-truth.md) has the
full rules.

## Only for work on Tatty itself

Ignore this part when you work on another codebase.

### Build and test

The first block tests the skills, the second one the app. Run each from the top of
the repository. GitHub runs the same checks on every pull request.

```bash
bash tools/test-skills.sh
```

```bash
cd app
cargo fmt --check
cargo clippy --locked --workspace --exclude tatty-desktop --all-targets -- -D warnings
cargo test --locked --workspace --exclude tatty-desktop
```

`tatty-desktop` is the window. GitHub builds it for Windows, because a cloud
thread can't. For every pull request it also builds Tatty Trial, a second app for
Android. After a merge to `main` it publishes the real Android app on the release
`phone-app`.

### Rules

- **This repository is public, and the plans are not.** No plan text and no
  private project's name goes into code, tests, commits or pull requests.
- Keep planning codes, such as unit and task numbers, out of code and comments.
- Scripts use only bash, git, `gh` and standard tools, and have to work with
  `mawk`. The tests also need `jq`, and use made-up names.
- The app's pages are plain HTML, CSS and JavaScript, with no build step.
- A change also corrects the documentation that it makes untrue.

### Where the rest is

- [How the skills work](docs/skills.md), and [the plan files](docs/plan-files.md)
- [The desktop app](docs/desktop-app.md), and [what differs on a phone](docs/phone-app.md)
- [Setting up a project](docs/project-setup.md)
