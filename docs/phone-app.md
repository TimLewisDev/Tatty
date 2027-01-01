# The phone app

Tatty for Android is the same app as the one for Windows, built a second time, so that
what is new comes to both. It has the same screens and does the same things, so
[The desktop app](desktop-app.md) describes both. This page has only what differs on a
phone. The [README](../README.md#get-the-phone-app) says how to install it.

It gets everything from GitHub. It has no link to your PC, which can be off.

It is for Android 7 and later, on phones with a 64-bit ARM processor. Nearly every
phone of the last years has one, and an app for all processors would be several times
larger. It can [update itself](#updating-it), which the app for Windows can't.

## Using it

**It gets the plans when you come back to it,** and not only when it opens or when you
press **Refresh**. It gets none when nobody is signed in, while something else is
under way, or while it waits for the code, because that wait goes on by
itself. If you had a feature open, you keep your place in it. It also
[looks for a newer version](#updating-it) of itself then, signed in or not.

**To see [another product](desktop-app.md#products),** go back to the list first, because an
open feature covers **Switch product**. Android's own Back also closes the form for a
product. Coming back to the app looks for repositories again while the form for a new
product is open, so you don't have to press **Check again**.

**Android sometimes closes an app in the background.** Tatty then starts with the list
again. If that happens while you sign in, press **Sign in** again and use the new
code.

**Android's own Back,** as a button or a swipe, does the same as **Back** in the app.
It leads from a code to the one before, closes the panel, and goes back through the
documents and the units to the list. From the list, it leaves the app.

**Held sideways,** less than 500 pixels high, the app shows what you opened alone at any
width, and the list scrolls together with the buttons above it. A tablet is higher,
so it keeps both side by side.

**The buttons that [open Claude](desktop-app.md#opening-claude-and-handing-over)** lead
to the Claude app, if it is installed and Android gives it such links. Otherwise the page
opens in the browser.

**Every button is at least 44 pixels high,** so that a thumb hits it. The page knows
that it is on a phone by the word `Android` in the browser's name for itself.

## Updating it

Tatty looks for a newer version of itself when it opens, when you come back to it and when
you press **Refresh**. If there is one, a line above the list names it. **What's new** lists
the changes since your version, the newest first, up to 30. If Tatty can't look, for
example without a connection, it says nothing about it.

**Your version stands beside the title,** such as `Version 0.1.205 · up to date`. Without
`up to date`, there is a newer version, or Tatty couldn't look for one. Tatty Trial says
`Trial version`, and compares itself with the newest trial.

**Nothing is downloaded or installed until you press Update.** Then:

1. **From Android 8 on, you have to allow Tatty to install apps,** once. Tatty opens
   Android's setting for it before it downloads anything. Android can close Tatty when you
   allow it. Press **Update** again afterwards. Android 7 asks by itself after the download.
2. **Tatty downloads the new version** and says how large it is. Keep it open meanwhile,
   because Android may stop the download of an app in the background. If a still newer
   version has come out, Tatty shows that one instead, and you press **Update** again.
3. **Tatty checks that the file arrived whole,** by the size and the SHA-256 in
   [`update.json`](#how-the-real-app-is-published). That it comes from the right person is
   for Android to check: it only accepts [the same key](#what-must-never-change).
4. **Android installs it over the old one.** From Android 12 on, it normally doesn't ask
   again. If it does ask, confirm it. If you have left Tatty, the question waits until you
   come back.

Android closes Tatty for the update, so Tatty can't say that it worked. Open it again: the
line is gone. You stay signed in, and the plans stay on the phone. If something goes wrong,
the installed version stays as it is:

| Message | What you can do |
|---|---|
| `The update was cancelled.` | Press **Update** again if you want it after all |
| `Android didn't allow the update, because Tatty isn't registered with Google.` | **How to allow it** opens [the steps](../README.md#if-android-blocks-the-app). Press **Update** again afterwards |
| `Android couldn't check the update without a connection. Try again.` | Press **Update** when you are online again |
| `… the new version isn't complete there yet. Try again in a minute` | It is just being published. Press **Update** again a little later |
| `Android couldn't install the update: …` | The reason is Android's own, such as too little space |

Tatty sends no notification while it is closed, because that would need work in the
background and one more permission. Android refuses to go back to an older version. A version without this line has to be
[updated by hand](../README.md#update-the-phone-app) once, and that way stays open. A Tatty
that somebody built by hand never looks for a newer one.

## What is kept on the phone

- **The sign-in** is encrypted with a key that the Android Keystore holds.
- **Your products and the copy of the plans** are in the app's own storage, which other apps
  can't read.
- **What Tatty knows about the pull requests** of your features is beside them: their
  state, checks, unticked boxes and links to Claude's threads, but not their descriptions
  or any code.
- **The last update that it downloaded** is in the app's cache, until the next one.

None of this is part of the phone's backup or of a move to a new phone. On a new phone, you
install Tatty and sign in again.

### If you lose the phone

Tatty can only read, and only what is public and the repositories you chose. In a private
repository that you chose for its pull requests, its sign-in can read the files too. It
has no fingerprint or PIN of its own, so the phone's lock is what protects it.

1. **End its access on GitHub.** Open
   [Authorized GitHub Apps](https://github.com/settings/apps/authorizations) and
   revoke `tatty-plans`. The phone then gets no new plans, and can't read any of the
   repositories you chose, also not those with code. This signs Tatty out on your other
   devices too.
2. **Erase the phone,** with
   [Google's service for lost devices](https://support.google.com/accounts/answer/6160491).
   What is already on the phone stays readable to anyone who can unlock it,
   and only this removes it. The phone has to be switched on and online for it.

## Tatty Trial

A pull request's download for Android, `Tatty-Trial.apk`, is a second app. It has its
own identity, `dev.timlewis.tatty.trial`, its own name and an orange icon. So it sits
beside the real app, with its own sign-in, and never changes the real one or its data.
Each trial has its own version, `0.1.` and the number of the build. The number that
Android compares, the version code, is 1 in all of them, so any trial installs over any
other.

**The newest trial is on [one page that stays the same](https://github.com/TimLewisDev/Tatty/releases/tag/trial-app),**
whichever pull request it is from. The page names the pull request, the build and the
commit. A small file beside the trial, `update.json`, has its `version`, its `size` in
bytes, its `sha256`, and the `number` and `title` of the pull request under `pull`.
Nobody has to sign in to download them. [`trial.yml`](../.github/workflows/trial.yml)
puts it there a minute or so after the checks of a pull request have ended. GitHub always
runs that workflow as it is on `main`, so no pull request can use its permission to write
before it is merged.

**An installed trial offers the newest one,** in [the same way](#updating-it) as the real app,
from whichever pull request it is. The line names that pull request by its title and number
before you press **Update**, so you see it if it isn't the one you are trying. There is no
list to choose from: for another trial, install it by hand.

Each pull request also keeps its own trial for 90 days, for people who are signed in. Use
that one if the page already has a newer trial from another pull request.

[Pictures](desktop-app.md#looking-at-the-screens) show how a change looks, so a trial is only
needed for what they can't show, and once at the end of a feature.

## How the real app is published

After a merge that changes the app, the job `phone-app` in
[`app.yml`](../.github/workflows/app.yml) puts `Tatty.apk` on
[one page that stays the same](https://github.com/TimLewisDev/Tatty/releases/tag/phone-app),
in place of the one before. Nobody has to sign in to download it. The page names the
version, the date and the commit. The job runs after every merge, but publishes nothing
if:

- nothing changed in what the app is built from. That is everything in `app/`, except
  `app/screens` and `app/desktop/src/stand_in.rs`, which only serve to look at the screens;
- the key is missing, or the app is signed with another key than the one whose
  fingerprint is in the workflow;
- `main` has a newer commit by then. That commit's own build publishes the app.

A small file beside the app,
[`update.json`](https://github.com/TimLewisDev/Tatty/releases/download/phone-app/update.json),
says which version it is and what is new in it:

| Field | Holds |
|---|---|
| `version` | The version, such as `0.1.180` |
| `size` | The size of `Tatty.apk` in bytes |
| `sha256` | Its SHA-256, in small letters |
| `count` | How many changes to the app `main` has had. If the page already has this number, nothing is published |
| `changes` | The titles of the newest 30 of them, the newest first. For a merged pull request, that is its title |

`Tatty.apk` is uploaded first. If the second upload fails, the old number stays, so the
next merge publishes again.

### The two keys

Each app has its own key:

| Secret on GitHub | Signs | Who can use it |
|---|---|---|
| `ANDROID_KEY`, in the environment `phone-app` | The real app | Only `main`, so no change can use it before it is merged |
| `ANDROID_TRIAL_KEY`, in the repository | Tatty Trial | Every pull request from this repository. One from a fork gets no key, and its trial can't be installed |

Each secret is a text of two lines: the password, and the PKCS12 file in base64. A
lost real key can't be replaced, so a copy of it is kept outside GitHub.

The build takes the key from `ANDROID_KEYSTORE`, the path of the file, and
`ANDROID_KEYSTORE_PASSWORD`. Without them it makes an unsigned file. With
`TATTY_TRIAL=true` it makes Tatty Trial.

### What must never change

Otherwise Android refuses the update, installs the app as a second one beside the old
one, or an installed Tatty can't read what is new:

- **The key of the real app.** Android installs an update only if it is signed with
  the same key as the app it replaces.
- **The identity,** `dev.timlewis.tatty`.
- **The file `app.yml` and the name in it.** The version comes from the number of the
  workflow's run, and Android refuses an app with a lower number than the one it has.
  In another file, or under another name, the number starts again at 1.
- **The addresses of `update.json` and of the app beside it, and the fields in that file,**
  for the real app and for the trial. They are what an installed Tatty goes by to find a
  newer version, also an old one. A new field can be added.

The app isn't registered with Google, because the setting that the README describes is
enough. It could be registered later, with the same key and identity. It isn't on
Google Play, which needs a paid account, an identity check and a test period.
