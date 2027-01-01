// Stands in for GitHub, with a made-up account, made-up plans and made-up pull requests.

const fs = require("node:fs");
const http = require("node:http");
const os = require("node:os");
const path = require("node:path");
const { createHash } = require("node:crypto");
const { execFileSync } = require("node:child_process");

const PLANS = path.join(__dirname, "plans");

/** The pull requests of `acme/garden`: how each differs from a merged one. */
const PULLS = [
  { label: "GDN-1 WU1 r1" },
  {
    label: "GDN-1 WU2 r2",
    open: true,
    left: ["Open the list → every seed has its bed", "Make the window narrow → no name is cut off"],
  },
  // The only one that doesn't link its thread.
  { label: "GDN-1 WU3 r1", linked: false, open: true, failed: ["test-app", "Links"] },
  { label: "GDN-1 WU4 r1", open: true, draft: true, running: true },
  { label: "GDN-1 WU5 r1", open: true, byItself: true, running: true },
];

/** Where the app for Android is published, and the file itself. */
const RELEASE = "/TimLewisDev/Tatty/releases/download/phone-app";
const APK = Buffer.from("a made-up app");

/** What is new in a build: one more change than in the build before. */
function aboutBuild(build) {
  const titles = Array.from({ length: 30 }, (_, i) => `Made-up change ${build - i} of the garden`);
  titles[1] = "Show in the list of seeds which beds are free this week, and which ones get too little water";
  return {
    version: `0.1.${build}`,
    size: APK.length,
    sha256: createHash("sha256").update(APK).digest("hex"),
    count: build,
    changes: titles,
  };
}

const repository = { id: 1 };

function pull(given, index) {
  const { label, linked = true, open = false, draft = false, byItself = false, left = [] } = given;
  const number = index + 1;
  // As Claude Projects writes it.
  const thread = `https://claude.ai/code/project/chan_garden?thread=cmsg_wu${number}`;
  const by = linked ? `_Requested by **Sam** · [project thread](${thread})_\n\n` : "";
  const boxes = left.map((box) => `- [ ] ${box}`).join("\n");
  return {
    number,
    state: open ? "open" : "closed",
    merged_at: open ? null : "2026-03-08T09:00:00Z",
    draft,
    html_url: `https://github.com/acme/garden/pull/${number}`,
    updated_at: `2026-03-0${number}T09:00:00Z`,
    body: `${by}Tatty-Unit: ${label}\n\n## For you to check\n\n${boxes}`,
    auto_merge: byItself ? {} : null,
    mergeable: true,
    head: { sha: String(number).repeat(40), repo: repository },
    base: { sha: "0".repeat(40), repo: repository },
  };
}

function checkRuns({ failed = [], running = false }) {
  const done = (name, conclusion) => ({ name, status: "completed", conclusion });
  const runs = failed.map((name) => done(name, "failure"));
  runs.push(done("build", "success"));
  if (running) runs.push({ name: "android", status: "in_progress", conclusion: null });
  return runs;
}

/** The archive of the plans, after `change` has changed a copy of them. */
function archive(change) {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "tatty-plans-"));
  try {
    const copy = path.join(folder, "plans");
    fs.cpSync(PLANS, copy, { recursive: true });
    change(copy);
    return execFileSync("tar", ["-czf", "-", "-C", folder, "plans"]);
  } finally {
    fs.rmSync(folder, { recursive: true, force: true });
  }
}

/** GDN-1 belongs to another Claude Project. */
function moveSeedList(plans) {
  const plan = path.join(plans, "Garden", "GDN-1 Seed list", "GDN-1 Seed list - Tech Plan.md");
  fs.writeFileSync(plan, fs.readFileSync(plan, "utf8").replaceAll("chan_garden", "chan_shed"));
}

/** The plans of another product: one project with one feature. */
function keepOnlyBoat(plans) {
  const [old, name] = ["KIT-3 Shopping list", "BOA-1 Packing list"];
  const text = fs.readFileSync(path.join(plans, "Kitchen", old, `${old} - Tech Plan.md`), "utf8");
  for (const project of fs.readdirSync(plans)) fs.rmSync(path.join(plans, project), { recursive: true });
  const folder = path.join(plans, "Boat", name);
  fs.mkdirSync(folder, { recursive: true });
  const changed = text.replaceAll("KIT-3", "BOA-1").replaceAll("Shopping list", "Packing list");
  fs.writeFileSync(path.join(folder, `${name} - Tech Plan.md`), changed);
}

