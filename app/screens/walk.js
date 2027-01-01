// Goes through Tatty's screens at the size of a PC and of a phone, and takes a picture
// of each. Fails if a step doesn't lead where it should, or if something is cut off.
//
//   node app/screens/walk.js <folder for the pictures>
//
// Add a step for each screen that a change adds.

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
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

const GARDEN = ["GDN-3 Frost warning for every bed in the garden", "GDN-1 Seed list"];

/** What the steps about products share. */
function products({ page }) {
  const button = (name) => page.getByRole("button", { name, exact: true });
  const form = page.locator("#product-form");
  return {
    button,
    form,
    field: (name) => form.getByLabel(name, { exact: true }),
    says: (text) => page.locator("#message").getByText(text, { exact: true }).waitFor(),
    formSays: (text) => page.locator("#form-message").getByText(text, { exact: true }).waitFor(),
    /** The header names this product, and the list has its features and no others. */
    async shows(name, linked) {
      await page.locator("#product-name").getByText(name, { exact: true }).waitFor();
      assert.equal(await page.locator("#linked").textContent(), linked);
      const features = await page.locator("#projects button span:first-child").allTextContents();
      const garden = linked.startsWith("acme/garden-plans");
      assert.equal(features.includes("BOA-1 Packing list"), !garden);
      for (const feature of GARDEN) assert.equal(features.includes(feature), garden);
      if (!garden) assert.equal(features.length, 1);
    },
    /** Nothing is listed while no product is shown. */
    async showsNone() {
      assert.equal(await page.locator("#product-name").textContent(), "Tatty");
      assert.equal(await page.locator("#projects button").count(), 0);
    },
  };
}

const OURS = "acme/garden-plans · acme/garden";
const OTHER = "sam/boat-trip-plans · sam/boat-trip";

/** Adds the first product, after signing in. */
async function walkFirstProduct(tatty) {
  const { page, github, opened, picture } = tatty;
  const { button, form, field, formSays, shows, showsNone } = products(tatty);
  const nothing =
    "Tatty can't see a plans repository that you haven't added yet. Its name has to end in " +
    "-\u2060plans. Give Tatty access to it on GitHub.";
  await formSays(nothing);
  await showsNone();
  await picture("no-access");
  const pages = opened.length;
  await button("Give access on GitHub").click();
  await until(() => opened.length > pages);
  assert.ok(opened.at(-1).endsWith("/installations/new"), opened.at(-1));

  // Only one, and still nothing is linked by itself.
  github.plans = ["acme/garden-plans"];
  github.code = ["acme/shed"];
  await button("Check again").click();
  await field("Plans repository").waitFor();
  assert.ok(await button("Add").isDisabled());
  await showsNone();
  await picture("add-product");

  // Closed, it can be opened again. As a phone's own Back does.
  await page.goBack();
  await form.waitFor({ state: "hidden" });
  await page.getByText("Add your first product to see its plans.").waitFor();
  await button("Add product").click();

  // What the form fills in can be changed.
  await field("Plans repository").selectOption("acme/garden-plans");
  assert.equal(await field("Name").inputValue(), "Garden");
  assert.equal(await field("Code repository").inputValue(), "");
  assert.ok(await button("Add").isDisabled());
  await field("Code repository").selectOption({ label: "Another one…" });
  await field("Another code repository").fill("acme/garden");
  await field("Name").fill("Our garden");
  await picture("add-product-filled");
  await showsNone();
  await button("Add").click();
  await form.waitFor({ state: "hidden" });
  await shows("Our garden", OURS);
}

