# Tatty
Plan features and follow their progress with Claude projects.

Tatty looks after what has to outlast a conversation: the plans, the decisions in
them, and the order in which the work is done. Claude Projects does the rest: the
chat, running the work, and reminding you when something needs you. You decide what
gets built, and nothing is finished until you merge it, unless you let pull requests
with nothing to check merge by themselves. At any time you can ask Claude for an
overview of all features.

- [Set up a Claude project for Tatty](docs/project-setup.md): start here, with a product of
  your own or to join a team.
- [How the skills work](docs/skills.md): from an idea to merged code, and what
  you decide.
- [Plan files](docs/plan-files.md): what is in the private plans repository, and
  what each file may be used for.
- [The desktop app](docs/desktop-app.md): how it gets your plans, lists them, shows how
  far they are built, and lets you read them.
- [The phone app](docs/phone-app.md): what is different on an Android phone.

## Start with a product

Each product has a repository for its code and a private one for its plans. You need those
two, Tatty's skills in your Claude account, and a Claude project.
[The setup guide](docs/project-setup.md) goes through it, and has the text to paste. A
teammate does the same with the same two repositories. Nobody needs a copy of Tatty.

To use the skills in Claude Code on a PC too, type this there:

```text
/plugin install tatty --marketplace timlewisdev/tatty
```

## Get the desktop app

GitHub builds the Windows app after every change. To download it:

1. Sign in to GitHub.
2. Open the [newest App run on `main`](https://github.com/TimLewisDev/Tatty/actions/workflows/app.yml?query=branch%3Amain).
3. Download **Tatty.exe** from the bottom of its page, and open it. There is
   nothing to install.

GitHub keeps each download for 90 days.

The app isn't signed, so Windows may warn you the first time you open it. Choose
**More info**, then **Run anyway**. It also needs Microsoft's WebView2, which
Windows 11 includes.

Then [sign in](#sign-in-the-first-time).

## Get the phone app

Tatty also runs on Android 7 and later, on phones with a 64-bit processor, which
nearly every phone of the last years has. To install it, on the phone:

1. Open the [download page](https://github.com/TimLewisDev/Tatty/releases/tag/phone-app)
   in your browser, and tap **Tatty.apk**. You don't have to sign in for it. If the
   browser warns about this kind of file, download it anyway.
2. Open the downloaded file.
3. The first time, Android says that your browser may not install apps. Open the
   settings from that message, allow it for the browser, and go back.
4. Tap **Install**, then **Open**, and [sign in](#sign-in-the-first-time).

### Update the phone app

When a newer version is out, Tatty says so above the list:

1. Open **What's new** if you want to read what has changed, and press **Update**.
2. The first time, Android wants you to allow Tatty to install apps. Tatty opens the
   setting for it. Allow it, go back, and press **Update** again.
3. Keep Tatty open while it downloads. If Android asks whether to update, confirm it.
4. Android closes Tatty to update it, so open it again afterwards. You stay signed in.

An older Tatty that never shows such a line has to be updated by hand once: do the same as
when you installed it, and the new version is installed over the old one. That always
works, because the download page has the newest version.

### If Android blocks the app

Tatty isn't registered with Google. Google is starting to block such apps on Android 8
and later. It [says](https://developer.android.com/blog/posts/android-developer-verification-2027)
that this spreads to all countries from January 2027, over several months. You can
allow them once, which takes a day:

1. Turn on Android's developer options. On most phones, open **About phone** in the
   settings and tap **Build number** seven times.
2. In the settings, open **System**, then **Developer options**, and turn on **Allow
   apps from unverified developers**. Follow the steps on the screen. The phone
   restarts, and then you wait 24 hours.
3. After that, confirm it, and choose to allow such apps **indefinitely**. With the
   other choice, seven days, a later update of Tatty would be blocked again.
4. Open the downloaded file again, and tap **Install anyway**. If you started the update
   in Tatty, press **Update** there again instead.

The names can differ a little from phone to phone.
[Google's own instructions](https://support.google.com/android/answer/17588095) have
the current steps.

## Sign in the first time

On the PC and on the phone, Tatty asks you to sign in to GitHub:

1. Press **Sign in**, then **Copy code and open GitHub**.
2. Paste the code, and approve it.
3. Back in Tatty, press **Give access on GitHub**. Choose your plans repository, whose name
   ends in `-plans`, and each private repository where your features are built, so that
   Tatty can read its pull requests. It can then read the files there too. A public one
   needs no choice. Then press **Install**. If Tatty has access already, skip this step.
4. Add your first product: choose its plans repository and its code repository, give it a
   name, and press **Add**.

Its plans then appear. With **Switch product** you can
[add more products](docs/desktop-app.md#products), and change or remove one. The plans
are brought up to date each time you open Tatty or press **Refresh**, and on a phone
also when you come back to it. Choose a feature to open it. A signed-off one shows how
far each of its units is, and any other its plan.
