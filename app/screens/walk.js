// Goes through Tatty's screens at the size of a PC and of a phone, and takes a picture
// of each. Fails if a step doesn't lead where it should, or if something is cut off.
//
//   node app/screens/walk.js <folder for the pictures>
//
// Add a step for each screen that a change adds.

const assert = require("node:assert/strict");
const fs = require("node:fs");
const { build, startTatty, DEVICES } = require("./tatty.js");

/** Goes through an update of the app, from the list. */
async function walkUpdate({ page, github, opened, picture }) {
  const button = (name) => page.getByRole("button", { name, exact: true });
  const section = page.locator("#new-version");
  const says = (text) => section.getByText(text, { exact: true }).waitFor();
  const inView = async (place) => {
    const { y, height } = await place.boundingBox();
    assert.ok(y + height <= page.viewportSize().height, "The features are out of view");
  };

  assert.ok(await section.isHidden());
  github.build = 180;
  await button("Refresh").click();
  await says("Tatty 0.1.180 is ready.");
  await page.locator("#version").getByText("Version 0.1.1", { exact: true }).waitFor();
  await picture("new-version");
  const summary = section.locator("summary");
  assert.ok((await summary.boundingBox()).height >= 44);
  await summary.click();
  assert.equal(await section.locator("li").count(), 30);
  await section.getByText("Made-up change 180 of the garden").waitFor();
  await inView(page.locator("#projects button span").first());
  await picture("whats-new");
  await summary.click();

  // A failed look leaves the line, and its button still works.
  github.offline = true;
  const { looks } = github;
  await button("Refresh").click();
  await page.locator("#message").getByText("Tatty can't reach GitHub.").waitFor();
  await button("Update").click();
  await says("Tatty can't reach GitHub.");
  await says("Tatty 0.1.180 is ready.");
  assert.ok(github.looks >= looks + 2);
  github.offline = false;

  github.build = 181;
  await button("Update").click();
  await says("A newer version has come out. Press Update to get it.");
  await says("Tatty 0.1.181 is ready.");
  assert.equal(github.downloads, 0);
  await picture("still-newer");

  github.broken = true;
  await button("Update").click();
  await section.getByText("the new version isn't complete there yet").waitFor();
  github.broken = false;

  let release;
  github.held = new Promise((resolve) => (release = resolve));
  await button("Update").click();
  await says("Downloading 1 MB. Keep Tatty open…");
  assert.ok(await button("Update").isDisabled());
  await picture("downloading");
  release();
  await says("The update was cancelled.");
  await picture("cancelled");
  // The same version keeps its message.
  const before = github.looks;
  await button("Refresh").click();
  await until(() => github.looks > before);
  await button("Update").click();
  await says("Android couldn't check the update without a connection. Try again.");
  await button("Update").click();
  await says("Android couldn't install the update: There is no room for it.");
  await button("Update").click();
  await says("Android didn't allow the update, because Tatty isn't registered with Google.");
  await inView(page.locator("#projects button span").first());
  await picture("blocked");
  const pages = opened.length;
  await button("How to allow it").click();
  await until(() => opened.length > pages);
  const help = "https://github.com/TimLewisDev/Tatty#if-android-blocks-the-app";
  assert.equal(opened[pages], help);

  // As if it were the installed one.
  github.build = 1;
  await button("Refresh").click();
  await section.waitFor({ state: "hidden" });
}