/** Adds a second product, fails to, changes one and removes it, from the list. */
async function walkProducts(tatty) {
  const { page, github, picture } = tatty;
  const { button, form, field, says, formSays, shows } = products(tatty);

  // There is no other one.
  await button("Switch product").click();
  await says("Choose a product.");
  await button("Edit Our garden").waitFor();
  assert.equal(await page.locator("#others button").count(), 0);
  await picture("only-product");
  await button("Cancel").click();
  await shows("Our garden", OURS);

  // One more that Tatty may read is no product yet.
  github.plans.push("sam/boat-trip-plans");
  github.code.push("sam/boat-trip");
  await button("Refresh").click();
  await button("Switch product").click();
  assert.equal(await page.locator("#others button").count(), 0);
  await button("Add product").click();
  await field("Plans repository").selectOption("sam/boat-trip-plans");
  const offered = await field("Plans repository").locator("option").allTextContents();
  assert.deepEqual(offered, ["Choose one", "sam/boat-trip-plans"]);
  assert.equal(await field("Name").inputValue(), "Boat trip");
  assert.equal(await field("Code repository").inputValue(), "sam/boat-trip");

  // Each failure leaves the form as it is, and adds nothing.
  const fails = async (text) => {
    const filled = () => form.locator("select, input").evaluateAll((all) => all.map((one) => one.value));
    const before = await filled();
    await button("Add").click();
    await formSays(text);
    assert.deepEqual(await filled(), before);
    await shows("Our garden", OURS);
  };
  await field("Name").fill("our GARDEN");
  await fails("You already have a product named Our garden.");
  await field("Name").fill("Boat trip");
  await field("Code repository").selectOption({ label: "Another one…" });
  await field("Another code repository").fill("sam/secret");
  await fails("Tatty can't read sam/secret. Check the name, or give Tatty access to it on GitHub.");
  await picture("add-product-failed");
  await field("Another code repository").fill("boat-trip");
  await fails("Write the code repository as owner/name, such as acme/recipe-app.");
  await field("Another code repository").fill("sam/boat-trip");
  github.offline = true;
  await fails("Tatty can't reach GitHub.");
  github.offline = false;

  await button("Add").click();
  await form.waitFor({ state: "hidden" });
  await shows("Boat trip", OTHER);
  await picture("second-product");

  // Another name, and another code repository than the plans name.
  const edit = async (before, code, name) => {
    await button("Switch product").click();
    await button(`Edit ${before}`).click();
    assert.ok(await field("Plans repository").isDisabled());
    assert.equal(await field("Name").inputValue(), before);
    await field("Code repository").selectOption(code);
    await field("Name").fill(name);
  };
  await button("Switch product").click();
  await button("Our garden").click();
  await shows("Our garden", OURS);
  await edit("Our garden", "acme/shed", "Garden");
  await picture("edit-product");
  await button("Save").click();
  await form.waitFor({ state: "hidden" });
  await shows("Garden", "acme/garden-plans · acme/shed");
  await page.getByText("A plan names acme/garden, which isn't this product's code repository.").waitFor();
  await page.getByText("1 of 7 units merged · 1 ready to start · 1 waits for you", { exact: true }).waitFor();
  await picture("other-code");

  // Removed, after one question.
  await edit("Garden", "acme/shed", "Garden");
  await button("Remove from Tatty").click();
  await form.getByText("Remove Garden from this").waitFor();
  await form.getByText("Nothing changes on GitHub.").scrollIntoViewIfNeeded();
  await picture("remove-product");
  await button("Keep").click();
  await button("Remove from Tatty").click();
  await button("Remove").click();
  await says("Choose a product.");
  await products(tatty).showsNone();
  await picture("product-removed");
  await button("Boat trip").click();
  await shows("Boat trip", OTHER);

  // The last one leads to the form.
  await button("Switch product").click();
  await button("Edit Boat trip").click();
  await button("Remove from Tatty").click();
  await button("Remove").click();
  await page.locator("#form-title").getByText("Add product").waitFor();
  await products(tatty).showsNone();
  for (const [plans, name] of [["sam/boat-trip-plans", "Boat trip"], ["acme/garden-plans", "Garden"]]) {
    if (name === "Garden") {
      await button("Switch product").click();
      await button("Add product").click();
    }
    await field("Plans repository").selectOption(plans);
    if (name === "Garden") {
      await field("Code repository").selectOption({ label: "Another one…" });
      await field("Another code repository").fill("acme/garden");
    }
    await button("Add").click();
    await form.waitFor({ state: "hidden" });
    await shows(name, name === "Garden" ? OURS : OTHER);
  }
  assert.deepEqual(github.writes, []);
}

