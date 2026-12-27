# The desktop app

A small Windows app that lists your features by project, each with the status of
its plan. It reads a copy of `tatty-plans` on your PC. The
[README](../README.md#get-the-desktop-app) says how to download it.

## The parts

The code is in [`app/`](../app), a Rust workspace with four packages:

| Package | Does |
|---|---|
| [`plan-reader`](../app/plan-reader/src/lib.rs) | Finds the features in a folder, reads each status, and puts them in order |
| [`plans-folder`](../app/plans-folder/src/lib.rs) | Decides whether a folder can be used, and remembers it |
| [`github-plans`](../app/github-plans/src/lib.rs) | Will get the plans from GitHub and keep a copy. So far it can sign in to GitHub, download from it and keep the copy, each on its own, and the app doesn't use it yet |
| [`desktop`](../app/desktop) | The window, made with [Tauri](https://tauri.app). Turns what the libraries return into words, and draws it |

**The three libraries hold no window code.** Everything that can go wrong with
files is in them, so it can be tested without opening a window, also in a cloud
thread, which runs Linux. It also leaves the libraries free for another app to
use, such as one for the phone.

**The window's pages are plain HTML, CSS and JavaScript,** in
[`desktop/ui`](../app/desktop/ui), loaded as they are. There is no framework and
no Node build step, because one list doesn't need them.

**Names from the plans folder are only ever set as text,** never as HTML, so a
folder's name can't run anything in the window. The content security policy in
[`tauri.conf.json`](../app/desktop/tauri.conf.json) allows only the app's own
files, and the page can call only the three commands named in
[`capabilities/default.json`](../app/desktop/capabilities/default.json).

## Finding the plans

On the first start, the app asks for the folder that holds your copy of
`tatty-plans`. It accepts a folder when at least one feature in it has a plan
file, `<project>/<feature>/<feature> - Tech Plan.md`. Otherwise it says that there
are no plans there and keeps the folder it had. Cancelling keeps it too.

The choice is saved in `settings.json`, in the folder that Windows gives the app
for its settings. That folder is named after the app's identity,
`dev.timlewis.tatty.desktop`, so the identity must never change: the app would
forget the chosen folder. Settings that can't be read count as a first start. If
the folder is gone, or no longer holds plans, a message and the button to choose
again take the place of the list.

## The list

The app reads the plans when it opens, when you choose a folder, and when you
press **Refresh**.

- A feature is a folder inside a project's folder. Names that start with a dot are
  skipped, and a project without features isn't shown.
- Projects are listed by name.
- In a project, drafts come first, because they still need you. Then come features
  with an unknown status, and signed-off, shipped and dropped ones.
- Features with the same status are ordered by the number in their identifier.
  Those without an identifier follow, by name.
- Capitals make no difference to the order of names.

| Shown | When |
|---|---|
| `Draft · Requirements` | A draft, with the stage it has reached |
| `Signed off · 4 Mar 2025` | A signed-off plan. The date stays when the plan is changed later |
| `Shipped · 4 Mar 2025`, `Dropped · 4 Mar 2025` | The feature is finished or given up. See [the four statuses](plan-files.md#the-four-statuses) |
| `Status unknown` | The plan is missing, or its status can't be read |

A stage or date that can't be read is left out, and the rest is shown. The skills
own the format of the status line, so two tests read the status lines in the
skills' own [templates](../.claude/skills/tatty-common/templates). They fail when
the format changes and the app doesn't.

## It only reads

The app changes no plan and doesn't contact GitHub. You bring the copy on your PC
up to date yourself, for example with GitHub Desktop. The copy can be anywhere,
such as inside an Obsidian vault. Opening the app a second time brings the open
window to the front, so there is only ever one.

## Building it

[`app.yml`](../.github/workflows/app.yml) runs on every pull request and after
every merge:

- on Linux, it checks the formatting, and runs the linter and the tests of the
  libraries;
- for Android, it builds `plan-reader` and `github-plans`, the libraries that a
  phone app would share. This shows that they compile for a phone, not that they
  have run on one;
- on Windows, it runs the tests of those two libraries. Then it builds
  `Tatty.exe`, with the pages and Microsoft's C++ runtime inside it, and offers
  it as a download.

GitHub builds the app because cloud threads can't make a Windows program. No test
opens the window, so a change that can be seen has to be looked at on a Windows PC
before it is merged. The pull request's own download is there for that.

To run the tests of the three libraries yourself:

```bash
cd app && cargo test --locked
```

The app uses the stable version 2 of Tauri. Version 3 is left alone while it is a
preview, because it may still change.

## What limits the download

- It is one program file, with nothing to install and no automatic updates.
- GitHub keeps each download for 90 days, and only for people who are signed in.
- The app isn't signed, so Windows may warn before opening it the first time.
- It needs Microsoft's WebView2, which Windows 11 includes.