/** Opens the pages of Claude, from the open units of GDN-1. */
async function walkClaude({ page, github, opened, picture }, device) {
  const button = (name) => page.getByRole("button", { name, exact: true });
  const claude = "https://claude.ai/code/project";
  const leadsTo = async (place, address) => {
    const pages = opened.length;
    await place.click();
    await until(() => opened.length > pages);
    assert.equal(opened.at(-1), address);
  };
  const unit = (id) => page.locator(`#page .units > li[data-place="${id}"]`);
  const thread = (id) => unit(id).getByRole("button", { name: "Open thread", exact: true });

  await leadsTo(button("Open project"), `${claude}/chan_garden`);
  await leadsTo(button("Open planning thread"), `${claude}/chan_garden?thread=cmsg_seeds`);
  // Merged, and still being built.
  await leadsTo(thread("WU1"), `${claude}/chan_garden?thread=cmsg_wu1`);
  await leadsTo(thread("WU4"), `${claude}/chan_garden?thread=cmsg_wu4`);
  // Its pull request links no thread.
  await unit("WU3").getByRole("button", { name: "Open pull request", exact: true }).waitFor();
  assert.equal(await thread("WU3").count(), 0);

  // The browser can't be opened, once.
  const pages = opened.length;
  await page.evaluate(() => {
    const { askTatty } = window;
    window.askTatty = async (command, given) => {
      if (command !== "open_link") return askTatty(command, given);
      window.askTatty = askTatty;
      return { problem: "Tatty couldn't open your browser: made up." };
    };
  });
  await button("Open project").click();
  const problem = page.locator("#reader-message").getByText("Tatty couldn't open your browser: made up.");
  await problem.waitFor();
  assert.equal(opened.length, pages);
  await picture("not-opened");

  // The feature moves to another project while it is open.
  github.moved = true;
  if (device === "phone") {
    await comeBack(page);
  } else {
    await button("Refresh").click();
  }
  for (let tries = 0; opened.at(-1) !== `${claude}/chan_shed`; tries++) {
    assert.ok(tries < 50, "The buttons still lead to the old project");
    await page.waitForTimeout(100);
    await button("Open project").click();
  }
  await leadsTo(button("Open planning thread"), `${claude}/chan_shed?thread=cmsg_seeds`);
}

/** Changes to another product's plans and back, from the list. */
async function walkSwitch({ page, github, opened, picture }, device) {
  const button = (name) => page.getByRole("button", { name, exact: true });
  const says = (text) => page.locator("#message").getByText(text, { exact: true }).waitFor();
  const project = (name) => page.locator("#projects").getByRole("heading", { name, exact: true });
  const shows = (name) => page.locator("#plans-name").getByText(name, { exact: true }).waitFor();
  const [ours, other] = github.plans;

  await shows(ours);
  await button("Switch plans").click();
  await says("Choose the plans to show.");
  assert.equal(await button(ours).count(), 0);
  await picture("switch");
  await button("Cancel").click();
  await button(other).waitFor({ state: "detached" });
  await project("Garden").waitFor();

  await button("Switch plans").click();
  await button(other).click();
  await shows(other);
  await project("Boat").waitFor();
  assert.equal(await project("Garden").count(), 0);
  await picture("switched");
  await button("Switch plans").click();
  await button(ours).click();
  await shows(ours);
  await project("Garden").waitFor();

  // Without a connection, when looking for others and when changing.
  github.offline = true;
  await button("Switch plans").click();
  await says("Tatty can't reach GitHub.");
  await project("Garden").waitFor();
  github.offline = false;
  await button("Switch plans").click();
  await button(other).waitFor();
  github.offline = true;
  await button(other).click();
  await says(`Tatty couldn't change to ${other}. Tatty can't reach GitHub.`);
  await shows(ours);
  await project("Garden").waitFor();
  await picture("switch-failed");
  github.offline = false;

  // With a feature open. On a phone it covers the buttons, so it is opened while the
  // change is under way.
  const feature = page.locator("#projects button").first();
  const reading = () => page.evaluate(() => document.body.classList.contains("reading"));
  await button("Switch plans").click();
  if (device === "phone") {
    let release;
    github.plansHeld = new Promise((resolve) => (release = resolve));
    await button(other).click();
    await feature.click();
    await page.locator("#page > *").first().waitFor();
    release();
    github.plansHeld = null;
  } else {
    await button(other).waitFor();
    await feature.click();
    await page.locator("#page > *").first().waitFor();
    await picture("switch-beside-feature");
    await button(other).click();
  }
  await shows(other);
  await project("Boat").waitFor();
  assert.equal(await reading(), false);
  assert.equal(await page.locator("#page > *").count(), 0);
  await button("Switch plans").click();
  await button(ours).click();
  await shows(ours);

  // There is no other one.
  github.plans = [ours];
  await button("Switch plans").click();
  await says("Tatty can't see any other plans. Give it access on GitHub.");
  await picture("no-others");
  const pages = opened.length;
  await button("Give access on GitHub").click();
  await until(() => opened.length > pages);
  assert.ok(opened.at(-1).endsWith("/installations/new"), opened.at(-1));

  // The shown one can't be read any more. Then it is said each time, and nothing else
  // takes its place.
  const lost = `Tatty can't read ${ours} any more, so these plans may be old.`;
  const again = async (name, text) => {
    // The same words stay in place, so the answer is waited for.
    await page.evaluate(() => (document.getElementById("message").textContent = ""));
    await button(name).click();
    await says(text);
    await shows(ours);
    await project("Garden").waitFor();
    await button("Give access on GitHub").waitFor();
  };
  github.plans = [];
  const give = `${lost} Give it access again on GitHub.`;
  await again("Refresh", give);
  await again("Check again", give);
  await again("Check again", give);
  await picture("lost");
  github.plans = [other];
  const choose = `${lost} Choose other plans, or give it access again.`;
  await again("Check again", choose);
  await again("Refresh", choose);
  await button(other).waitFor();
  await picture("lost-with-others");
  github.plans = [ours, other];
  await button("Refresh").click();
  await button(other).waitFor({ state: "detached" });
  await shows(ours);
  assert.equal(await page.locator("#message").textContent(), "");
}