/** Changes to another product and back, from the list. */
async function walkSwitch(tatty, device) {
  const { page, github, opened, picture } = tatty;
  const { button, says, shows } = products(tatty);
  const change = async (name) => {
    await button("Switch product").click();
    await button(name).click();
  };

  await button("Switch product").click();
  await says("Choose a product.");
  assert.deepEqual(await page.locator("#others button").allTextContents(), ["Boat trip"]);
  await picture("switch");
  await button("Cancel").click();
  await button("Boat trip").waitFor({ state: "detached" });
  await shows("Garden", OURS);
  await change("Boat trip");
  await shows("Boat trip", OTHER);
  await picture("switched");
  await change("Garden");
  await shows("Garden", OURS);

  github.offline = true;
  await change("Boat trip");
  await says("Tatty couldn't change to Boat trip. Tatty can't reach GitHub.");
  await shows("Garden", OURS);
  await picture("switch-failed");
  github.offline = false;

  // With a feature open. On a phone it covers the buttons, so it is opened while the
  // change is under way.
  const feature = page.locator("#projects button").first();
  const isOpen = () => page.locator("#page > *").first().waitFor();
  let release;
  const held = new Promise((resolve) => (release = resolve));
  if (device === "pc") {
    await feature.click();
    await isOpen();
    await button("Switch product").click();
    await picture("switch-beside-feature");
    github.plansHeld = held;
    await button("Boat trip").click();
    await page.waitForFunction(() => !document.body.classList.contains("reading"));
  } else {
    github.plansHeld = held;
    await change("Boat trip");
  }
  await says("Getting the plans of Boat trip…");
  await shows("Garden", OURS);
  await feature.click();
  await isOpen();
  release();
  github.plansHeld = null;
  await page.waitForFunction(() => !document.body.classList.contains("reading"));
  await shows("Boat trip", OTHER);
  assert.equal(await page.locator("#page > *").count(), 0);
  await change("Garden");
  await shows("Garden", OURS);

  // The plans can't be read any more. That is said each time, and no other product takes
  // their place.
  const refreshed = async () => {
    // The same words would stay in place, so they are taken away first.
    await page.evaluate(() => (document.getElementById("message").textContent = ""));
    await button("Refresh").click();
    await says("Tatty can't read acme/garden-plans any more, so these plans may be old.");
    await button("Give access on GitHub").waitFor();
    await shows("Garden", OURS);
  };
  const { plans } = github;
  for (const left of [["sam/boat-trip-plans"], []]) {
    github.plans = left;
    await refreshed();
    await refreshed();
  }
  await picture("lost");
  const pages = opened.length;
  await button("Give access on GitHub").click();
  await until(() => opened.length > pages);
  github.plans = plans;
  await change("Boat trip");
  await shows("Boat trip", OTHER);
  await change("Garden");
  await shows("Garden", OURS);
  await button("Refresh").click();
  await button("Give access on GitHub").waitFor({ state: "hidden" });
  assert.equal(await page.locator("#message").textContent(), "");
}

/** Starts on a device that has plans from before there were products. */
async function walkFromBefore(tatty) {
  const { page, github, picture } = tatty;
  const { button, form, field, shows } = products(tatty);
  await shows("Garden", "acme/garden-plans");
  github.approved = true;
  github.plans = ["acme/garden-plans", "sam/boat-trip-plans"];
  await button("Sign in").click();
  await page.getByText("No code repository is linked yet.").waitFor();
  await shows("Garden", "acme/garden-plans");
  await picture("from-before");
  await button("Edit").click();
  await field("Code repository").selectOption({ label: "Another one…" });
  await field("Another code repository").fill("acme/garden");
  await button("Save").click();
  await form.waitFor({ state: "hidden" });
  await shows("Garden", OURS);
  await page.getByText("No code repository is linked yet.").waitFor({ state: "hidden" });
  await button("Sign out").click();
  await page.getByText("You're signed out").waitFor();
  await products(tatty).showsNone();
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
  await walkFirstProduct(tatty);
  await says("1 of 7 units merged · 1 ready to start · 1 waits for you");
  await says("Tatty can't read acme/kitchen yet.");
  await picture("list");
  if (device === "phone") {
    const upright = page.viewportSize();
    await page.setViewportSize({ width: upright.height, height: upright.width });
    await picture("list-sideways");
    await page.setViewportSize(upright);
  }

  await walkProducts(tatty);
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
  const start = async (device, folder, steps, before) => {
    const tatty = await startTatty(device, folder, before);
    try {
      await steps(tatty, device);
    } catch (problem) {
      await tatty.picture("stopped-here");
      tatty.problems.push(`${device}: ${problem.message}`);
    } finally {
      await tatty.stop();
    }
    return tatty.problems;
  };
  const before = path.join(pictures, "from-before");
  fs.mkdirSync(before, { recursive: true });
  const walks = Object.keys(DEVICES).flatMap((device) => [
    start(device, pictures, walk),
    start(device, before, walkFromBefore, "acme/garden-plans"),
  ]);
  const problems = (await Promise.all(walks)).flat();
  for (const problem of problems) console.error(problem);
  console.log(problems.length ? "Something is wrong." : `Every step worked: ${pictures}`);
  process.exitCode = problems.length ? 1 : 0;
}

main();