/** The repository with the plans of another product. */
const OTHER_PLANS = "sam/boat-trip-plans";

/**
 * Starts it. What it answers depends on these, which can be changed at any time:
 * - `approved`: the code has been entered;
 * - `plans`: the repositories with plans that Tatty may read. `sam/boat-trip-plans` holds
 *   another product's, and every other one the made-up plans;
 * - `code`: the other repositories that were chosen for Tatty. Besides them, it can read
 *   `acme/garden`, which is public;
 * - `moved`: the plans have a newer commit, in which GDN-1 has moved to another project;
 * - `offline`: no request gets an answer;
 * - `build`: the build of the app that is published, or `null` if none is;
 * - `broken`: the published app is cut short;
 * - `plansHeld`: every answer about plans waits for this;
 * - `held`: the download of the app waits for this.
 *
 * `writes` names each request that could change something on GitHub, apart from the
 * sign-in. It counts in `looks` and `downloads` how often it was asked for a new version.
 */
async function startGitHub() {
  const github = {
    approved: false,
    plans: [],
    code: [],
    moved: false,
    offline: false,
    build: null,
    broken: false,
    plansHeld: null,
    held: null,
    writes: [],
    looks: 0,
    downloads: 0,
  };

  function answer(address) {
    const { pathname, searchParams } = new URL(address, "http://github");
    const garden = pathname.match(/^\/repos\/acme\/garden\/(.*)$/)?.[1];
    if (pathname.startsWith(`${RELEASE}/`) && github.build === null) return null;
    if (pathname === `${RELEASE}/update.json`) return aboutBuild(github.build);
    if (pathname === `${RELEASE}/Tatty.apk`) return github.broken ? APK.subarray(1) : APK;
    if (pathname === "/login/device/code") {
      return {
        user_code: "WDJB-MJHT",
        verification_uri: "https://github.com/login/device",
        device_code: "made-up",
        interval: 1,
        expires_in: 900,
      };
    }
    if (pathname === "/login/oauth/access_token") {
      return github.approved ? { access_token: "made-up" } : { error: "authorization_pending" };
    }
    if (pathname === "/user") return { id: 1 };
    if (pathname === "/user/installations") {
      return { installations: github.plans.length + github.code.length ? [{ id: 1 }] : [] };
    }
    if (pathname === "/user/installations/1/repositories") {
      const repositories = [...github.plans, ...github.code].map((name) => ({ full_name: name }));
      return { repositories };
    }
    const plans = pathname.match(/^\/repos\/([^/]+\/[^/]+)\/(commits\/main$|tarball\/)/);
    if (plans) {
      const [, name, asked] = plans;
      if (!github.plans.includes(name)) return null;
      const other = name === OTHER_PLANS;
      if (asked === "commits/main") return (other ? "c" : github.moved ? "b" : "a").repeat(40);
      return archive(other ? keepOnlyBoat : github.moved ? moveSeedList : () => {});
    }
    const named = pathname.match(/^\/repos\/([^/]+\/[^/]+)$/)?.[1];
    if (named) return [...github.code, "acme/garden"].includes(named) ? {} : null;
    if (garden === "pulls") return searchParams.get("page") === "1" ? PULLS.map(pull) : [];
    const one = garden?.match(/^pulls\/(\d+)$/);
    if (one) return pull(PULLS[one[1] - 1], one[1] - 1);
    const commit = garden?.match(/^commits\/(\d)\1*\/(check-runs|status)$/);
    if (commit?.[2] === "check-runs") return { check_runs: checkRuns(PULLS[commit[1] - 1]) };
    if (commit) return { state: "pending", total_count: 0, statuses: [] };
    return null;
  }

  const server = http.createServer(async (request, response) => {
    if (request.url === `${RELEASE}/update.json`) github.looks++;
    if (request.url === `${RELEASE}/Tatty.apk`) {
      github.downloads++;
      await github.held;
    }
    if (request.method !== "GET" && !request.url.startsWith("/login/")) {
      github.writes.push(`${request.method} ${request.url}`);
    }
    if (/^\/repos\/[^/]+\/[^/]+-plans\//.test(request.url)) await github.plansHeld;
    if (github.offline) return request.socket.destroy();
    const body = answer(request.url);
    if (body === null) response.statusCode = 404;
    const raw = typeof body === "string" || Buffer.isBuffer(body);
    response.end(raw ? body : JSON.stringify(body ?? { message: "Not Found" }));
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  github.address = `http://127.0.0.1:${server.address().port}`;
  github.stop = () => server.close();
  return github;
}

module.exports = { startGitHub };