/** What Tatty does when the person comes back to it on a phone. */
function comeBack(page) {
  return page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
}

/** Looks at handing over GDN-1, which has units that are being built. */
async function walkStaying({ page, picture }) {
  const button = (name) => page.getByRole("button", { name, exact: true });
  const dialog = page.locator("#hand-over");
  await button("Hand over").click();
  await dialog.getByText("Garden", { exact: true }).waitFor();
  const reason = "It can move to another project once no unit is being built or waits to be merged.";
  await dialog.getByText(reason, { exact: true }).waitFor();
  assert.equal(await dialog.getByRole("radio").count(), 0);
  assert.equal(await page.locator("#hand-over-text").textContent(), "Continue: /tatty-build GDN-1");
  await picture("hand-over-stays");
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await dialog.waitFor({ state: "hidden" });
}

/** Hands GDN-3 over, to its own project and to that of GDN-1. */
async function walkHandOver({ page, github, opened, picture }, device) {
  const button = (name) => page.getByRole("button", { name, exact: true });
  const claude = "https://claude.ai/code/project";
  const dialog = page.locator("#hand-over");
  const project = (name) => dialog.getByRole("radio", { name, exact: true });
  const shown = () => page.locator("#hand-over-text").textContent();
  const copied = () => page.evaluate(() => navigator.clipboard.readText());
  const own = "Carry on planning this feature: /tatty-plan GDN-3";
  const move =
    'Move this feature here from my project "Weather", and carry on with it: ' +
    "/tatty-plan GDN-3, move it here";
  const copyAndOpen = async (message, address) => {
    const pages = opened.length;
    assert.equal(await shown(), message);
    await button("Copy and open").click();
    await until(() => opened.length > pages);
    assert.equal(opened.at(-1), address);
    assert.equal(await copied(), message);
  };

  await button("Hand over").click();
  await dialog.waitFor();
  assert.ok(await project("Weather").isChecked());
  assert.equal(await dialog.getByRole("radio").count(), 2);
  assert.equal(await page.locator("#hand-over-stays").textContent(), "");
  if (device === "phone") {
    for (const choice of await dialog.locator("label").all()) {
      assert.ok((await choice.boundingBox()).height >= 44, "A project is too low for a thumb");
    }
  }
  await picture("hand-over");
  await copyAndOpen(own, `${claude}/chan_weather`);

  // Choosing only changes the message.
  const pages = opened.length;
  await dialog.getByText("Garden", { exact: true }).click();
  assert.equal(await shown(), move);
  assert.equal(await copied(), own);
  assert.equal(opened.length, pages);
  await picture("hand-over-move");
  await copyAndOpen(move, `${claude}/chan_shed`);

  // Copying fails, once.
  await page.evaluate(() => {
    navigator.clipboard.writeText = async () => {
      delete navigator.clipboard.writeText;
      throw new Error("made up");
    };
  });
  await project("Weather").click();
  const before = opened.length;
  await button("Copy and open").click();
  const failed =
    "Tatty couldn't copy the message. Select it and copy it yourself, then open the project.";
  await dialog.getByText(failed, { exact: true }).waitFor();
  assert.equal(await copied(), move);
  assert.equal(opened.length, before);
  await picture("not-copied");
  // It can be selected by hand.
  await page.locator("#hand-over-text").click({ clickCount: 3 });
  assert.equal(await page.evaluate(() => getSelection().toString().trim()), own);

  if (device === "phone") {
    // GDN-1 moves while its project is chosen here, so that one is gone.
    await project("Garden").click();
    github.moved = false;
    await comeBack(page);
    await page.locator("#hand-over input:checked + span", { hasText: "Weather" }).waitFor();
    assert.equal(await shown(), own);
    await project("Garden").click();
    await copyAndOpen(move, `${claude}/chan_garden`);
  }

  // As a phone's own Back does.
  await page.goBack();
  await dialog.waitFor({ state: "hidden" });
  await button("Hand over").waitFor();
  // Opened again, it starts with its own project.
  await button("Hand over").click();
  assert.ok(await project("Weather").isChecked());
  assert.equal(await shown(), own);
  await page.keyboard.press("Escape");
  await dialog.waitFor({ state: "hidden" });
  await button("Hand over").waitFor();
}

