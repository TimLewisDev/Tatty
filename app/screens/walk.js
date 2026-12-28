// Goes through Tatty's screens at the size of a PC and of a phone, and takes a picture
// of each. Fails if a step doesn't lead where it should, or if something is cut off.
//
//   node app/screens/walk.js <folder for the pictures>
//
// Add a step for each screen that a change adds.

const assert = require("node:assert/strict");
const fs = require("node:fs");
const { build, startTatty, DEVICES } = require("./tatty.js");

async function walk({ page, github, opened, picture }, device) {
  const button = (name) => page.getByRole("button", { name, exact: true });
  const says = (text) => page.getByText(text).first().waitFor();
  const feature = (name) =>
    page.locator("#projects button", { has: page.locator(`span:first-child:text-is("${name}")`) });
  const heading = (name) => page.locator("#page").getByRole("heading", { name });

  await says("Sign in to GitHub to see your plans.");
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

  await feature("GDN-1 Seed list").click();
  await says("Failed: test-app · Links");
  await says("Waits for This week's seeds come first · GDN-2 Watering plan");
  await picture("units");
  await button("Open pull request").first().click();
  await until(() => opened.length > 1);
  assert.equal(opened[1], "https://github.com/acme/garden/pull/1");
  await page.locator("#page").getByText("The list is shown").click();
  await heading("WU2 — The list is shown").waitFor();

  await button("Tech Plan").click();
  await heading("In short").waitFor();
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

  github.offline = true;
  await button("Refresh").click();
  await says("Tatty can't reach GitHub.");
  await picture("offline");

  await button("Sign out").click();
  await says("You're signed out");
  await picture("signed-out-again");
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
