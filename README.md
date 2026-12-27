# Tatty
Plan features and follow their progress with Claude projects.

Tatty looks after what has to outlast a conversation: the plans, the decisions in
them, and the order in which the work is done. Claude Projects does the rest: the
chat, running the work, and reminding you when something needs you. You decide what
gets built, and nothing is finished until you merge it.

- [Set up a Claude project for Tatty](docs/project-setup.md): start here.
- [How the skills work](docs/skills.md): from an idea to merged code, and what
  you decide.
- [Plan files](docs/plan-files.md): what is in the private plans repository, and
  what each file may be used for.
- [The desktop app](docs/desktop-app.md): how it gets your plans, lists them
  and lets you read them.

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

The first time, sign in to GitHub in Tatty:

1. Press **Sign in**, then **Open GitHub**.
2. Enter the code that Tatty shows, and approve it.
3. Back in Tatty, press **Give access on GitHub**. Choose only your `tatty-plans`
   repository, and press **Install**.

Your plans then appear by themselves. They are brought up to date each time you
open Tatty or press **Refresh**. Click a feature to open its plan.