async function walk(tatty, device) {
  const { page, github, opened, picture } = tatty;
  const button = (name) => page.getByRole("button", { name, exact: true });
  const says = (text) => page.getByText(text).first().waitFor();
  const feature = (name) =>
    page.locator("#projects button", { has: page.locator(`span:first-child:text-is("${name}")`) });
  const heading = (name) => page.locator("#page").getByRole("heading", { name });

  const version = (text) => page.locator("#version").getByText(text, { exact: true }).waitFor();

  await says("Sign in to GitHub to see your plans.");
  // Nothing is published yet, so there is nothing to compare it with.
  await version("Version 0.1.1");
  github.build = 1;
  await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
  // Only a phone looks for a newer version.
  if (device === "phone") await version("Version 0.1.1 · up to date");
  await picture("signed-out");

  await button("Sign in").click();
  await says("WDJB-MJHT");
  await picture("code");
  await button("Copy code and open GitHub").click();
  await until(() => opened.length > 0);
  assert.deepEqual(opened, ["https://github.com/login/device"]);
  assert.equal(await page.evaluate(() => navigator.clipboard.readText()), "WDJB-MJHT");

  github.approved = true;
  await says("Tatty can't see your plans yet.");
  await picture("no-access");

  github.plans = ["acme/tatty-plans", "sam/tatty-plans"];
  await button("Check again").click();
  await says("Choose the repository that holds your plans.");
  await picture("choose");

  await button("acme/tatty-plans").click();
  await says("1 of 7 units merged · 1 ready to start · 1 waits for you");
  await says("Tatty can't read acme/kitchen yet.");
  await picture("list");
  if (device === "phone") {
    const upright = page.viewportSize();
    await page.setViewportSize({ width: upright.height, height: upright.width });
    await picture("list-sideways");
    await page.setViewportSize(upright);
  }

  await walkSwitch(tatty, device);

  await feature("GDN-1 Seed list").click();
  await says("Failed: test-app · Links");
  await says("Waits for This week's seeds come first · GDN-2 Watering plan");
  await picture("units");
  await button("Open pull request").first().click();
  await until(() => opened.at(-1) === "https://github.com/acme/garden/pull/1");
  await walkStaying(tatty);
  await walkClaude(tatty, device);
  await page.locator("#page").getByText("The list is shown").click();
  await heading("WU2 — The list is shown").waitFor();

  await button("Tech Plan").click();
  await heading("In short").waitFor();
  // Only what the feature opens with has the button.
  assert.equal(await button("Open project").count(), 0);
  await picture("plan");

  await button("Sections").click();
  await page.locator("#sections").getByText("§1. The file").waitFor();
  await picture("sections");
  await page.locator("#sections").getByText("Core Decisions").click();
  await page.locator("#sections").waitFor({ state: "hidden" });
  await picture("table");

  await page.locator("#page td .link", { hasText: "R2" }).click();
  await page.locator("#panel").getByText("which seeds to sow this week").waitFor();
  await picture("panel");
  // As a phone's own Back does.
  await page.goBack();
  await page.locator("#panel").waitFor({ state: "hidden" });

  await button("Task Breakdown").click();
  await heading("Work Units").waitFor();
  await picture("breakdown");
  await button("Back").click();
  await heading("Core Decisions").waitFor();

  while (await page.evaluate(() => document.body.classList.contains("reading"))) {
    await button("Back").click();
  }
  await feature("GDN-1 Seed list").waitFor();

  // A draft whose plan names no thread, and a feature whose plan names no project.
  await feature("GDN-3 Frost warning for every bed in the garden").click();
  const pages = opened.length;
  await button("Open project").click();
  await until(() => opened.length > pages);
  assert.equal(opened.at(-1), "https://claude.ai/code/project/chan_weather");
  assert.equal(await button("Open planning thread").count(), 0);
  await picture("draft");
  await walkHandOver(tatty, device);
  await button("Back").click();
  await feature("GDN-2 Watering plan").click();
  await page.locator("#feature-name").getByText("GDN-2 Watering plan").waitFor();
  await page.locator("#page > *").first().waitFor();
  assert.equal(await button("Open project").count(), 0);
  assert.equal(await button("Open planning thread").count(), 0);
  await button("Back").click();
  await feature("GDN-1 Seed list").waitFor();

  if (device === "phone") {
    await walkUpdate(tatty);
  } else {
    github.build = 180;
    await button("Refresh").click();
  }

  github.offline = true;
  await button("Refresh").click();
  await page.locator("#message").getByText("Tatty can't reach GitHub.").waitFor();
  await version("Version 0.1.1");
  await picture("offline");

  await button("Sign out").click();
  await says("You're signed out");
  await picture("signed-out-again");

  // It also looks for a new version when nobody is signed in, but not on a PC.
  github.offline = false;
  github.build = 180;
  await comeBack(page);
  if (device === "phone") {
    await says("Tatty 0.1.180 is ready.");
  } else {
    assert.ok(await page.locator("#new-version").isHidden());
    assert.equal(github.looks, 0);
  }
}

/** Waits until something holds. */
async function until(holds) {
  for (let tries = 0; !holds(); tries++) {
    if (tries === 100) throw new Error(`Never happened: ${holds}`);
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
}

async function main() {
  const pictures = process.argv[2];
  if (!pictures) {
    console.error("Usage: node app/screens/walk.js <folder for the pictures>");
    process.exit(2);
  }
  fs.mkdirSync(pictures, { recursive: true });
  build();
  const walks = Object.keys(DEVICES).map(async (device) => {
    const tatty = await startTatty(device, pictures);
    try {
      await walk(tatty, device);
    } catch (problem) {
      await tatty.picture("stopped-here");
      tatty.problems.push(`${device}: ${problem.message}`);
    } finally {
      await tatty.stop();
    }
    return tatty.problems;
  });
  const problems = (await Promise.all(walks)).flat();
  for (const problem of problems) console.error(problem);
  console.log(problems.length ? "Something is wrong." : `Every step worked: ${pictures}`);
  process.exitCode = problems.length ? 1 : 0;
}

main();
