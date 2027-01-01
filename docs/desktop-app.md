# The desktop app

A small Windows app that lists your features by product, each with the status of
its plan and how far its build is. Opening one shows each of its units, and lets you
read its documents. You sign in to GitHub, and it gets the plans from your plans
repository and the pull requests of the units by itself. Each [product](#products) is a view
of its own, and you can switch between yours. The [README](../README.md#get-the-desktop-app)
says how to download it and how to sign in the first time.

The same app also runs on Android. This page holds there too, and
[The phone app](phone-app.md) says what differs.

## The parts

The code is in [`app/`](../app), a Rust workspace with three packages:

| Package | Does |
|---|---|
| [`plan-reader`](../app/plan-reader/src/lib.rs) | Finds the features in a folder, reads each status, puts them in order, and works out how they relate. Reads a feature's documents into parts, works out where their links lead, and finds what each code such as `R12` says. Reads how a feature is split into units, and which unit a pull request names, and works out where each unit stands. Finds the links to Claude in both |
| [`github-plans`](../app/github-plans/src/lib.rs) | Signs in to GitHub, gets the plans and the pull requests from there, and keeps a copy that survives a failed update. Also finds and downloads a newer version of the app |
| [`desktop`](../app/desktop) | The window, made with [Tauri](https://tauri.app). Turns what the libraries return into words, and draws it. The same package also builds for Android |

**The two libraries hold no window code.** Everything that can go wrong with
files or with GitHub is in them, so it can be tested without opening a window,
also in a cloud thread, which runs Linux.

**The window's code is only built for Windows and Android,**
[`window.rs`](../app/desktop/src/window.rs). Elsewhere,
[`stand_in.rs`](../app/desktop/src/stand_in.rs) takes its place, so that
[the screens can be looked at](#looking-at-the-screens) without a window. A new command
goes into both.

**`github-plans` has two interfaces for the apps.** `Plans`, in
[`plans.rs`](../app/github-plans/src/plans.rs), is for the plans and the pull
requests. `NewVersions`, in
[`new_version.rs`](../app/github-plans/src/new_version.rs), finds a newer version of
the Android app on its public release page, downloads it and checks that it arrived
whole. It needs no sign-in. In the window,
[`new_version.rs`](../app/desktop/src/new_version.rs) turns what it finds into words. Behind them,
[`github.rs`](../app/github-plans/src/github.rs) makes every request to GitHub,
[`pulls.rs`](../app/github-plans/src/pulls.rs) puts together what is known about the
pull requests, and [`copy.rs`](../app/github-plans/src/copy.rs) keeps the copy on the
device.

**The app keeps the sign-in, not the library,** because each system has its own
protected place for it. An app gives the library a `SignInStore`. The ones for
Windows and for Android are in
[`sign_in_store.rs`](../app/desktop/src/sign_in_store.rs).

**Windows and Android share one package,** `desktop`, with the same pages and
commands. Its code is a library, [`lib.rs`](../app/desktop/src/lib.rs), because
Android loads an app as one. On Windows, a small program,
[`main.rs`](../app/desktop/src/main.rs), starts it. These parts differ by system:

- the store for the sign-in;
- the word in the messages, which is `PC` or `phone`;
- the guard against a second open Tatty, which only Windows needs;
- [updating the app from itself](phone-app.md#updating-it), which only Android has;
- the identity, `dev.timlewis.tatty.desktop` on Windows and `dev.timlewis.tatty`
  on Android. The one for Android is in
  [`tauri.android.conf.json`](../app/desktop/tauri.android.conf.json).

**What only Android needs is in [`gen/android`](../app/desktop/gen/android),** the
project that Tauri generated, with our changes to it:

- [the manifest](../app/desktop/gen/android/app/src/main/AndroidManifest.xml) and
  the rules it names keep the sign-in and the copy of the plans out of the phone's
  backups and out of a move to a new phone;
- [the activity](../app/desktop/gen/android/app/src/main/java/dev/timlewis/tatty/MainActivity.kt)
  pads the pages, so that nothing is behind the system bars, the camera or the keyboard;
- [`InstallPlugin`](../app/desktop/gen/android/app/src/main/java/dev/timlewis/tatty/InstallPlugin.kt)
  hands an update to Android's `PackageInstaller`, which says why it refuses one. It is
  called from `window.rs`, as a plugin of Tauri;
- the icon is the face from `icon.ico`, drawn as a vector.

**The window's pages are plain HTML, CSS and JavaScript,** in
[`desktop/ui`](../app/desktop/ui), loaded as they are. There is no framework and
no Node build step, because a list and a reader don't need them.
[`app.js`](../app/desktop/ui/app.js) has the list, the sign-in and the line about a newer
version, and
[`reader.js`](../app/desktop/ui/reader.js) draws an opened feature: its units and its
documents. A document reaches
the page as parts, such as a heading or a table, and never as Markdown.

**Names and texts from the plans are only ever set as text,** never as HTML, so
nothing in a document can run in the window. The content security policy in
[`tauri.conf.json`](../app/desktop/tauri.conf.json) allows only the app's own files,
and the page can call only the commands named in
[`capabilities/default.json`](../app/desktop/capabilities/default.json). To open one
of GitHub's pages in the browser, it only names the page or the repository. For a
link in a document, the pull request of a unit or a page of Claude it gives the address,
and the app opens it only if it is an `https` one.

## Signing in

**Sign in** shows a short code. **Copy code and open GitHub** copies it and opens the
page on GitHub where you paste it and approve the sign-in. If the code can't be
copied, the page still opens, and you type the code. It stays in the app all the
while. The app keeps checking for your approval for 15 minutes, which is how long a
code lasts. **Cancel** stops it, and an approval that arrives later
is thrown away.

**Then you give Tatty access.** Signing in says who you are. Which repositories
Tatty may read is a separate choice on GitHub, and a plans repository is the only one it
needs for the plans. **Its name has to end in `-plans`,** such as `recipe-app-plans`.
Capitals make no difference. After signing in, the app shows the form for
[your first product](#products). Until Tatty can see such a repository, the form offers
the page for it, and checks every 10 seconds for 15 minutes. You stay signed in
after that, and **Check again** looks once more.

**To follow the build, Tatty also reads the pull requests** of the repositories where
your features are built:

- A public one needs no choice.
- A private one has to be chosen on GitHub too. Tatty can then read everything that
  its [permissions](#tattys-registration-on-github) cover there, so also the files.

If one can't be read yet, a line at the top of the list says why, with a button that
opens the right page on GitHub.

**Tatty can only read,** and only what is public and the repositories you chose. That
is set in its registration on GitHub.

**The sign-in is kept in the Windows Credential Manager,** never in an ordinary
file. It stays on that PC: without that setting, Windows may copy it to your other
PCs in a company network. A phone
[keeps it in its own way](phone-app.md#what-is-kept-on-the-phone).

**The app renews the sign-in by itself.** GitHub's key lasts eight hours and comes
with a second one, which gets the next pair and works once. A stolen key is
therefore soon useless. If a new pair is lost on the way, you have to sign in
again.

**On Windows, the app trusts the certificates that Windows trusts.** Some antivirus
programs and company networks inspect connections with a certificate that they add
there, and the app couldn't reach GitHub otherwise. Elsewhere the library uses the
list that comes with its web library, because Android's own list needs setup in the
phone app.

**Sign out** deletes the sign-in, the copy of the plans, what is kept about the pull
requests and your products from the device. It doesn't end the sign-in on
GitHub, because that needs a secret, and a program that anyone can download can't
keep one. The app offers the page on GitHub where you can end it yourself. When a
different account signs in, everything of the one before is deleted first. If GitHub ends
the sign-in by itself, your products and their plans stay.

## Products

**A product is what you build:** a name, the repository with its plans and the one with its
code. You add each one yourself, and the app lists no others, also if Tatty may read more
repositories. It shows one product at a time, with its name as the title and both
repositories below. The plans of two products are never shown together.

**To add one,** press **Switch product**, then **Add product**. The first time, the form is
there by itself after you sign in.

- **Plans repository:** one that Tatty may read, whose name ends in `-plans` and that
  belongs to none of your products yet.
- **Code repository:** one that Tatty may read, or **Another one…**, which you type as
  `owner/name`. A public one needs no access.
- **Name:** whatever you like, but each name only once.

The app fills in the name, and the code repository if Tatty may read one that fits, such as
`acme/recipe-app` for `acme/recipe-app-plans`. You can change both. If a repository is
missing, **Give access on GitHub** opens the page where you choose it, and **Check again**
looks once more. A product is only added once Tatty can read its code repository and has its
plans. Otherwise the form says why, and stays as you filled it in.

**To change to another one,** press **Switch product** and choose it. You stay signed in, and
the app remembers the choice. An open feature is closed. The new plans are downloaded first,
and only then take the place of the ones before. If that fails, for example without a
connection, a message says so and the earlier product stays. The app never changes the
product by itself.

**To rename one or link another code repository,** show it, press **Switch product** and then
**Edit**. Its plans repository stays the same: for another one, add another product.
**Remove from Tatty** in the same form takes the product off this device, with its plans and
progress. Nothing changes on GitHub.

Your products are kept on each device, in `products.json` beside the copy of the plans. So
you add them on the PC and on the phone.

| Message | What it means |
|---|---|
| `No code repository is linked yet.` | You used the app before there were products, and the plans you had are now one. **Edit** lets you link its code |
| `A plan names acme/demo, which isn't this product's code repository.` | The plan is shown with its progress all the same. If the product has the wrong code repository, change it with **Edit** |

## Getting the plans

When it opens, the app lists the plans it got last, and then gets the current ones.
**Refresh** gets them again.

The version of the app stands beside the title, such as `Version 0.1.205`. The last part
is the number of the build on GitHub, and an app that somebody built by hand has `0`. Only a
phone [also says whether it is the newest](phone-app.md#updating-it).

On a PC, the app doesn't get the plans by itself while it is open. On a phone,
[coming back to it](phone-app.md#using-it) gets them too.

How it gets them:

- It asks GitHub for the newest commit on `main`, and downloads the plans only if
  that isn't the one it has. It then gets all of them, as one archive, because
  they are small and a built-in Git would be a lot for an app that only reads.
- "Last updated" is when the app last asked with success, also when nothing had
  changed.
- The copy is in `%LOCALAPPDATA%\dev.timlewis.tatty.desktop\plans`. That folder is
  named after the app's identity, and so is the entry in the Credential Manager.
  The identity must therefore never change: everybody would have to sign in again.
- A new version is unpacked beside the old one and takes its place only when it is
  whole. An update that fails or is interrupted leaves the plans as they were.
- Names that start with a dot are left out, because the app never shows them.
- A file whose name Windows can't store is left out too, and a message names it.

### When something goes wrong

The last plans stay in the list, with their time and a message:

| What happened | What you can do |
|---|---|
| GitHub can't be reached, or hasn't answered for 30 seconds | **Refresh** when you are online again |
| GitHub has ended the sign-in | **Sign in** again |
| Tatty can't read the plans repository any more | **Give access on GitHub** opens the page for it. Press **Refresh** afterwards. Until then, the message comes back at each update, and **Switch product** works as before |

If no feature in the repository has a plan file,
`<product>/<feature>/<feature> - Tech Plan.md`, the app says that there are no plans
yet.

## Getting the pull requests

Each time the app has got the plans, it gets the pull requests of the repositories
where features are built, and of the product's code repository. The new plans are shown
first, and everything works meanwhile. **Refresh** starts over, and signing out ends it.
The app keeps the result, and [the list](#the-list) shows how far each feature is built.
An open feature shows it [for each unit](#the-units-of-a-feature).

Which other repositories it asks for is in the plans: those of the signed-off features that
are split into units, and of the features that an unfinished one waits for.

How it gets them:

- It first asks GitHub whether the list of pull requests has changed, and downloads
  nothing of it if not. Otherwise it reads the last changed ones, ten at a time, until
  it reaches what it has. Only the first time does it read the whole list.
- It asks for the checks of each open pull request every time, because they change
  without the list. For one that is no draft, it also asks whether it conflicts with
  its base branch. Pull requests from forks are left out of this.
- It keeps only pull requests that name a unit, in one file beside the copy of the
  plans, `progress.json`. The file has their state, checks, conflicts, unticked boxes and
  the link to the thread that builds the unit, but not their descriptions.
- A repository that can't be read keeps what was got before, and the others are brought
  up to date all the same.

| Message | What you can do |
|---|---|
| `Tatty can't read acme/demo yet. Choose it on GitHub.` | The repository is private, or it isn't there. **Choose it on GitHub** opens the page where you add it |
| `Tatty needs new permissions to read acme/demo. Approve them on GitHub.` | Tatty was installed before it asked for these permissions. **Approve on GitHub** opens the page for it |

On a PC, press **Refresh** afterwards. Any other reason, such as a lost connection, is
shown in the list only at a feature whose pull requests the app has never got. Where it
has some, the line in the list says from when they are, and the opened feature also says
why the last update failed.

## Tatty's registration on GitHub

Tatty is registered as a [GitHub App](https://docs.github.com/en/apps/creating-github-apps/about-creating-github-apps/about-creating-github-apps),
[`tatty-plans`](https://github.com/apps/tatty-plans). Anybody can give it access to
their own repositories, and each person sees only what they can read already. Two of
its details are in [`lib.rs`](../app/github-plans/src/lib.rs), and both are public:
the client ID, and the short name at the end of its link. There is no secret.

With your own copy of Tatty, you can
[register your own](https://github.com/settings/apps/new) and put its two details
there. It needs:

- **Enable Device Flow** on, and the webhook off;
- expiring user authorization tokens on, because the app renews them;
- **Contents**, **Pull requests**, **Checks** and **Commit statuses** under the
  repository permissions as **Read-only**, and nothing else;
- **Any account**, if other people should be able to use it.

When a permission is added later, each account that installed Tatty has to approve it
once on GitHub. Until then, everything that needs only the older ones keeps working,
such as signing in and getting the plans.

## The list

- A feature is a folder inside a product's folder. Names that start with a dot are
  skipped, and so is a folder `Design` without a plan, which is for design documents. A
  product without features isn't shown.
- Those folders are listed by name. A plans repository usually has only one.
- In each folder, drafts come first, because they still need you. Then come features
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

**A line under each signed-off feature says how far its build is,** such as
`3 of 8 units merged · 1 ready to start · 2 wait for you`. It has these parts, as far as
they apply:

| Shown | When |
|---|---|
| `3 of 8 units merged` | Always, if the app knows the progress |
| `1 ready to start` | Units that can start now |
| `2 wait for you` | Finished pull requests that you can merge. One that needs a fix, or that merges by itself, isn't counted. One where GitHub is still working out whether it conflicts is |
| `Waits for the go-ahead` | Nobody has approved the build yet |
| `Waits for approval` | A change to the plan [waits for a second approval](skills.md#the-second-approval) |
| `as of 3/14/2025, 9:26:53 AM` | The app hasn't read the pull requests again since it was opened, or the last try failed |
| `needs access to acme/demo` | The same, because Tatty may not read that repository. The line at the top of the list has the button that helps |

One of these stands there instead if there is no progress to show:

| Shown | When |
|---|---|
| `Not split into units yet` | The feature has no breakdown |
| `Progress not known yet` | The app hasn't read the pull requests yet |
| `Tatty needs access to acme/demo to show the progress` | Tatty may not read that repository, and never could |
| `Progress can't be read: …` | The breakdown can't be read, or the pull requests couldn't be got and the app has none from before. The reason follows |

[How the states are worked out](skills.md#why-progress-is-read-from-pull-requests) is the
same for the app and for Claude.

**More lines say what a feature waits for and clashes with.** Two features clash
when both change the same file. Only drafts and signed-off features have such lines:

| Shown | When |
|---|---|
| `Waits for ABC-2 Big map` | This feature needs the other one |
| `Waits for ABC-2 Big map, which was dropped` | The same, but the other one was given up |
| `Waits for ABC-2, which isn't in your plans` | It waits for a feature that the app can't find |
| `Waits for ABC-2 Big map, same files` | The two clash, and this one waits |
| `Goes before ABC-5 Small map, same files` | The two clash, and the other one waits |
| `Clashes with ABC-2 Big map, both go ahead` | The two clash, and neither waits |
| `Clashes with ABC-2 Big map, not decided yet` | The two clash, and nobody has decided who goes first |

- The lines come from the table [Other Features](plan-files.md#links-to-other-features)
  in the plans. The app shows what the plans say and compares nothing itself, so a
  clash that no planning thread has looked at yet isn't shown.
- A clash is shown under both features, also when only one of the two plans names it.
- **A wait disappears once it is over,** together with the `Goes before` line under the
  other feature. It is over when each unit that waits for the other feature is merged, or
  has nothing left to wait for there. If no unit names the other feature, all units of
  that one have to be merged. While the app doesn't know the other one's progress, the
  wait stays.
- Every line disappears once the other feature has shipped.
- A row of the table that can't be read is left out. The feature is still listed.

The skills own the format of this table too, and a test reads the one in their
template for plans.

## Opening and reading

**Click a feature to open it.** A signed-off one starts with **Progress**, which shows
[its units](#the-units-of-a-feature), because that is what changes once a plan is signed
off. Any other starts with its plan. Above the text is a button for each document. A
document is any file directly in the feature's folder that ends in `.md`, so one of a
new kind appears by itself.

**What you open sits beside the list** when the window is at least 760 pixels wide.
In a narrower one, it takes the place of the list until you go back. A table or a
block of code that is too wide scrolls sideways by itself.

A phone [held sideways](phone-app.md#using-it) shows what you opened alone at any width.

**Back** leads to the document or the units and the place where you were before, and from
what the feature opened with to the list. **Sections** shows the headings of the document. Choose one
to jump to it.

**Click a code, such as `R12`, to see what it says.** A panel shows it, with the
document it comes from. For a code that stands for a whole section, that is the
section's title. **Go to it** opens the place where it is written. You can click the
codes in the panel too. **Back** then leads to the code before, while **Close** and
Escape close the panel at once. A code always means the one of the feature you are
reading, also where the text is about another feature. One that nothing in the
feature's documents explains is plain text.

**Links lead to three kinds of places:**

- One to a document of the same feature opens it in the app, at the section that the
  link names.
- One to an `https` address opens in your browser, also when the address is just
  written in the text.
- Anything else isn't opened, and a message says so. That includes the ideas list,
  documents of other features, and addresses that aren't `https`.

**Reading doesn't wait for GitHub.** It uses the copy on your PC, so it works
without a connection and while an update is under way. Signing out and
[switching to another product](#products) close what is open. The app opens with the
list each time, and doesn't remember what you read last.

**You keep your place when the plans are refreshed** or the progress arrives, also in a
document that has changed, and when you go back to one. The app remembers the heading, the item or the
table row at the top of the page. If that item or row is gone, it shows the heading
above it, and if that is gone too, the start of the document.

| Message | What it means |
|---|---|
| `Tatty can't read this document` | The file is damaged or isn't text. The other documents still open |
| `There is nothing to read here yet.` | The feature's folder has no documents |
| `… isn't in your plans any more.` | The feature was removed or renamed, so the app went back to the list |
| `… isn't there any more.` | The same for one document of a feature |
| `Tatty can't show this.` | The link leads to something that isn't one of this feature's documents |
| `Tatty couldn't open your browser` | Windows couldn't open the link. The reason is in the message |
| `Tatty can't read its copy of the plans` | The folder on your PC can't be read. **Refresh** tries again |

### The units of a feature

**Progress** shows every unit in the order of the breakdown. The line above them is the
one from [the list](#the-list). If the last update failed and older progress is shown,
`The last update failed: …` says why. If access is missing, the button that helps is
there too. A feature without progress to show has only this.

Each unit has its name and one of these states:

| Shown | When |
|---|---|
| `Waiting` | It can't start yet, or a change to the plan that waits for approval holds it |
| `Ready to start` | Nothing holds it, and nobody has started it |
| `Being built` | Its pull request is a draft |
| `Being built from an older version of the plan` | The plan has changed for this unit since its pull request was opened, and the pull request hasn't caught up |
| `Needs a fix` | Its pull request is finished, but a check failed or it conflicts with its base branch |
| `Waits for you to merge` | Its pull request is finished |
| `Merges by itself once its checks pass` | The same, with GitHub's automatic merging turned on |
| `Merged` | It is done |

Below that are the lines that apply:

| Shown | For |
|---|---|
| `Waits for …` | A waiting unit. It names units, other features, `the go-ahead` and `the approval of a change to the plan`. A unit of another feature stands in brackets after that feature |
| `Checks passed`, `Checks are running`, `No checks`, `Failed: …` | A unit with an open pull request. The failed checks are named, and one that was cancelled or ran out of time counts as failed |
| `Conflicts with the base branch`, `GitHub is still working out whether it conflicts` | A unit with a finished pull request |
| `For you to check:` | A unit that waits for you to merge, with each box in its pull request that isn't ticked yet |

**Click a unit's name** to open its section in the breakdown. **Open pull request** opens
its page on GitHub in your browser. You tick the boxes and merge there, because Tatty
only reads. **Open thread** opens
[the thread that builds the unit](#opening-claude-and-handing-over).

### Opening Claude and handing over

Buttons lead from an open feature to where Claude works on it. They open pages in your
browser:

| Button | Opens | Where it is |
|---|---|---|
| **Open project** | The Claude Project that the feature belongs to | At the top of what the feature opens with |
| **Open planning thread** | The thread that plans it, for example to answer its questions | Beside **Open project** |
| **Hand over** | [A message](#the-message-that-hands-a-feature-over) that lets a Claude Project carry on with the feature, and then the project | In the same row |
| **Open thread** | The thread that builds the unit, or built it | At the unit, beside **Open pull request** |

- The links to the project and to the planning thread come from
  [the line in the plan](plan-files.md#the-claude-project) that names its Claude Project. Only drafts and signed-off features have these buttons and
  **Hand over**.
- A unit's link is the first one to a thread in the description of its pull request. Claude
  Projects puts it there.
- **Without a link, its button is missing,** and everything else works as before. That is so
  for a feature whose plan has no such line, and for a unit without a pull request. A link in
  another form than Claude's own counts as missing too.
- **Only the person whose project it is can open the page.** Tatty shows the buttons at other
  people's features too, because it doesn't know whose they are.
- If the browser can't be opened, a message says so.

#### The message that hands a feature over

**Hand over** shows the message, and nothing is copied yet. **Copy and open** then copies it
and opens the project. Paste it into the project's chat and send it. Tatty can't do that
part, because Claude documents no link that fills in the message for a project.

The message fits how far the feature is:

| Handed to | When | Message |
|---|---|---|
| Its own project | A draft | `Carry on planning this feature: /tatty-plan ABC-4` |
| Its own project | Signed off, and not split into units or without a go-ahead | `Split this feature into units, or ask me for the go-ahead: /tatty-breakdown ABC-4` |
| Its own project | Signed off otherwise, also if the progress isn't known | `Continue: /tatty-build ABC-4` |
| Another project | Any of these | `Move this feature here from my project "Recipe app", and carry on with it: /tatty-plan ABC-4, move it here` |

A feature without an identifier is named as `<product>/<feature>`.

**You can choose another project** to
[move the feature there](project-setup.md#one-project-or-several). Tatty offers the projects
that the drafts and signed-off plans of the same owner name, because it can't look up your
projects. The feature's own comes first and is chosen, and the others follow by name. For
one that isn't offered, write to it yourself, as described there.

**Sometimes only its own project is offered,** and the dialog says why:

| Shown | When |
|---|---|
| `It can move to another project once the approval is through.` | A version of the plan waits for its second approval, which moving would undo |
| `It can move to another project once no unit is being built or waits to be merged.` | A unit has an open pull request. Its thread's questions would no longer reach the thread that plans the feature |
| `It can move to another project once Tatty knows how far its units are.` | The progress isn't known or can't be read |

If the message can't be copied, Tatty says so and doesn't open the project. The message stays
there, so that you can select it and copy it yourself.

## It only reads

The app changes no plan, on GitHub or on your PC. A copy
of the plans repository that you keep yourself is neither read nor changed. Opening the app
a second time brings the open window to the front, so there is only ever one.

## Building it

[`app.yml`](../.github/workflows/app.yml) runs on every pull request and after
every merge:

- on Linux, it checks the formatting, and runs the linter and the tests;
- for Android, on a pull request, it builds [Tatty Trial](phone-app.md#tatty-trial) and
  offers it as a download. [`trial.yml`](../.github/workflows/trial.yml) then puts it on
  the page for the newest trial;
- for Android, after a merge, it builds the real app, and
  [publishes it](phone-app.md#how-the-real-app-is-published) if something in it changed;
- on Windows, it runs the tests of the libraries. Then it builds `Tatty.exe`, with
  the pages and Microsoft's C++ runtime inside it, and offers it as a download.

GitHub builds the app because cloud threads can't make a Windows program. No test
opens the window or the app on a phone. The pull request's own downloads are there for
what only those can show.

### Looking at the screens

The screens are web pages, so Claude can open them in a browser in a cloud thread:

```bash
node app/screens/walk.js <folder for the pictures>
```

[`walk.js`](../app/screens/walk.js) builds the app without its window, and goes through its
screens at the size of a PC and of a phone, from signing in to signing out. It takes a
picture of each. It fails if a step doesn't lead where it should, if the page reports an
error, or if something is cut off or too small for a thumb. A change that can be seen adds
its own step there, and what it needs to the made-up [plans](../app/screens/plans) or
pull requests.

The app's own code answers the pages, so the words are the real ones. Only two things are
replaced: GitHub, by [`github.js`](../app/screens/github.js), and what Android answers to an
update, by [`stand_in.rs`](../app/desktop/src/stand_in.rs). It needs Linux, Node and Playwright,
which cloud threads have.

To show the pictures in a pull request, run this in the place of the last push. It pushes
the branch too, and prints what to paste:

```bash
bash app/screens/upload.sh <picture.png>...
```

**What the pictures can't show:** the window or the phone itself, such as its Back button, the
space around the camera, opening the browser, keeping the sign-in and installing an
update, and what the real GitHub answers. The font is another one than on Windows, and the messages say `PC` on the
phone too.

### Building it yourself

To run the tests of the libraries:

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
