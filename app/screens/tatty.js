// Opens Tatty's pages in Chromium. The app's own code answers them, and a stand-in
// takes the place of GitHub.

const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const readline = require("node:readline");
const { execFileSync, spawn } = require("node:child_process");
const { chromium } = require("playwright");
const { startGitHub } = require("./github.js");

const APP = path.dirname(__dirname);
const PAGES = path.join(APP, "desktop", "ui");
const ORIGIN = "http://tatty.localhost";
const CONFIG = JSON.parse(fs.readFileSync(path.join(APP, "desktop", "tauri.conf.json"), "utf8"));
const { width, height } = CONFIG.app.windows[0];

const DEVICES = {
  pc: { viewport: { width, height }, deviceScaleFactor: 2 },
  // Dark, so that both kinds of colours are looked at.
  phone: {
    viewport: { width: 360, height: 760 },
    deviceScaleFactor: 2,
    hasTouch: true,
    isMobile: true,
    colorScheme: "dark",
    userAgent:
      "Mozilla/5.0 (Linux; Android 15; Phone; wv) AppleWebKit/537.36 (KHTML, like Gecko) " +
      "Version/4.0 Chrome/140.0.0.0 Mobile Safari/537.36",
  },
};

/** Builds the app without its window. */
function build() {
  const cargo = ["build", "--quiet", "--locked", "-p", "tatty-desktop"];
  execFileSync("cargo", cargo, { cwd: APP, stdio: "inherit" });
}

/** Starts the app's own code. `ask` passes on a command. */
function startCode(folder, address) {
  const code = spawn(path.join(APP, "target", "debug", "Tatty"), [folder, address], {
    stdio: ["pipe", "pipe", "inherit"],
  });
  const waiting = new Map();
  let last = 0;
  readline.createInterface({ input: code.stdout }).on("line", (line) => {
    const { id, ...answer } = JSON.parse(line);
    waiting.get(id)(answer);
    waiting.delete(id);
  });
  const ask = (command, given = {}) =>
    new Promise((resolve) => {
      waiting.set(++last, resolve);
      code.stdin.write(`${JSON.stringify({ id: last, command, arguments: given })}\n`);
    });
  return { ask, stop: () => code.stdin.end() };
}

/** Puts plans on the device as a version without products did. */
function gotBefore(folder, repository) {
  const commit = "a".repeat(40);
  fs.cpSync(path.join(__dirname, "plans"), path.join(folder, commit), { recursive: true });
  const state = { account: 1, repository, commit, got: 1_770_000_000, leftOut: [] };
  fs.writeFileSync(path.join(folder, "state.json"), JSON.stringify(state));
}

/**
 * Starts Tatty on a device, signed out. With `before`, the device has the made-up plans
 * from this repository, got by a version that had no products. It has:
 * - `page`: the page, as Playwright gives it;
 * - `github`: the stand-in. See `startGitHub`;
 * - `opened`: the addresses that Tatty opened in the browser;
 * - `problems`: what went wrong in the page, and what looks wrong in a picture;
 * - `picture(name)`: takes a picture;
 * - `stop()`.
 */
async function startTatty(device, pictures, before = null) {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "tatty-"));
  if (before) gotBefore(path.join(folder, "plans"), before);
  const github = await startGitHub();
  const code = startCode(path.join(folder, "plans"), github.address);
  const browser = await chromium.launch();
  const context = await browser.newContext({ ...DEVICES[device], locale: "en-GB" });
  const page = await context.newPage();
  page.setDefaultTimeout(10_000);
  const opened = [];
  const problems = [];

  page.on("pageerror", (error) => problems.push(`${device}: ${error.message}`));
  page.on("console", (said) => {
    if (said.type() === "error") problems.push(`${device}: ${said.text()}`);
  });
  await context.grantPermissions(["clipboard-read", "clipboard-write"], { origin: ORIGIN });
  await context.route("**/*", (route) => {
    const { origin, pathname } = new URL(route.request().url());
    const file = path.join(PAGES, pathname === "/" ? "index.html" : pathname);
    if (origin !== ORIGIN || !fs.existsSync(file)) return route.fulfill({ status: 404 });
    // The window has the same rules for what the pages may load.
    const headers = { "content-security-policy": CONFIG.app.security.csp };
    return route.fulfill({ path: file, headers });
  });
  await page.exposeFunction("askTatty", async (command, given) => {
    const answered = await code.ask(command, given);
    if (command.startsWith("open_") && answered.answer) {
      opened.push(answered.answer);
      return { answer: null };
    }
    return answered;
  });
  await page.addInitScript(() => {
    const invoke = async (command, given) => {
      const { answer, problem } = await window.askTatty(command, given);
      // The window gives the page a text too, and no error.
      if (problem !== undefined) throw problem;
      return answer;
    };
    window.__TAURI__ = { core: { invoke } };
  });

  let taken = 0;
  async function picture(name) {
    const number = String(++taken).padStart(2, "0");
    await page.screenshot({ path: path.join(pictures, `${device}-${number}-${name}.png`) });
    const wrong = await page.evaluate(looksWrong);
    problems.push(...wrong.map((what) => `${device}, ${name}: ${what}`));
  }

  async function stop() {
    await browser.close();
    code.stop();
    github.stop();
    fs.rmSync(folder, { recursive: true, force: true });
  }

  await page.goto(ORIGIN);
  return { page, github, opened, problems, picture, stop };
}

/** Runs in the page. Finds what is cut off at the side, or too small for a thumb. */
function looksWrong() {
  const found = [];
  const names = (made) => `"${made.textContent.trim().slice(0, 40)}"`;
  if (document.documentElement.scrollWidth > innerWidth) found.push("the page scrolls sideways");
  for (const button of document.querySelectorAll("button")) {
    const { left, right, height } = button.getBoundingClientRect();
    if (!height) continue;
    if (left < 0 || right > innerWidth + 0.5) found.push(`${names(button)} is cut off`);
    const phone = document.documentElement.classList.contains("phone");
    if (phone && height < 43.5) found.push(`${names(button)} is only ${height} pixels high`);
  }
  return found;
}

module.exports = { build, startTatty, DEVICES };
