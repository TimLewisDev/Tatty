#!/usr/bin/env bash
# test-skills.sh: tests for the skills' text, the plugin's two files, and the scripts in
# .claude/skills/tatty-common, run against tools/fixtures in a throwaway folder.
# Needs only bash, awk, git and jq.
# Prints one line per check and a count; exit 1 on failure.
set -u

root=$(cd "$(dirname "$0")/.." && pwd)
S="$root/.claude/skills/tatty-common/scripts"
F="$root/tools/fixtures/demo"
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
pass=0; fail=0
# The stand-in repositories are paths on this disk, which name no plans repository.
# The tests of how it is found unset this.
export TATTY_PLANS_REPO=acme/plans

ok() { pass=$((pass + 1)); echo "ok    $1"; }
bad() { fail=$((fail + 1)); echo "FAIL  $1"; [ -n "${2:-}" ] && printf '      %s\n' "$2"; }
# expect <name> <exit code> <command...>: the command exits with the code
expect() { local n=$1 want=$2; shift 2; "$@" >"$T/out" 2>&1; local rc=$?; [ "$rc" = "$want" ] && ok "$n" || bad "$n" "exit $rc, wanted $want: $(head -c 300 "$T/out")"; }
# has <name> <file> <fixed string>: the file contains the string
has() { grep -qF -- "$3" "$2" && ok "$1" || bad "$1" "missing: $3"; }
hasnt() { grep -qF -- "$3" "$2" && bad "$1" "unexpected: $3" || ok "$1"; }

# The repo the fixture breakdown is built in. Its Repo line names a GitHub
# repository, so the checks run in the checkout they are started from.
mkdir -p "$T/repo/src"
(cd "$T/repo" && git init -q -b feature/demo && git config core.autocrlf false && echo 'exit 0' >build.sh &&
	printf 'echo hi\n# DEBUG\n' >src/store.sh && echo 'echo hello' >src/greet.sh && git add . &&
	git -c user.email=t@t -c user.name=t commit -qm init)
for f in "$F"/*.md; do sed "s#REPO#acme/demo#g" "$f" >"$T/$(basename "$f")"; done
BD="$T/Demo - Task Breakdown.md"

echo "# the skills' own text"
K="$root/.claude/skills"
# Threads read these files before they do anything, so their length costs time and
# attention on every run. If a limit is reached, shorten something before raising it.
words() { cat "$@" | wc -w | tr -d ' '; }
# at_most <name> <words> <file>...
at_most() { local n=$1 max=$2 is; shift 2; is=$(words "$@"); [ "$is" -le "$max" ] && ok "$n: $is of $max words" || bad "$n" "$is words, at most $max. Shorten a rule, or say it in one place only"; }
C="$K/tatty-common"; every=("$C/orchestration.md" "$C/source-of-truth.md" "$C/owners.md")
at_most "to plan a feature" 7800 "${every[@]}" "$C/planning-rules.md" "$K/tatty-plan/SKILL.md" "$K/tatty-plan/stages/"{draft,sign-off}.md "$C/templates/"{tech-plan,proposals,challenges}.md
at_most "to split a plan" 6500 "${every[@]}" "$C/breakdown-rules.md" "$K/tatty-breakdown/SKILL.md" "$C/templates/"{skeleton,task-breakdown,work-unit,task-card}.md
at_most "to build a unit" 4900 "${every[@]}" "$K/tatty-build/"{SKILL,pull-request}.md
find "$K" -name '*.md' -print0 | xargs -0 cat >"$T/all.md"; at_most "all of the skills" 25000 "$T/all.md"
# Every Markdown link and every file named in backticks has to exist
find "$K" "$root/docs" "$root/README.md" "$root/CLAUDE.md" -name '*.md' | while IFS= read -r f; do
	awk '/^ *```/ { code = !code; next } !code' "$f" | grep -oE '\]\([^)#: ]+\.(md|sh)(#[^)]*)?\)' | sed 's/^](//; s/)$//; s/#.*//' | sort -u | while IFS= read -r l; do
		[ -e "$(dirname "$f")/$l" ] || echo "${f#"$root"/}: $l"
	done
	grep -oE '`[^` ]*(stages|lenses|briefs|templates)/[a-z-]+\.md`|`<(common|skill)>/[^` ]+\.(md|sh)`' "$f" | tr -d '`' | sed 's#.*tatty-common/\(templates\)#\1#; s#^<common>/\.\./##; s#^<common>/##; s#^<skill>/##' | sort -u | while IFS= read -r l; do
		for d in "$(dirname "$f")" "$(dirname "$f")/.." "$K" "$C" "$K/tatty-plan"; do [ ! -e "$d/$l" ] || continue 2; done
		echo "${f#"$root"/}: $l"
	done
done >"$T/dead"
[ ! -s "$T/dead" ] && ok "every file they name is there" || bad "every file they name is there" "$(cat "$T/dead")"
for s in "$C/scripts/"*.sh; do s=${s##*/}; grep -qF "$s" "$C/SKILL.md" || echo "$s"; done >"$T/unlisted"
[ ! -s "$T/unlisted" ] && ok "every script is in the list" || bad "every script is in the list" "$(cat "$T/unlisted")"
# A product is what gets built, and a project is always a Claude project
! grep -rn '<project>' "$K" "$root/docs" "$root/README.md" "$root/CLAUDE.md" >"$T/project" && ok "no folder is called <project>" || bad "no folder is called <project>" "$(cat "$T/project")"

echo "# the plugin"
MP="$root/.claude-plugin/marketplace.json"
plugin_root="$root/$(jq -r '.plugins[0].source' "$MP")"
PL="$plugin_root/.claude-plugin/plugin.json"
# same <name> <jq filter>: true for the marketplace, $m, and the plugin, $p
same() { jq -en --slurpfile m "$MP" --slurpfile p "$PL" "\$m[0] as \$m | \$p[0] as \$p | $2" >"$T/out" 2>&1 && ok "$1" || bad "$1" "$(cat "$T/out")"; }
same "the marketplace has one plugin" '$m.name == "tatty" and ($m.plugins | length) == 1'
same "both files name it alike" '$p.name == "tatty" and $m.plugins[0].name == $p.name'
same "and describe it alike" '($p.description | length) > 0 and $m.plugins[0].description == $p.description'
[ "$plugin_root/skills" -ef "$K" ] && ok "its skills are the ones here" || bad "its skills are the ones here" "$plugin_root/skills"
# With a version, people who added it would stay on that one until it is raised
same "it has no version" '[$p, $m.plugins[0]] | any(has("version")) | not'

echo "# run-checks.sh"
RC="$S/run-checks.sh"
# in_dir <folder> <command...>: the command, started from the folder
in_dir() { (cd "$1" && shift && "$@"); }
expect "WU1 checks (one fails)" 1 in_dir "$T/repo" bash "$RC" "$BD" WU1 "$T/logs/WU1-1"
has "failing check" "$T/out" "2	Agent	failed	git grep -n \"DEBUG\" -- src"
has "the check's words" "$T/out" "	No debug prints remain"
has "outcome Failed" "$T/out" "# outcome: Failed"
[ -s "$T/logs/WU1-1/check-2.log" ] && ok "check log written" || bad "check log written"
[ "$(ls "$T/logs/WU1-1" | wc -l | tr -d ' ')" = 3 ] && ok "only the logs are written" || bad "only the logs are written" "$(ls "$T/logs/WU1-1")"
sed -i '/DEBUG/d' "$T/repo/src/store.sh"
(cd "$T/repo" && git add -A && git -c user.email=t@t -c user.name=t commit -qm fix)
expect "WU1 checks after the fix" 0 in_dir "$T/repo" bash "$RC" "$BD" WU1 "$T/logs/WU1-2"
has "outcome Done" "$T/out" "# outcome: Done"
expect "from a subfolder of the checkout" 0 in_dir "$T/repo/src" bash "$RC" "$BD" WU1 "$T/logs/WU1-3"
expect "--repo from outside the checkout" 0 in_dir "$T" bash "$RC" "$BD" WU1 "$T/logs/WU1-4" --repo "$T/repo"
expect "no checkout and no --repo" 2 in_dir "$T" env GIT_CEILING_DIRECTORIES="$(dirname "$T")" bash "$RC" "$BD" WU1 "$T/logs/x"
has "says what to do" "$T/out" "pass --repo"
expect "WU2 checks (engineer pending)" 0 in_dir "$T/repo" bash "$RC" "$BD" WU2 "$T/logs/WU2-1"
has "agent + engineer pending" "$T/out" "agent part passed"
has "outcome Pending" "$T/out" "# outcome: Pending (checks 2, 3)"
sed 's/```checks/```text/' "$BD" >"$T/nochecks.md"
expect "no checks block" 2 in_dir "$T/repo" bash "$RC" "$T/nochecks.md" WU1 "$T/logs/x"

echo "# donewhen.sh"
PL="$T/Demo - Tech Plan.md"
expect "list the plan's items" 0 bash "$S/donewhen.sh" "$PL"
has "flat item" "$T/out" "§1	1	It compiles. (R1)"
has "sub-bullet joined to its heading" "$T/out" "§1	2	After a restart: the settings are still there. (R1)"
hasnt "heading bullet not an item" "$T/out" "After a restart:	"
expect "one step" 0 bash "$S/donewhen.sh" "$PL" "§2"
[ "$(wc -l <"$T/out" | tr -d ' ')" = 1 ] && ok "one step's items only" || bad "one step's items only"

echo "# skeleton scripts"
D="$T/draft"; cp -r "$root/tools/fixtures/demo-draft" "$D"; sed -i "s#PLAN#$PL#" "$D/skeleton.md"
expect "skeleton tasks" 0 bash "$S/skeleton-tsv.sh" "$D/skeleton.md" tasks
expect "skeleton units" 0 bash "$S/skeleton-tsv.sh" "$D/skeleton.md" units
has "range expanded" "$T/out" "WU1	Save settings	T01,T02	Agent"
expect "clean skeleton" 0 bash "$S/skeleton-check.sh" "$D"
cp "$D/skeleton.md" "$T/skeleton.good"
sed -i '/^| §1 #3/d; s/| T03 | Add the greeting | Agent | new `src\/greet.sh` |/| T03 | Add the greeting | Agent | new `src\/greet.sh`; change `build.sh` |/' "$D/skeleton.md"
expect "skeleton with defects" 1 bash "$S/skeleton-check.sh" "$D"
has "missing Done-when item" "$T/out" "donewhen	§1 #3	plan item not in the Done-when map"
has "unchanged file" "$T/out" "files	T03	build.sh is marked unchanged"
cp "$T/skeleton.good" "$D/skeleton.md"
sed -i 's/^| WU2 \(.*\) | WU1 | — |$/| WU2 \1 | — | — |/; s/new `src\/greet.sh`/new `src\/greet.sh`; change `src\/store.sh`/' "$D/skeleton.md"
expect "two units that share a file" 1 bash "$S/skeleton-check.sh" "$D"
has "names the file" "$T/out" "shared	WU1	WU1 and WU2 both touch src/store.sh"
cp "$T/skeleton.good" "$D/skeleton.md"
sed -i 's/new `src\/greet.sh`/new `src\/greet.sh`; change `src\/store.sh`/' "$D/skeleton.md"
expect "sharing is fine when one waits" 0 bash "$S/skeleton-check.sh" "$D"
hasnt "one unit comes last" "$T/out" "last	"
cp "$T/skeleton.good" "$D/skeleton.md"; cp "$PL" "$T/plan.good"
# side_by_side <file>...: two units that don't wait for each other and both
# change the files, and a third one after them
side_by_side() {
	local f files=
	cp "$T/skeleton.good" "$D/skeleton.md"; cp "$T/plan.good" "$PL"
	for f in "$@"; do files="$files; change \`$f\`"; sed -i "s#^| \`src/greet.sh\` .*#&\n| \`$f\` | changed | Shared |#" "$PL"; done
	sed -i "s#new \`src/loader.sh\`#&$files#; s#new \`src/greet.sh\`#&$files#; s#^| WU2 .*#| WU2 | See a greeting | T03 | Agent | — | — |\n| WU3 | Check it | T04 | Engineer | WU1, WU2 | — |#" "$D/skeleton.md"
}
side_by_side README.md app/CLAUDE.md AGENTS.md docs/guide.md app/docs/img/map.svg docs/
expect "units side by side may share documentation" 0 bash "$S/skeleton-check.sh" "$D"
for f in src/both.sh skills/build/SKILL.md docs.md app/; do
	side_by_side "$f"
	expect "but not $f" 1 bash "$S/skeleton-check.sh" "$D"; has "  and it is named" "$T/out" "shared	WU1	WU1 and WU2 both touch $f"
done
side_by_side README.md; sed -i 's/| WU1, WU2 | — |$/| WU1 | — |/' "$D/skeleton.md"
expect "two units that come last" 1 bash "$S/skeleton-check.sh" "$D"
has "the second is reported" "$T/out" "last	WU3	no unit waits for it, and none waits for WU2	make one unit come last, or add a small closing one"
[ "$(grep -c '^last' "$T/out")" = 1 ] && ok "and only that one" || bad "and only that one"
cp "$T/skeleton.good" "$D/skeleton.md"; cp "$T/plan.good" "$PL"
sed -i 's/^| `src\/greet.sh` .*/&\n| `LICENSE` | new | Top |/' "$PL"
sed -i 's/new `src\/greet.sh`/new `src\/greet.sh`; new `LICENSE`/' "$D/skeleton.md"
expect "a file with no extension at the top" 0 bash "$S/skeleton-check.sh" "$D"
cp "$T/plan.good" "$PL"; cp "$T/skeleton.good" "$D/skeleton.md"
expect "render" 0 bash "$S/skeleton-render.sh" "$D"
has "manifest lists a card" "$D/manifest.txt" "parts/31-WU2-T04.md"
has "task map row" "$D/parts/20-task-map.md" "| T02 | Add the settings loader | Agent | T01 | WU1 | §1 | R2, §1 |"
expect "scaffold WU1" 0 bash "$S/card-scaffold.sh" "$D" WU1
expect "scaffold WU2" 0 bash "$S/card-scaffold.sh" "$D" WU2
has "verbatim Done-when item" "$D/parts/30-WU1.md" "- [ ] After a restart: the loader ran once. (R2) (plan §1) (Agent)"
has "needs the plan's revision" "$D/parts/30-WU1.md" "| **Needs revision** | 2 |"
has "unit check first" "$D/parts/30-WU1.md" "- [ ] No debug prints remain (Agent)"
has "plan link" "$D/parts/31-WU1-T02.md" "[[Demo - Tech Plan#§1. Settings store]]"
has "glossary excerpt" "$D/parts/31-WU1-T02.md" '`R2` "Settings load at start."'
has "confirm item" "$D/parts/31-WU1-T02.md" "**Confirm:** Where the loader logs"
expect "scaffold keeps existing parts" 0 bash "$S/card-scaffold.sh" "$D" WU1
has "skipped" "$T/out" "skipped (exists)"
expect "coverage with markers left" 1 bash "$S/coverage.sh" "$D"
has "fill markers reported" "$T/out" "fill	"
for f in "$D"/parts/3*.md; do sed -i 's/<!-- fill: [^>]*-->/Filled in./g' "$f"; echo '<!-- tt:end -->' >>"$f"; done
sed -i '/^Filled in\.$/d' "$D"/parts/30-*.md
expect "coverage once filled" 0 bash "$S/coverage.sh" "$D"
has "coverage part" "$D/parts/80-coverage.md" "| §1 | T01, T02 | WU1 |"
has "creator named" "$D/parts/80-coverage.md" "| \`src/greet.sh\` | T03 (creates) |"
sed -i '/After a restart: the loader ran once/d' "$D/parts/30-WU1.md"
expect "coverage finds a dropped item" 1 bash "$S/coverage.sh" "$D"
has "dropped item" "$T/out" "donewhen	§1 #3	not found verbatim"

echo "# CRLF documents"
sed 's/$/\r/' "$BD" >"$T/crlf breakdown.md"; sed 's/$/\r/' "$PL" >"$T/crlf plan.md"
expect "checks from a CRLF breakdown" 0 in_dir "$T/repo" bash "$RC" "$T/crlf breakdown.md" WU1 "$T/logs/crlf"
has "its results" "$T/out" "# outcome: Done"
expect "Done-when items from a CRLF plan" 0 bash "$S/donewhen.sh" "$T/crlf plan.md"
bash "$S/donewhen.sh" "$PL" >"$T/lf"; cmp -s "$T/out" "$T/lf" && ok "the same items as with LF" || bad "the same items as with LF"

echo "# ids.sh gloss, anchor, linkify"
ID="$root/tools/fixtures/ids"; IDS="$S/ids.sh"
mkdir -p "$T/idsv/.obsidian" "$T/idsm"
cp "$ID"/*.md "$T/idsv/"; cp "$ID"/*.md "$T/idsm/"
IP="$T/idsv/Ids - Tech Plan.md"; IC="$T/idsv/Ids - Challenges.md"; IR="$T/idsv/Ids - Tech Proposals.md"
expect "gloss the plain items" 0 bash "$IDS" gloss "$IP" R1 R2 A1 S1 C1 CD1 NB1
has "gloss R1 stops at the sentence" "$T/out" "R1	Settings are kept between runs"
has "gloss R2 stops at the semicolon" "$T/out" "R2	The loader runs once at start, never twice"
has "gloss drops the proposal cite" "$T/out" "A1	Store settings in one file per profile"
has "gloss S1" "$T/out" "S1	Not a settings editor"
has "gloss CD1 is the decision cell" "$T/out" "CD1	Where settings live"
has "gloss NB1 is the item cell" "$T/out" "NB1	File name casing"
expect "gloss a wrapped item and a removed one" 0 bash "$IDS" gloss "$IP" R3 R4 R5
has "gloss keeps e.g. inside a sentence and cuts long text" "$T/out" "R3	The save path is e.g. the user data folder, whatever the platform calls it, and…"
has "gloss marks a removed item" "$T/out" "R4	(removed) Loader retries"
has "gloss strips links and bold from R5" "$T/out" "R5	The greeting is shown"
expect "gloss an undefined ID" 1 bash "$IDS" gloss "$IP" R1 R9
has "undefined ID prints a question mark" "$T/out" "R9	?"
expect "gloss expands a range" 0 bash "$IDS" gloss "$IP" R1–R3
has "range gives R2" "$T/out" "R2	The loader"
expect "gloss with no ID" 2 bash "$IDS" gloss "$IP" nothing
expect "gloss a Challenges heading beats its glance row" 0 bash "$IDS" gloss "$IC" CH1
has "CH1 is its heading title" "$T/out" "CH1	Loader may run twice on resume"
expect "gloss a proposal heading" 0 bash "$IDS" gloss "$IR" P1
has "P1 is its question" "$T/out" "P1	Where should settings be stored?"
expect "gloss --link in a vault" 0 bash "$IDS" gloss --link "$IP" R1 C1 CD1 §1
has "link to a block id" "$T/out" "[[Ids - Tech Plan#^r1|R1]]"
has "link to the section when there is no block id" "$T/out" "[[Ids - Tech Plan#Constraints|C1]]"
has "link to the table's section" "$T/out" "#Resolved Critical Decisions|CD1]]"
has "link to a step heading" "$T/out" "#§1. Settings store|§1]]"
expect "gloss --link outside a vault" 0 bash "$IDS" gloss --link "$T/idsm/Ids - Tech Plan.md" R1
has "relative Markdown link" "$T/out" "[R1](<Ids - Tech Plan.md#requirements>)"
expect "defined gives the same words" 0 bash "$IDS" defined "$IP"
has "defined excerpt is the gloss" "$T/out" "R1	8	Settings are kept between runs."
expect "anchor reports what is missing" 1 bash "$IDS" anchor "$IP"
has "missing block id" "$T/out" "MISSING	C1	27"
has "different block id" "$T/out" "MISMATCH	C2	28	^c9"
expect "anchor --fix leaves a mismatch" 1 bash "$IDS" anchor --fix "$IP"
has "fixed the missing one" "$IP" "- **C1:** Saving takes under 50 ms on the reference device. ^c1"
has "mismatch left alone" "$IP" "- **C2:** No new third-party packages. ^c9"
has "wrapped item anchored on its last line" "$IP" "must exist before the first write is attempted by any caller. ^r3"
cp "$IP" "$T/idsv/before.txt"
bash "$IDS" anchor --fix "$IP" >/dev/null 2>&1; cmp -s "$IP" "$T/idsv/before.txt" && ok "anchor --fix again changes nothing" || bad "anchor --fix again changes nothing"
printf 'x\r\n- **R1:** A thing.\r\n' >"$T/idsv/crlf.md"
bash "$IDS" anchor --fix "$T/idsv/crlf.md" >/dev/null 2>&1
[ "$(tr -cd '\015' <"$T/idsv/crlf.md" | wc -c)" = 2 ] && has "crlf file keeps its line end" "$T/idsv/crlf.md" "- **R1:** A thing. ^r1" || bad "crlf file keeps its line end"
expect "linkify the challenges" 0 bash "$IDS" linkify --def "$IP" --def "$IR" "$IC"
has "target linked" "$IC" "**Target:** [[Ids - Tech Plan#^r2|R2]]"
has "step linked" "$IC" "[[Ids - Tech Plan#§1. Settings store|§1]]"
has "table cell link has an escaped bar" "$IC" "[[Ids - Tech Plan#^c1\\|C1]]"
has "range left bare" "$IC" "The loader (R1–R3) is assumed once"
has "code left bare" "$IC" '`R9`'
has "fence left bare" "$IC" "R1 stays in code"
has "own heading left bare" "$IC" "### CH1 — Loader may run twice on resume"
has "own glance row left bare" "$IC" "| CH1 | R2 | Accepted |"
cp "$IC" "$T/idsv/before.txt"
bash "$IDS" linkify --def "$IP" --def "$IR" "$IC" >/dev/null 2>&1; cmp -s "$IC" "$T/idsv/before.txt" && ok "linkify again changes nothing" || bad "linkify again changes nothing"
expect "linkify proposals" 0 bash "$IDS" linkify --def "$IP" "$IR"
has "decides line linked" "$IR" "**Decides:** [[Ids - Tech Plan#^a1|A1]], [[Ids - Tech Plan#Resolved Critical Decisions|CD1]]"
expect "a linked document still cites the same IDs" 0 bash "$IDS" cited "$IR"
has "linked cite A1 still seen" "$T/out" "A1	"
has "linked cite CD1 still seen" "$T/out" "CD1	"
expect "linkify needs a definition document" 2 bash "$IDS" linkify "$IC"
expect "style inside a vault" 0 bash "$IDS" style "$IP"
has "vault style" "$T/out" "obsidian"
expect "style outside a vault" 0 bash "$IDS" style "$T/idsm/Ids - Tech Plan.md"
has "plain folder style" "$T/out" "md"

echo "# ids.sh xref: the plan against itself"
mkdir -p "$T/idsq"; cp "$ID"/*.md "$T/idsq/"; IQ="$T/idsq/Ids - Tech Plan.md"
expect "xref: a plan's own cites are all defined" 0 bash "$IDS" xref --prefixes R,S,§,A,CD,NB "$IQ" "$IQ" "$T/idsq/Ids - Tech Proposals.md"
printf '\nSee R99.\n' >>"$IQ"
expect "xref: a plan cites an ID it doesn't define" 1 bash "$IDS" xref --prefixes R,S,§,A,CD,NB "$IQ" "$IQ" "$T/idsq/Ids - Tech Proposals.md"
has "xref: the bad cite is named" "$T/out" "UNDEFINED	R99"

echo "# ids.sh index"
cp -r "$ID" "$T/idsx"
expect "index a feature folder" 0 bash "$IDS" index "$T/idsx"
has "R1 is a plan item" "$T/out" "R1	Ids - Tech Plan.md	8	item	Settings are kept between runs."
has "CD1 is a plan row" "$T/out" "CD1	Ids - Tech Plan.md	33	row	Where settings live"
has "§1 is a plan heading" "$T/out" "§1	Ids - Tech Plan.md	42	heading	Settings store"
has "CH1 is its heading, not its glance row" "$T/out" "CH1	Ids - Challenges.md	8	heading	Loader may run twice on resume"
has "P1 is from the proposals" "$T/out" "P1	Ids - Tech Proposals.md	3	heading	Where should settings be stored?"
has "A1 is the plan's when there is a plan" "$T/out" "A1	Ids - Tech Plan.md	16	item"
hasnt "the lite brief's A1 gives way" "$T/out" "A1	Ids - Lite Brief.md"
has "T01 is the lite brief's when there is no breakdown" "$T/out" "T01	Ids - Lite Brief.md	9	heading	Guard the greeting"
has "D1 is a Task Status row" "$T/out" "D1	Ids - Task Status.md	6	row	Keep the loader guard"
has "H1 is a Debug Log row" "$T/out" "H1	.tt/Ids - Debug/debug-log.md	6	row	The loader runs twice on resume"
# an older folder: the plan under its old name, and the old short summary (with its own A1 row) under the new one
mkdir -p "$T/idso"; cp "$ID/Ids - Tech Plan.md" "$T/idso/Ids - Comprehensive Tech Plan.md"
printf '# Ids: Tech Plan\n\n- **Mirrors revision:** 1 of the comprehensive plan\n\n## Key decisions\n| ID | Decision | Why |\n|---|---|---|\n| A1 | A summary row | no |\n' >"$T/idso/Ids - Tech Plan.md"
expect "index an older folder" 0 bash "$IDS" index "$T/idso"
has "older folder: R1 is the Comprehensive Tech Plan's" "$T/out" "R1	Ids - Comprehensive Tech Plan.md	8	item"
has "older folder: A1 is the Comprehensive Tech Plan's" "$T/out" "A1	Ids - Comprehensive Tech Plan.md	16	item"
hasnt "older folder: the short summary owns nothing" "$T/out" "	Ids - Tech Plan.md	"
mkdir -p "$T/idsl"; cp "$ID/Ids - Lite Brief.md" "$T/idsl/"
expect "index a lite folder" 0 bash "$IDS" index "$T/idsl"
has "lite acceptance without a colon" "$T/out" "A1	Ids - Lite Brief.md	4	item	The greeting shows once per run."
has "second acceptance item" "$T/out" "A2	Ids - Lite Brief.md	5	item	A second start shows nothing."
expect "anchor a lite brief" 1 bash "$IDS" anchor "$T/idsl/Ids - Lite Brief.md"
has "lite acceptance without a block id" "$T/out" "MISSING	A2	5"
mkdir -p "$T/idse"
expect "index an empty folder" 1 bash "$IDS" index "$T/idse"
expect "index needs a folder" 2 bash "$IDS" index "$T/idse/none"

echo "# challenges.sh"
CHS="$S/challenges.sh"; DEC="$S/decide.sh"
CF="$T/chf"; mkdir -p "$CF"; cp "$root/tools/fixtures/challenges/"* "$CF/"
CD="$CF/Ch - Challenges.md"; CSET="$CF/requirements.md"
expect "append a challenge set" 0 bash "$CHS" append "$CD" "$CSET"
has "an At a glance row per challenge" "$CD" "| CH2 | Requirements | significant | R3 / R4 | Open |"
has "the set is in the document" "$CD" "### CH3 — Wording of R1"
hasnt "the end marker is dropped" "$CD" "<!-- tt:end -->"
expect "the same set twice is refused" 1 bash "$CHS" append "$CD" "$CSET"
has "names the clash" "$T/out" "CH1"
printf '## X — challenged 2026-11-03 @ `a`\n\n### CH9 — t\n- **Severity:** minor · **Target:** R1\n- **Outcome:** Open\n- **Resolution:** —\n' >"$CF/part.md"
expect "an incomplete set is refused" 1 bash "$CHS" append "$CD" "$CF/part.md"
expect "a fresh document checks" 0 bash "$CHS" check "$CD"
bash "$CHS" status "$CD" >"$T/out"; has "status counts the open ones" "$T/out" "open=3"
bash "$CHS" list --tsv --stage Requirements "$CD" >"$T/out"
[ "$(wc -l <"$T/out" | tr -d ' ')" = 3 ] && ok "list --tsv --stage" || bad "list --tsv --stage" "$(cat "$T/out")"
printf 'The handler is registered\nonce per panel open.\n' >"$T/take"
expect "record a take" 0 bash "$CHS" take "$CD" CH1 accept <"$T/take"
has "the take sits above the outcome" "$CD" "- **Take:** *Recommend accept.* The handler is registered once per panel open."
expect "a take a minor one can't take" 1 bash "$CHS" take "$CD" CH3 rebut <"$T/take"
expect "a second take replaces the first" 0 bash "$CHS" take "$CD" CH1 rebut <"$T/take"
[ "$(grep -c 'Take:' "$CD")" = 1 ] && ok "one take line" || bad "one take line" "$(grep 'Take:' "$CD")"
bash "$CHS" show "$CD" CH1 >"$T/out"
has "show: the recommended option" "$T/out" "option	rebut	Rebut	The plan stands. Your reason is recorded.	1	1"
has "show: a joined field" "$T/out" "why	The handler is registered twice when the panel is reopened, so the save can run twice for one change."
has "show: the state" "$T/out" "state	open"
expect "rebut needs a reason" 1 bash "$CHS" decide "$CD" CH2 rebut
expect "rebut with a reason" 0 bash "$CHS" decide "$CD" CH2 rebut --note "A toast already shows it"
has "rebutted, with the reason" "$CD" ": A toast already shows it"
has "the row follows" "$CD" "| CH2 | Requirements | significant | R3 / R4 | Rebutted |"
expect "a blocking one can't be dismissed" 1 bash "$CHS" decide "$CD" CH1 dismiss
expect "a minor one can't be deferred" 1 bash "$CHS" decide "$CD" CH3 defer
expect "dismiss a minor one" 0 bash "$CHS" decide "$CD" CH3 dismiss
has "dismissed" "$CD" "minor, not taken up"
FI="$CF/.tt/Ch - Plan/research/fi-notes.md"
expect "defer" 0 bash "$CHS" decide "$CD" CH1 defer --note "after the release"
has "a deferred one is noted for the ideas list" "$FI" "- CH1 (deferred "
has "and its resolution says so" "$CD" ": deferred to the ideas list: after the release"
has "with its title and note" "$FI" "A repeated trigger is not covered — after the release"
expect "change a decision: accept" 0 bash "$CHS" decide "$CD" CH1 accept --note "make the save idempotent"
hasnt "the deferral note goes" "$FI" "- CH1 (deferred "
has "accepted, to apply" "$CD" "- **Resolution:** To apply: make the save idempotent"
bash "$CHS" status "$CD" >"$T/out"; has "one to apply" "$T/out" "apply=1"
expect "applied needs the IDs" 1 bash "$CHS" applied "$CD" CH1 ""
expect "applied" 0 bash "$CHS" applied "$CD" CH1 "R2 reworded; new R7"
has "the resolution names the IDs" "$CD" ": R2 reworded; new R7"
expect "an applied one can't be re-decided" 1 bash "$CHS" decide "$CD" CH1 rebut --note x
expect "applied twice is refused" 1 bash "$CHS" applied "$CD" CH1 "again"
expect "the decided document checks" 0 bash "$CHS" check "$CD"
expect "an unknown challenge" 1 bash "$CHS" decide "$CD" CH99 accept
expect "a missing document" 2 bash "$CHS" list "$CF/none.md"
sed 's/| CH3 | Requirements | minor | R1 | Dismissed |/| CH3 | Requirements | minor | R1 | Open |/' "$CD" >"$CF/bad.md"
expect "check finds a row out of step" 1 bash "$CHS" check "$CF/bad.md"
has "says which" "$T/out" "CH3: At a glance says"
# CRLF and a BOM are kept
mkdir -p "$T/chcr"; CR="$T/chcr/Cr - Challenges.md"
{ printf '\357\273\277'; tr -d '\r' <"$root/tools/fixtures/challenges/Ch - Challenges.md" | sed 's/$/\r/'; } >"$CR"
expect "append to a CRLF document" 0 bash "$CHS" append "$CR" "$CSET"
expect "decide in a CRLF document" 0 bash "$CHS" decide "$CR" CH2 accept
[ "$(tr -cd '\r' <"$CR" | wc -c | tr -d ' ')" = "$(wc -l <"$CR" | tr -d ' ')" ] && ok "CRLFs kept" || bad "CRLFs kept"
[ "$(head -c 3 "$CR" | od -An -tx1 | tr -d ' \n')" = efbbbf ] && ok "the BOM is kept" || bad "the BOM is kept"
[ "$(grep -c $'^\357\273\277' "$CR")" = 1 ] && ok "only one BOM" || bad "only one BOM"
# a lock left by a crash is taken over; a fresh one waits, then gives up
mkdir "$T/chcr/.Cr - Challenges.md.lock"; touch -d '5 minutes ago' "$T/chcr/.Cr - Challenges.md.lock"
expect "an old lock is taken over" 0 bash "$CHS" decide "$CR" CH3 dismiss
[ ! -d "$T/chcr/.Cr - Challenges.md.lock" ] && ok "the lock is released" || bad "the lock is released"

echo "# proposals.sh"
PRS="$S/proposals.sh"
PF="$T/prf"; mkdir -p "$PF"; cp "$root/tools/fixtures/proposals/"* "$PF/"
PD="$PF/Pr - Tech Proposals.md"
expect "a document in the template's layout checks" 0 bash "$PRS" check "$PD"
expect "add two proposals" 0 bash "$PRS" add "$PD" "$PF/P2.md" "$PF/P3.md"
has "says which" "$T/out" "added P2 P3"
has "an At a glance row, with the recommendation" "$PD" "| P2 | Where does a failed save go? | Blocking decision | Open | A: Show the error | — |"
hasnt "the end marker is dropped" "$PD" "<!-- tt:end -->"
hasnt "Last updated moves on" "$PD" "- **Last updated:** 2026-11-01 10:00"
expect "the same part twice is refused" 1 bash "$PRS" add "$PD" "$PF/P2.md"
printf '## P9 — x\n\n| | |\n|---|---|\n| **Status** | Decided |\n| **Type** | Approach |\n\n<!-- tt:end -->\n' >"$PF/bad.md"
expect "a part that isn't a new proposal is refused" 1 bash "$PRS" add "$PD" "$PF/bad.md"
expect "the document still checks" 0 bash "$PRS" check "$PD"
bash "$PRS" status "$PD" >"$T/out"; has "one open" "$T/out" "open=1"; has "two done" "$T/out" "done=2"
bash "$PRS" show "$PD" P2 >"$T/out"
has "show: the question" "$T/out" "context	A save can fail on a full disk. Should the error be shown, or the save retried until it works?"
has "show: the recommended option, with its line, benefit and risk" "$T/out" "option	A	Show the error	A toast says the save failed. Benefit: Nothing is lost without a word. Risk: One more message	1	0"
has "show: something else needs words" "$T/out" "option	other	Something else"
hasnt "show: an Open one can't be left" "$T/out" "option	leave"
expect "a Default applied one waits only once asked" 0 bash "$PRS" ask "$PD" P3
bash "$PRS" list --tsv "$PD" >"$T/out"; has "asked: open" "$T/out" "P3	Review item	Default applied	open"
expect "an Open one can't be asked" 1 bash "$PRS" ask "$PD" P2
expect "leave a Default applied one" 0 bash "$PRS" decide "$PD" P3 leave
hasnt "the asked line goes" "$PD" "**Asked:**"
has "and what was applied stays" "$PD" "**Applied for now:** Option A"
expect "an Open one can't be left" 1 bash "$PRS" decide "$PD" P2 leave
expect "an option it doesn't have" 1 bash "$PRS" decide "$PD" P2 Z
expect "other needs words" 1 bash "$PRS" decide "$PD" P2 other
expect "decide" 0 bash "$PRS" decide "$PD" P2 B --note "less noise" --by Sam
has "the status" "$PD" "| **Status** | Decided "
has "the chosen column" "$PD" "| | A: Show the error (Recommended) | B: Retry quietly (Chosen) | C: Both |"
has "the chosen heading line" "$PD" "- **Chosen:** Option B: Retry quietly"
has "who" "$PD" "- **By / when:** Sam, "
has "why" "$PD" "- **Why:** less noise"
has "not chosen" "$PD" "- **Not chosen:** A: Show the error · C: Both"
has "to apply" "$PD" "- **Applied:** not yet"
has "the row follows" "$PD" "| P2 | Where does a failed save go? | Blocking decision | Decided | A: Show the error | B: Retry quietly |"
expect "change it before it is applied" 0 bash "$PRS" decide "$PD" P2 A
has "the mark moves" "$PD" "| | A: Show the error (Recommended) (Chosen) | B: Retry quietly | C: Both |"
[ "$(grep -c 'Chosen:\*\*' "$PD")" = 2 ] && ok "one Decision per proposal" || bad "one Decision per proposal" "$(grep 'Chosen:' "$PD")"
git init -q "$(dirname "$PD")"; git -C "$(dirname "$PD")" config user.name Claude
expect "decide without a name" 0 bash "$PRS" decide "$PD" P2 A
has "never the Git user" "$PD" "- **By / when:** the engineer, "
expect "applied" 0 bash "$PRS" applied "$PD" P2
hasnt "the applied line goes" "$PD" "**Applied:** not yet"
expect "a decided one is superseded, not decided again" 1 bash "$PRS" decide "$PD" P2 B
expect "applied twice is refused" 1 bash "$PRS" applied "$PD" P2
expect "other, with words" 0 bash "$PRS" decide "$PD" P3 other --note "make it a setting after all"
has "other is recorded" "$PD" "- **Chosen:** Other: make it a setting after all"
bash "$PRS" list --tsv "$PD" >"$T/out"; has "other waits to be settled" "$T/out" "P3	Review item	Default applied	apply"
expect "supersede" 0 bash "$PRS" supersede "$PD" P1 P2
has "superseded" "$PD" "| **Status** | Superseded by P2 ("
expect "supersede by a proposal that isn't there" 1 bash "$PRS" supersede "$PD" P2 P9
expect "the decided document checks" 0 bash "$PRS" check "$PD"
sed 's/| P2 | Where does a failed save go? | Blocking decision | Decided |/| P2 | Where does a failed save go? | Blocking decision | Open |/' "$PD" >"$PF/bad - Tech Proposals.md"
expect "check finds a row out of step" 1 bash "$PRS" check "$PF/bad - Tech Proposals.md"
has "says which" "$T/out" "P2: At a glance says"
# CRLF and a BOM are kept, and a "|" inside a [[link|label]] stays in its cell
mkdir -p "$T/prcr"; PCR="$T/prcr/Cr - Tech Proposals.md"
{ printf '\357\273\277'; tr -d '\r' <"$root/tools/fixtures/proposals/Pr - Tech Proposals.md" | sed 's/$/\r/'; } >"$PCR"
sed 's/| \*\*Decides\*\* | CD1 |/| **Decides** | [[Cr - Tech Plan#^cd1|CD1]] |/' "$PF/P2.md" >"$T/prcr/P2.md"
expect "add to a CRLF document" 0 bash "$PRS" add "$PCR" "$T/prcr/P2.md"
expect "decide in a CRLF document" 0 bash "$PRS" decide "$PCR" P2 C
[ "$(tr -cd '\r' <"$PCR" | wc -c | tr -d ' ')" = "$(wc -l <"$PCR" | tr -d ' ')" ] && ok "CRLFs kept" || bad "CRLFs kept"
[ "$(head -c 3 "$PCR" | od -An -tx1 | tr -d ' \n')" = efbbbf ] && ok "the BOM is kept" || bad "the BOM is kept"
bash "$PRS" show "$PCR" P2 >"$T/out"; has "a link with a label is read whole" "$T/out" "decides	[[Cr - Tech Plan#^cd1|CD1]]"
# an older document, not in the template's layout, is read without harm
printf '# Old: Tech Proposals\n\n## At a glance\n| # | Question | Status | Decides |\n|---|---|---|---|\n| P1 | Q? | Decided | CD1 |\n\n## P1 — Q?\n**Decides:** CD1 · **Status:** Decided\n\nText.\n' >"$PF/Old - Tech Proposals.md"
bash "$PRS" status "$PF/Old - Tech Proposals.md" >"$T/out"; has "an older document: nothing waits" "$T/out" "open=0"

echo "# questions.sh"
QS="$S/questions.sh"
QF="$T/qf"; QL="$QF/.tt/Qa - Questions/validation-WU3.md"
expect "init a list" 0 bash "$QS" init "$QL" --title "Qa: WU3 engineer checks" --for "the Task Status, WU3" --feature Qa
has "with its title" "$QL" "# Qa: WU3 engineer checks"
expect "init twice is refused" 1 bash "$QS" init "$QL" --title x
expect "init needs a title" 1 bash "$QS" init "$QF/other.md"
printf '%s\n' 'title: The panel shows a toast on a failed save' 'ref: WU3 check 2' 'context: Fill the disk, then save.' \
	'  You should see: "Couldn'"'"'t save".' 'take: The toast code is in src/greet.sh:1.' \
	'option: passed | Passed | It showed as described | recommended' 'option: failed | Failed | Say what you saw | note' '---' \
	'title: Pick a colour' 'option: A | Red: warm | Like a stop sign' 'option: B | Blue | Calm' >"$T/qspec"
expect "add two questions" 0 bash "$QS" add "$QL" <"$T/qspec"
has "numbered" "$T/out" "added Q1 Q2"
has "the context keeps its lines" "$QL" '  You should see: "Couldn'"'"'t save".'
has "an option, marked" "$QL" "  - **passed** — Passed: It showed as described *(recommended)*"
has "a needs-a-note option" "$QL" "  - **failed** — Failed: Say what you saw *(needs a note)*"
has "a colon in a title is kept apart from the detail" "$QL" "  - **A** — Red - warm: Like a stop sign"
printf 'title: One option\noption: a | A\n' >"$T/qbad"
expect "one option is refused" 1 bash "$QS" add "$QL" <"$T/qbad"
printf 'title: Two picks\noption: a | A | x | recommended\noption: b | B | y | recommended\n' >"$T/qbad"
expect "two recommended is refused" 1 bash "$QS" add "$QL" <"$T/qbad"
printf 'title: Odd\nwhat: x\noption: a | A\noption: b | B\n' >"$T/qbad"
expect "an unknown field is refused" 1 bash "$QS" add "$QL" <"$T/qbad"
expect "the list checks" 0 bash "$QS" check "$QL"
bash "$QS" show "$QL" Q1 >"$T/out"
has "show: the context, joined" "$T/out" 'context	Fill the disk, then save. / You should see: "Couldn'"'"'t save".'
has "show: the ref" "$T/out" "ref	WU3 check 2"
has "show: an option" "$T/out" "option	failed	Failed	Say what you saw	0	1"
has "show: the list it is in" "$T/out" "list	Qa: WU3 engineer checks"
expect "a needs-a-note option without one" 1 bash "$QS" decide "$QL" Q1 failed
expect "an option it doesn't have" 1 bash "$QS" decide "$QL" Q1 nope
expect "decide" 0 bash "$QS" decide "$QL" Q1 failed --note "no toast, a beep"
has "the decision, with its title" "$QL" "- **Decision:** failed (Failed)"
has "the note" "$QL" "- **Note:** no toast, a beep"
has "the list's status follows" "$QL" "- **Decided:** 1 of 2"
expect "change it" 0 bash "$QS" decide "$QL" Q1 passed
bash "$QS" list --tsv "$QL" >"$T/out"; has "list: decided, to apply" "$T/out" "Q1	apply	passed	WU3 check 2	The panel shows a toast on a failed save"
expect "applied needs a decision" 1 bash "$QS" applied "$QL" Q2
expect "applied" 0 bash "$QS" applied "$QL" Q1 "check 2 passed"
has "applied, with how" "$QL" ": check 2 passed"
expect "an applied one can't be decided again" 1 bash "$QS" decide "$QL" Q1 failed --note x
expect "decide the other" 0 bash "$QS" decide "$QL" Q2 B
expect "and apply it" 0 bash "$QS" applied "$QL" Q2
has "every one done: the list is Done" "$QL" "- **Status:** Done"
ls "$QF/.tt/Qa - Questions/" | grep -q 'model\|tmp' && bad "no temp files left" "$(ls -a "$QF/.tt/Qa - Questions/")" || ok "no temp files left"
# CRLF and a BOM are kept
QC="$QF/.tt/Qa - Questions/crlf.md"; bash "$QS" init "$QC" --title Crlf >/dev/null
{ printf '\357\273\277'; sed 's/$/\r/' "$QC"; } >"$QC.x" && mv "$QC.x" "$QC"
expect "add to a CRLF list" 0 bash "$QS" add "$QC" <"$T/qspec"
[ "$(tr -cd '\r' <"$QC" | wc -c | tr -d ' ')" = "$(wc -l <"$QC" | tr -d ' ')" ] && ok "CRLFs kept" || bad "CRLFs kept"
[ "$(head -c 3 "$QC" | od -An -tx1 | tr -d ' \n')" = efbbbf ] && ok "the BOM is kept" || bad "the BOM is kept"
# decide.sh finds the lists
expect "pending in a folder with a list" 0 bash "$DEC" pending --tsv "$QF"
has "pending: a question, with its list and ref" "$T/out" "$QC	question	Q1	open	Crlf	WU3 check 2	The panel shows a toast on a failed save"
expect "set a question through decide.sh" 0 bash "$DEC" set "$QC" Q2 A
has "recorded" "$QC" "- **Decision:** A (Red - warm)"
expect "show a question through decide.sh" 0 bash "$DEC" show "$QC" Q1; has "with its options" "$T/out" "option	passed"

echo "# decide.sh"
expect "mode is chat by default" 0 env -u TT_DECIDE bash "$DEC" mode; has "chat" "$T/out" "chat"
TT_DECIDE=elsewhere expect "mode elsewhere" 0 bash "$DEC" mode; has "elsewhere" "$T/out" "elsewhere"
TT_DECIDE=nonsense expect "an unknown mode is chat" 0 bash "$DEC" mode; has "falls back to chat" "$T/out" "chat"
DF="$T/decf"; mkdir -p "$DF" "$T/empty"; cp "$root/tools/fixtures/challenges/Ch - Challenges.md" "$DF/"
DD="$DF/Ch - Challenges.md"; bash "$CHS" append "$DD" "$CSET" >/dev/null
expect "pending" 0 bash "$DEC" pending --tsv "$DF"
has "pending: one row per open item" "$T/out" "$DD	challenge	CH1	open	Requirements	blocking	A repeated trigger is not covered"
expect "set through decide.sh" 0 bash "$DEC" set "$DD" CH1 accept
expect "set passes the note" 0 bash "$DEC" set "$DD" CH2 rebut --note "no need"
expect "set refuses what the writer refuses" 1 bash "$DEC" set "$DD" CH3 rebut
bash "$DEC" status "$DF" >"$T/out"
has "status: open" "$T/out" "open=1"; has "status: apply" "$T/out" "apply=1"; has "status: docs" "$T/out" "docs=1"
bash "$DEC" pending --tsv "$DF" >"$T/out"; hasnt "a done item is not pending" "$T/out" "CH2"
expect "show through decide.sh" 0 bash "$DEC" show "$DD" CH3; has "show lists the options" "$T/out" "option	dismiss"
expect "not a decision document" 2 bash "$DEC" show "$BD" CH1
expect "an empty folder has nothing pending" 0 bash "$DEC" status "$T/empty"; has "nothing open" "$T/out" "open=0"
bash "$CHS" decide "$DD" CH3 accept >/dev/null
cp "$root/tools/fixtures/proposals/Pr - Tech Proposals.md" "$DF/Ch - Tech Proposals.md"
bash "$S/proposals.sh" add "$DF/Ch - Tech Proposals.md" "$root/tools/fixtures/proposals/P2.md" >/dev/null
bash "$DEC" pending --tsv "$DF" >"$T/out"
has "pending: a proposal" "$T/out" "$DF/Ch - Tech Proposals.md	proposal	P2	open	Blocking decision	blocking	Where does a failed save go?"
expect "set a proposal through decide.sh" 0 bash "$DEC" set "$DF/Ch - Tech Proposals.md" P2 A --note "a toast is enough"
has "the proposal is decided" "$DF/Ch - Tech Proposals.md" "- **Why:** a toast is enough"

echo "# plans-repo.sh"
# The scripts are copied out of this repository, or they would look beside it too
P="$T/a plugin/tatty-common"; mkdir -p "$T/a plugin"; cp -R "$C" "$P"; PR="$P/scripts/plans-repo.sh"
B="$T/side by side"
# checkout <folder> <origin>: an empty checkout with that origin
checkout() { git init -q "$1" && git -C "$1" remote add origin "$2"; }
# from <name> <folder> <exit code> <output> [<argument>]: exactly that is printed, by
# plans-repo.sh started in the folder
from() {
	local n=$1 d=$2 rc=$3 want=$4; shift 4
	expect "$n" "$rc" in_dir "$d" env -u TATTY_PLANS_REPO bash "$PR" "$@"
	[ "$(cat "$T/out")" = "$want" ] && ok "  and prints just that" || bad "  and prints just that" "$(cat "$T/out")"
}
none="plans-repo.sh: there is no plans repository in this Claude project. Its name has to end in -plans; add it to the project's repositories"
checkout "$B/recipe-app" https://github.com/kim/recipe-app.git; mkdir "$B/recipe-app/src"
from "none, from the code" "$B/recipe-app" 2 "$none"
from "none, from the folder around it" "$B" 2 "$none"
checkout "$B/recipe-app-plans" https://github.com/acme/recipe-app-plans; mkdir "$B/recipe-app-plans/Acme"
it="acme/recipe-app-plans	$B/recipe-app-plans"
from "from the code" "$B/recipe-app" 0 "$it"
from "from a folder in the code" "$B/recipe-app/src" 0 "$it"
from "from the plans" "$B/recipe-app-plans" 0 "$it"
from "from the folder that holds both" "$B" 0 "$it"
from "from somewhere else" "$T/empty" 2 "$none"
mkdir -p "$T/around/tatty"; cp -R "$P" "$T/around/tatty/"; checkout "$T/around/tatty" https://github.com/acme/tatty; checkout "$T/around/tatty-plans" https://github.com/acme/tatty-plans
expect "beside the script" 0 in_dir "$T/empty" env -u TATTY_PLANS_REPO bash "$T/around/tatty/tatty-common/scripts/plans-repo.sh"; has "  prints that one" "$T/out" "acme/tatty-plans	$T/around/tatty-plans"
from "the folder's own repository" "$B" 0 "$it" "$B/recipe-app-plans/Acme"
from "whatever its name is" "$B/recipe-app-plans" 0 "kim/recipe-app	$B/recipe-app" "$B/recipe-app/src"
expect "a folder outside a checkout" 2 env -u TATTY_PLANS_REPO bash "$PR" "$T/empty"; has "  says so" "$T/out" "not in a Git checkout"
expect "a folder that isn't there" 2 bash "$PR" "$B/gone"; expect "two folders" 2 bash "$PR" "$B" "$B"; expect "an empty name" 2 bash "$PR" ""
for a in https://github.com/acme/recipe-app-plans/ https://github.com/acme/recipe-app-plans.git/ git@github.com:acme/recipe-app-plans.git ssh://git@github.com:22/acme/recipe-app-plans http://name@127.0.0.1:4000/git/acme/recipe-app-plans; do
	git -C "$B/recipe-app-plans" remote set-url origin "$a"; from "the address $a" "$B/recipe-app" 0 "$it"
done
for a in "$T/acme/recipe-app-plans" "file://$T/acme/recipe-app-plans" ../recipe-app-plans https://github.com/recipe-app-plans; do
	git -C "$B/recipe-app-plans" remote set-url origin "$a"; from "no address: ${a#"$T"}" "$B/recipe-app" 2 "$none"
done
expect "nor for its own folder" 2 env -u TATTY_PLANS_REPO bash "$PR" "$B/recipe-app-plans"; has "  says so" "$T/out" "its origin is not an address"
git -C "$B/recipe-app-plans" remote set-url origin https://github.com/Acme/Recipe-App-PLANS
from "in capitals" "$B/recipe-app" 0 "Acme/Recipe-App-PLANS	$B/recipe-app-plans"
checkout "$B/same again" git@github.com:acme/recipe-app-plans.git
from "the same one twice" "$B/recipe-app-plans" 0 "Acme/Recipe-App-PLANS	$B/recipe-app-plans"
checkout "$B/chess" https://github.com/zoe/chess-plans.git
git -C "$B/recipe-app-plans" remote set-url origin https://github.com/acme/recipe-app-plans
from "more than one" "$B/recipe-app" 1 "plans-repo.sh: there is more than one plans repository: acme/recipe-app-plans, zoe/chess-plans. Keep one in this Claude project"
from "a folder's own, with more than one" "$B" 0 "$it" "$B/recipe-app-plans"
expect "the variable wins" 0 in_dir "$B" env TATTY_PLANS_REPO=zoe/chess-plans bash "$PR"; has "  with its checkout" "$T/out" "zoe/chess-plans	$B/chess"
expect "also for one that isn't here" 0 in_dir "$B" env TATTY_PLANS_REPO=acme/other bash "$PR"; has "  without a checkout" "$T/out" "acme/other	-"
expect "against a folder of another one" 2 env TATTY_PLANS_REPO=zoe/chess-plans bash "$PR" "$B/recipe-app-plans"; has "  names the one" "$T/out" "zoe/chess-plans"; has "  and the other" "$T/out" "acme/recipe-app-plans"
expect "with a folder of the same one" 0 env TATTY_PLANS_REPO=ACME/recipe-app-plans bash "$PR" "$B/recipe-app-plans"

echo "# save-plan.sh"
SP="$S/save-plan.sh"
G="$T/plans"; mkdir -p "$G"
git init -q --bare -b main "$G/origin.git"
# clone <name>: a checkout of the stand-in plans repository
clone() { git clone -q "$G/origin.git" "$G/$1" 2>/dev/null && git -C "$G/$1" config user.email t@t && git -C "$G/$1" config user.name t && git -C "$G/$1" config core.autocrlf false; }
# plan <checkout> <product/feature> <status> [<line>] [<identifier>]: write a
# plan. Its identifier is the one the folder's name starts with, if it has one.
# Its owner is robin, or what PLAN_OWNER says. An empty PLAN_OWNER leaves the line
# out.
plan() {
	local id=${5:-} owner=${PLAN_OWNER-robin}
	[ -n "$id" ] || id=$(printf '%s\n' "${2#*/}" | sed -n 's/^\([A-Z]*-[0-9]*\) .*/\1/p')
	mkdir -p "$G/$1/$2" && printf '# %s\n\n- **Status:** %s\n%s\n%s%s\n' "${2#*/}" "$3" "${id:+- **ID:** $id}" "${owner:+- **Owner:** $owner
}" "${4:-Text.}" >"$G/$1/$2/${2#*/} - Tech Plan.md"
}
# on_main <path>: the file as it is on main of the stand-in
on_main() { git -C "$G/origin.git" show "main:$1" 2>/dev/null; }
clone a; git -C "$G/a" symbolic-ref HEAD refs/heads/main
plan a "Acme/Big Map" "Draft (not signed off)"; plan a Acme/Chat "Draft"
git -C "$G/a" add . && git -C "$G/a" commit -qm init && git -C "$G/a" push -q origin main 2>/dev/null
clone b
plan a "Acme/Big Map" "Draft (not signed off) · **Stage:** Scope" "Saved once."; echo new >"$G/a/Acme/Big Map/extra.md"
plan a Acme/Chat "Draft" "Not saved."; echo staged >"$G/a/Acme/Chat/staged.md"; git -C "$G/a" add "Acme/Chat/staged.md"
expect "a normal save" 0 bash "$SP" "$G/a/Acme/Big Map/" "Big Map: scope"
on_main "Acme/Big Map/Big Map - Tech Plan.md" >"$T/out"; has "it reached main" "$T/out" "Saved once."
[ "$(on_main "Acme/Big Map/extra.md")" = new ] && ok "with its new file" || bad "with its new file"
[ "$(git -C "$G/origin.git" log -1 --format=%s main)" = "Big Map: scope" ] && ok "with the message" || bad "with the message"
on_main "Acme/Chat/Chat - Tech Plan.md" >"$T/out"; hasnt "another feature's change is not saved" "$T/out" "Not saved."
[ "$(git -C "$G/a" status --porcelain)" = " M \"Acme/Chat/Chat - Tech Plan.md\"
A  Acme/Chat/staged.md" ] && ok "and is left as it was" || bad "and is left as it was" "$(git -C "$G/a" status --porcelain)"
expect "nothing to save" 0 bash "$SP" "$G/a/Acme/Big Map" "again"; has "says so" "$T/out" "nothing to save"
[ "$(git -C "$G/origin.git" rev-list --count main)" = 2 ] && ok "and adds no commit" || bad "and adds no commit"
plan a "Acme/Big Map" "Approved"
expect "a wrong status" 1 bash "$SP" "$G/a/Acme/Big Map" x; has "names the status" "$T/out" "but is: Approved"
plan a "Acme/Big Map" "Drafted"; expect "a status that only begins like one" 1 bash "$SP" "$G/a/Acme/Big Map" x
# whole <line>: what a finished plan holds below its header. The line comes first.
whole() { printf '%s\n' "${1:-}" "" "## In short" "Trips on a map. (R1)" "" "## Requirements" "- **R1:** The map shows every trip. ^r1" "- **R2:** The map can be moved. ^r2" "" "## Implementation Plan" "" "### §1. Draw it" "**Files:**" '- new `src/{map, tiles}.js`: the map' "" "**Done when:**" "- Every trip is on the map. (R1–R2)" "" "## Affected Files" "| File | Status | Area |" "|---|---|---|" '| `src/map.js` | new | Map |' '| `src/tiles.js` | new | Map |' '| `src/old.js` | **unchanged** | Map |'; }
so="Signed off 2026-01-02 · **Revision:** 1"
plan a "Acme/Big Map" "$so"
expect "a sign-off of a plan with faults" 1 bash "$SP" "$G/a/Acme/Big Map" x; has "names them" "$T/out" "- the plan has no steps"
[ -z "$(git -C "$G/a" log origin/main..HEAD --format=%s)" ] && ok "and commits nothing" || bad "and commits nothing"
plan a "Acme/Big Map" "$so" "$(whole)"
expect "a signed-off plan, from inside its folder" 0 in_dir "$G/a/Acme/Big Map" bash "$SP" . "Big Map: signed off"

echo "# plan-check.sh"
MP="$G/a/Acme/Big Map/Big Map - Tech Plan.md"; cp "$MP" "$T/good.md"
# fault <name> <sed script> <line>: the good plan, edited, has exactly this finding
fault() {
	sed "$2" "$T/good.md" >"$MP"; bash "$S/plan-check.sh" "$G/a/Acme/Big Map" >"$T/out" 2>&1
	local rc=$?; case "$3" in look*) want=0 ;; *) want=1 ;; esac
	[ "$rc $(cat "$T/out")" = "$want $3" ] && ok "$1" || bad "$1" "exit $rc: $(cat "$T/out")"
}
expect "a plan without faults" 0 bash "$S/plan-check.sh" "$G/a/Acme/Big Map"; [ ! -s "$T/out" ] && ok "prints nothing" || bad "prints nothing" "$(cat "$T/out")"
fault "no block id" 's/ ^r1$//' "problem	R1 has no block id at its end (line $(grep -n 'R1:' "$MP" | cut -d: -f1)); ids.sh anchor --fix adds it"
fault "an ID that nothing defines" 's/on a map. (R1)/on a map. (R1, C4)/' "problem	C4 is cited but not defined (line $(grep -n 'on a map' "$MP" | cut -d: -f1))"
fault "a unit of another feature" 's/on a map. (R1)/on a map, after ABC-2\/WU3. (R1)/' "look	WU3 is cited but not defined (line $(grep -n 'on a map' "$MP" | cut -d: -f1))"
fault "a check that cites nothing" 's/on the map. (R1–R2)/on the map./' "problem	the check §1 #1 cites no ID
look	no check cites R1
look	no check cites R2"
fault "a requirement that no check cites" 's/(R1–R2)/(R1)/' "look	no check cites R2"
fault "a step without checks" '/^- Every trip/d; /^\*\*Done when/d' "problem	§1 has no \"Done when\" check
look	no check cites R1
look	no check cites R2"
fault "a file that the table leaves out" '/src\/tiles.js. |/d' "problem	src/tiles.js is in §1 but not in Affected Files"
fault "a file that no step names" 's/| \*\*unchanged\*\*/| changed/' "problem	src/old.js is in Affected Files but in no step"
fault "no summary" 's/^Trips on.*/_(written at sign-off)_/' "problem	In short is not written yet"
fault "the draft's table" 's/^## In short/**Stages** (draft only; removed at sign-off)\n\n&/' "problem	the Stages table of the draft is still there"
cp "$T/good.md" "$MP"
cp "$root/tools/fixtures/proposals/Pr - Tech Proposals.md" "$G/a/Acme/Big Map/Big Map - Tech Proposals.md"
cp "$root/tools/fixtures/challenges/Ch - Challenges.md" "$G/a/Acme/Big Map/Big Map - Challenges.md"
bash "$S/proposals.sh" add "$G/a/Acme/Big Map/Big Map - Tech Proposals.md" "$root/tools/fixtures/proposals/P2.md" >/dev/null
bash "$S/challenges.sh" append "$G/a/Acme/Big Map/Big Map - Challenges.md" "$root/tools/fixtures/challenges/requirements.md" >/dev/null
expect "undecided items" 1 bash "$S/plan-check.sh" "$G/a/Acme/Big Map"
has "a proposal" "$T/out" "the proposal has no decision yet"; has "a challenge" "$T/out" "the challenge has no decision yet"
rm "$G/a/Acme/Big Map/Big Map - "{Tech\ Proposals,Challenges}.md
expect "a folder without a plan" 2 bash "$S/plan-check.sh" "$G/a/Acme"
expect "no commit to check references at" 2 bash "$S/plan-check.sh" "$G/a/Acme/Big Map" --repo "$T/repo"
sed "s/^- \*\*Owner.*/&\n- **Base branch:** \`main\` · **Verified against:** \`main\` @ \`$(git -C "$T/repo" rev-parse --short HEAD)\` on 2026-01-02/; s/^Trips on a map/& like \`src\/gone.js\`/" "$T/good.md" >"$MP"
expect "references with --repo" 0 bash "$S/plan-check.sh" "$G/a/Acme/Big Map" --repo "$T/repo"; has "one that isn't there" "$T/out" "look	src/gone.js: MISSING"
cp "$T/good.md" "$MP"

echo "# save-plan.sh, continued"
mkdir -p "$G/a/Acme/None"; expect "a folder with no plan" 1 bash "$SP" "$G/a/Acme/None" x
expect "a product folder" 2 bash "$SP" "$G/a/Acme" x
expect "a folder outside a checkout" 2 env GIT_CEILING_DIRECTORIES="$(dirname "$T")" bash "$SP" "$T/draft" x
expect "no message" 2 bash "$SP" "$G/a/Acme/Big Map"
git -C "$G/a" checkout -q -b other; expect "another branch" 2 bash "$SP" "$G/a/Acme/Big Map" x; git -C "$G/a" checkout -q main
# b has not seen a's saves, so its first push is refused
plan b "Acme/ACM-1 Notes" "Draft" "From b."; echo mine >"$G/b/loose.txt"; plan b Acme/Chat "Draft" "Loose edit."
expect "a save after another thread's" 0 bash "$SP" "$G/b/Acme/ACM-1 Notes" "Notes: start"
on_main "Acme/ACM-1 Notes/ACM-1 Notes - Tech Plan.md" >"$T/out"; has "it reached main too" "$T/out" "From b."
on_main "Acme/Big Map/Big Map - Tech Plan.md" >"$T/out"; has "the other save is still there" "$T/out" "Signed off"
has "changed files here are left alone" "$G/b/Acme/Chat/Chat - Tech Plan.md" "Loose edit."
[ "$(git -C "$G/b" rev-parse HEAD)" = "$(git -C "$G/origin.git" rev-parse main)" ] && ok "the checkout matches main" || bad "the checkout matches main"
[ "$(git -C "$G/b" worktree list | wc -l | tr -d ' ')" = 1 ] && ok "no worktree left behind" || bad "no worktree left behind"
# Two saves at the same moment. The hook holds each first push until both have
# started, so neither thread can have seen the other's save.
git -C "$G/a" checkout -q -- . && git -C "$G/a" pull -q origin main 2>/dev/null
# hold <checkout> <checkout>: make their next pushes wait for each other
held=0
hold() {
	local c
	held=$((held + 1)); mkdir "$G/held-$held"
	for c in "$1" "$2"; do
		printf '#!/bin/sh\ncd "%s"\n[ -e %s ] && exit 0\n: >%s\ni=0\nwhile [ ! -e %s ] || [ ! -e %s ]; do i=$((i + 1)); [ $i -gt 100 ] && exit 1; sleep 0.1; done\n' "$G/held-$held" $c $c $1 $2 >"$G/$c/.git/hooks/pre-push"
		chmod +x "$G/$c/.git/hooks/pre-push"
	done
}
hold a b
plan a "Acme/Big Map" "Draft" "At once, a."; plan b "Acme/ACM-1 Notes" "Draft" "At once, b."
bash "$SP" "$G/a/Acme/Big Map" "at once a" >"$T/out.a" 2>&1 & pa=$!
bash "$SP" "$G/b/Acme/ACM-1 Notes" "at once b" >"$T/out.b" 2>&1 & pb=$!
wait $pa && ok "two saves at once: the first succeeds" || bad "two saves at once: the first succeeds" "$(cat "$T/out.a")"
wait $pb && ok "two saves at once: the second succeeds" || bad "two saves at once: the second succeeds" "$(cat "$T/out.b")"
[ -e "$G/held-1/a" ] && [ -e "$G/held-1/b" ] && ok "they did overlap" || bad "they did overlap"
on_main "Acme/Big Map/Big Map - Tech Plan.md" >"$T/out"; has "the first is on main" "$T/out" "At once, a."
on_main "Acme/ACM-1 Notes/ACM-1 Notes - Tech Plan.md" >"$T/out"; has "the second is on main" "$T/out" "At once, b."
rm "$G/a/.git/hooks/pre-push" "$G/b/.git/hooks/pre-push"
# A real conflict: both change the same line
clone c; clone d
plan c "Acme/ACM-1 Notes" "Draft" "From c."; plan d "Acme/ACM-1 Notes" "Draft" "From d."
expect "the first of two edits to one line" 0 bash "$SP" "$G/c/Acme/ACM-1 Notes" "c"
expect "a conflict" 1 bash "$SP" "$G/d/Acme/ACM-1 Notes" "d"
has "names the file" "$T/out" "Acme/ACM-1 Notes/ACM-1 Notes - Tech Plan.md"
on_main "Acme/ACM-1 Notes/ACM-1 Notes - Tech Plan.md" >"$T/out"; has "main keeps the first" "$T/out" "From c."
has "the second is still here" "$G/d/Acme/ACM-1 Notes/ACM-1 Notes - Tech Plan.md" "From d."
[ -z "$(git -C "$G/d" status --porcelain)" ] && [ "$(git -C "$G/d" worktree list | wc -l | tr -d ' ')" = 1 ] && ok "no rebase left half done" || bad "no rebase left half done"
git -C "$G/d" rebase origin/main >/dev/null 2>&1; plan d "Acme/ACM-1 Notes" "Draft" "From c and d."
git -C "$G/d" add . && GIT_EDITOR=true git -C "$G/d" rebase --continue >/dev/null 2>&1
expect "saving again once it is settled" 0 bash "$SP" "$G/d/Acme/ACM-1 Notes" "d"
on_main "Acme/ACM-1 Notes/ACM-1 Notes - Tech Plan.md" >"$T/out"; has "sends the settled version" "$T/out" "From c and d."
# A push that keeps failing is not lost
printf '#!/bin/sh\necho x >>"%s/tries"\nexit 1\n' "$G" >"$G/origin.git/hooks/pre-receive"; chmod +x "$G/origin.git/hooks/pre-receive"
plan d "Acme/ACM-1 Notes" "Draft" "Held back."
expect "a push that keeps failing" 2 bash "$SP" "$G/d/Acme/ACM-1 Notes" "held"
[ "$(wc -l <"$G/tries" | tr -d ' ')" = 4 ] && ok "tried again three times" || bad "tried again three times" "$(wc -l <"$G/tries")"
has "says it is not on GitHub" "$T/out" "is not on GitHub"
rm "$G/origin.git/hooks/pre-receive"
expect "another feature doesn't carry it along" 1 bash "$SP" "$G/d/Acme/Chat" x
expect "running it again sends it" 0 bash "$SP" "$G/d/Acme/ACM-1 Notes" "held"
on_main "Acme/ACM-1 Notes/ACM-1 Notes - Tech Plan.md" >"$T/out"; has "and it reaches main" "$T/out" "Held back."
# Statuses
clone e
plan e "Acme/ACM-1 Notes" "Shipped 2026-01-03"; expect "a shipped feature" 0 bash "$SP" "$G/e/Acme/ACM-1 Notes" "shipped"
plan e "Acme/ACM-1 Notes" "Dropped 2026-01-04 · **Reason:** no need"; expect "a dropped feature" 0 bash "$SP" "$G/e/Acme/ACM-1 Notes" "dropped"
plan e "Acme/ACM-1 Notes" "Shippedish"; expect "not quite shipped" 1 bash "$SP" "$G/e/Acme/ACM-1 Notes" x
has "names all four" "$T/out" "Draft, Signed off, Shipped or Dropped"
git -C "$G/e" checkout -q -- .
[ "$(grep '^- \*\*Status:\*\*' "$S/../templates/record.md")" = "- **Status:** Shipped <YYYY-MM-DD>
- **Status:** Dropped <YYYY-MM-DD> · **Reason:** <the engineer's reason>" ] && ok "the record has the two status lines" || bad "the record has the two status lines"

# Identifiers. refused <name> <checkout> <folder> <words>: the save is refused,
# says so, and commits nothing
refused() {
	local before; before=$(git -C "$G/$2" rev-parse HEAD)
	expect "$1" 1 bash "$SP" "$G/$2/$3" x; has "  and says why" "$T/out" "$4"
	[ "$(git -C "$G/$2" rev-parse HEAD)" = "$before" ] && ok "  and commits nothing" || bad "  and commits nothing"
}
plan e Acme/Sky "Draft"; refused "a new folder without an identifier" e Acme/Sky "must start with the feature's identifier"
has "and names the next free one" "$T/out" "identifier is ACM-2"
plan e Acme/Sky "Draft" "" ACM-2; refused "one that has it only on the ID line" e Acme/Sky "must start with the feature's identifier"
plan e "Acme/ACM-2 Sky" "Draft" "" ACM-3; refused "a name that differs from the ID line" e "Acme/ACM-2 Sky" "says ACM-2, but the plan's ID line says ACM-3"
sed -i '/ID:/d' "$G/e/Acme/ACM-2 Sky/ACM-2 Sky - Tech Plan.md"; refused "a name without an ID line" e "Acme/ACM-2 Sky" "ID line says nothing"
plan e "Acme/ACM-2 Sky" "Draft" "" ACM-02; refused "an ID line that isn't an identifier" e "Acme/ACM-2 Sky" "must look like ABC-4"
plan e "Acme/ACM-1 Sky" "Draft"; refused "an identifier that is taken" e "Acme/ACM-1 Sky" "ACM-1 already belongs to Acme/ACM-1 Notes"
has "and names the next free one here too" "$T/out" "identifier is ACM-2"
plan e "Acme/MAP-2 Sky" "Draft"; refused "a second abbreviation in a product" e "Acme/MAP-2 Sky" "uses the abbreviation ACM, not MAP"
plan e "Zoo/ACM-7 Lions" "Draft"; refused "another product's abbreviation" e "Zoo/ACM-7 Lions" "the product Acme already uses the abbreviation ACM"
has "and asks for another" "$T/out" "Choose another abbreviation"
plan e "Acme/Big Map" "Draft" "Still no identifier."; expect "a folder on main without one" 0 bash "$SP" "$G/e/Acme/Big Map" x
plan e "Acme/Big Map" "Draft" "" ACM-12; expect "or with one only on its ID line" 0 bash "$SP" "$G/e/Acme/Big Map" x
plan e "Acme/ACM-12 Sky" "Draft"; refused "which then counts as taken" e "Acme/ACM-12 Sky" "ACM-12 already belongs to Acme/Big Map"
# next <name> <exit code> <output> <arguments...>
next() { local n=$1 rc=$2 want=$3; shift 3; expect "$n" "$rc" bash "$SP" --next-id "$@"; has "  $want" "$T/out" "$want"; }
clone f
next "the next identifier, by number and not by text" 0 "ACM-13" "$G/f/Acme"
next "with the right abbreviation" 0 "ACM-13" "$G/f/Acme/" ACM
next "with another one" 1 "uses the abbreviation ACM, not MAP" "$G/f/Acme" MAP
next "a product that doesn't exist yet" 0 "ZOO-1" "$G/f/Zoo" ZOO
next "without an abbreviation" 2 "give its abbreviation" "$G/f/Zoo"
next "with one that another product uses" 1 "the product Acme already uses" "$G/f/Zoo" ACM
next "with one that is too long" 2 "two to five capital letters" "$G/f/Zoo" ZOOLOG
expect "for a feature folder" 2 bash "$SP" --next-id "$G/f/Acme/Chat"
plan a "Zoo/ZOO-1 Lions" "Draft"; expect "a product's first feature" 0 bash "$SP" "$G/a/Zoo/ZOO-1 Lions" x
next "it fetches first" 0 "ZOO-2" "$G/f/Zoo"

# at_once <checkout> <path> <checkout> <path>: save both at the same moment.
# Sets won, lost and lost_path, and out to what the refused one said.
at_once() {
	hold "$1" "$3"
	bash "$SP" "$G/$1/$2" "at once $1" >"$T/out.1" 2>&1 & pa=$!
	bash "$SP" "$G/$3/$4" "at once $3" >"$T/out.2" 2>&1 & pb=$!
	wait $pa; ra=$?; wait $pb; rb=$?
	if [ $ra = 0 ]; then won=$1 lost=$3 lost_path=$4 out="$T/out.2"; else won=$3 lost=$1 lost_path=$2 out="$T/out.1"; fi
}
clone g; clone h
plan g "Acme/ACM-13 Sun" "Draft" "From g."; plan h "Acme/ACM-13 Moon" "Draft" "From h."
echo '[Plan](ACM-13%20Sun%20-%20Tech%20Plan.md)' >"$G/g/Acme/ACM-13 Sun/more.md"
echo '[Plan](ACM-13%20Moon%20-%20Tech%20Plan.md)' >"$G/h/Acme/ACM-13 Moon/more.md"
at_once g "Acme/ACM-13 Sun" h "Acme/ACM-13 Moon"
[ $((ra + rb)) = 1 ] && ok "one identifier saved twice at once: one is refused" || bad "one identifier saved twice at once: one is refused" "$ra $rb"
has "and says what is free" "$out" "The next free identifier is ACM-14"
[ "$(git -C "$G/origin.git" grep -h 'ID:\*\* ACM-13$' main | wc -l | tr -d ' ')" = 1 ] && ok "main has it once" || bad "main has it once"
expect "the refused one can't be saved as it is" 1 bash "$SP" "$G/$lost/$lost_path" x
sed -i 's/ACM-13$/ACM-14/' "$G/$lost/$lost_path/${lost_path#*/} - Tech Plan.md"
kind=${lost_path#*-13 }
expect "but can be renamed to the next number" 0 bash "$SP" --rename "$G/$lost/$lost_path" "ACM-14 $kind" "Renamed"
on_main "Acme/ACM-14 $kind/ACM-14 $kind - Tech Plan.md" >"$T/out"; has "and is on main" "$T/out" "From $lost."
on_main "Acme/ACM-14 $kind/more.md" >"$T/out"; has "with its links" "$T/out" "(ACM-14%20$kind%20-%20Tech%20Plan.md)"
git -C "$G/origin.git" log --format= --name-only main >"$T/out"; hasnt "its old name never was" "$T/out" "$lost_path"
# The same, with one name as well
clone i; clone j
plan i "Acme/ACM-15 Rain" "Draft" "From i."; plan j "Acme/ACM-15 Rain" "Draft" "From j."
at_once i "Acme/ACM-15 Rain" j "Acme/ACM-15 Rain"
has "one name saved twice at once: one is refused" "$out" "another feature was saved as Acme/ACM-15 Rain first. The next free identifier is ACM-16"
sed -i 's/ACM-15$/ACM-16/' "$G/$lost/Acme/ACM-15 Rain/ACM-15 Rain - Tech Plan.md"
expect "and can be renamed too" 0 bash "$SP" --rename "$G/$lost/Acme/ACM-15 Rain" "ACM-16 Rain" "Renamed"
on_main "Acme/ACM-16 Rain/ACM-16 Rain - Tech Plan.md" >"$T/out"; has "it is on main" "$T/out" "From $lost."
on_main "Acme/ACM-15 Rain/ACM-15 Rain - Tech Plan.md" >"$T/out"; has "beside the first" "$T/out" "From $won."
[ "$(git -C "$G/$lost" rev-parse HEAD)" = "$(git -C "$G/origin.git" rev-parse main)" ] && [ -z "$(git -C "$G/$lost" status --porcelain)" ] && ok "and the checkout matches main" || bad "and the checkout matches main" "$(git -C "$G/$lost" status --porcelain)"

# Renaming
clone k; R="$G/k/Acme/Big Map"
mkdir -p "$R/.tt/Big Map - Plan/parts"
plan k "Acme/Big Map" "Draft" "" ACM-12
cat >>"$R/Big Map - Tech Plan.md" <<'EOF'
- [Big Map - Notes](Big%20Map%20-%20Notes.md#a) and [notes](<Big Map - Notes.md>), [a (b)](.tt/Big%20Map%20-%20Plan/x.md)
- [[Big Map - Notes#^r1|Big Map - Notes]] ![[Big Map - Notes]]
- Big Map - Notes is only text, and so is `Big Map - Notes.md`
- [other](../Old%20Big%20Map%20-%20Notes.md) [web](https://example.test/Big%20Map%20-%20Notes.md)

[ref]: Big%20Map%20-%20Notes.md
EOF
printf 'no newline [x](../../Big%%20Map%%20-%%20Notes.md)' >"$R/.tt/Big Map - Plan/parts/Big Map - 1.md"
echo '[x](Big%20Map%20-%20Notes.md)' >"$R/Big Map - Notes.txt"; echo notes >"$R/Big Map - Notes.md"
expect "save it under the old name" 0 bash "$SP" "$R" x
echo loose >>"$G/k/Acme/Chat/Chat - Tech Plan.md"
expect "a new name that exists" 1 bash "$SP" --rename "$R" "Chat" x; has "says so" "$T/out" "Acme/Chat already exists"
expect "a new name without the identifier" 1 bash "$SP" --rename "$R" "Large Map" x
expect "a new name with another one" 1 bash "$SP" --rename "$R" "ACM-20 Large & Map" x
[ -d "$R" ] && ok "a refused rename moves nothing" || bad "a refused rename moves nothing"
expect "a name in another product" 2 bash "$SP" --rename "$R" "../Zoo/ACM-12 Map" x
expect "a rename that keeps the identifier" 0 bash "$SP" --rename "$R" "ACM-12 Large & Map" "Renamed"
N="Acme/ACM-12 Large & Map"; on_main "$N/ACM-12 Large & Map - Tech Plan.md" | tail -n 6 >"$T/out"
cat >"$T/want" <<'EOF'
- [ACM-12 Large & Map - Notes](ACM-12%20Large%20&%20Map%20-%20Notes.md#a) and [notes](<ACM-12 Large & Map - Notes.md>), [a (b)](.tt/ACM-12%20Large%20&%20Map%20-%20Plan/x.md)
- [[ACM-12 Large & Map - Notes#^r1|ACM-12 Large & Map - Notes]] ![[ACM-12 Large & Map - Notes]]
- Big Map - Notes is only text, and so is `Big Map - Notes.md`
- [other](../Old%20Big%20Map%20-%20Notes.md) [web](https://example.test/Big%20Map%20-%20Notes.md)

[ref]: ACM-12%20Large%20&%20Map%20-%20Notes.md
EOF
cmp -s "$T/out" "$T/want" && ok "links change, and nothing else" || bad "links change, and nothing else" "$(cat "$T/out")"
[ "$(on_main "$N/.tt/ACM-12 Large & Map - Plan/parts/ACM-12 Large & Map - 1.md"; echo .)" = "no newline [x](../../ACM-12%20Large%20&%20Map%20-%20Notes.md)." ] && ok "in the draft folder too, with no newline added" || bad "in the draft folder too, with no newline added"
[ "$(on_main "$N/ACM-12 Large & Map - Notes.txt")" = "[x](Big%20Map%20-%20Notes.md)" ] && ok "a file that isn't Markdown keeps its text" || bad "a file that isn't Markdown keeps its text"
git -C "$G/origin.git" ls-tree -r --name-only main >"$T/out"; hasnt "the old folder is gone from main" "$T/out" "Acme/Big Map"
[ "$(git -C "$G/k" status --porcelain)" = ' M "Acme/Chat/Chat - Tech Plan.md"' ] && ok "other changes are left alone" || bad "other changes are left alone" "$(git -C "$G/k" status --porcelain)"
[ "$(git -C "$G/k" show --no-renames --name-status --format=%s HEAD | cut -f1 | sort -u | tr -d '\n')" = ADRenamed ] && ok "in one commit" || bad "in one commit"
plan e "Acme/Big Map" "Draft" "Late." ACM-12
expect "an old checkout can't save the old name" 1 bash "$SP" "$G/e/Acme/Big Map" x; has "says it was renamed" "$T/out" "renamed or removed on GitHub"
printf '#!/bin/sh\n[ ! -e "%s/shut" ]\n' "$G" >"$G/origin.git/hooks/pre-receive"; chmod +x "$G/origin.git/hooks/pre-receive"
: >"$G/shut"
expect "a rename that can't be sent" 2 bash "$SP" --rename "$G/k/$N" "ACM-12 Map" x; has "says how to go on" "$T/out" "save Acme/ACM-12 Map to try again"
mv "$G/shut" "$G/open"
expect "is sent by the next save" 0 bash "$SP" "$G/k/Acme/ACM-12 Map" x
git -C "$G/origin.git" ls-tree -r --name-only main >"$T/out"; has "the new name is on main" "$T/out" "Acme/ACM-12 Map/"; hasnt "and the old one is not" "$T/out" "Large"

# The ideas list. on_list <name> <idea>...: the ideas on main, in this order
on_list() { local n=$1; shift; [ "$(on_main Acme/Ideas.md | grep '^- ')" = "$(printf -- '- %s\n' "$@")" ] && ok "$n" || bad "$n" "$(on_main Acme/Ideas.md)"; }
clone l; clone m
printf '# Acme: Ideas\n\nWishes.\n\n- One\n- Two\n' >"$G/l/Acme/Ideas.md"
plan l "Acme/ACM-1 Notes" "Draft" "With a list."
expect "a save with a new ideas list" 0 bash "$SP" "$G/l/Acme/ACM-1 Notes" x; on_list "saves the list too" One Two
printf '# Acme: Ideas\n\nWishes.\n\n- Three\n' >"$G/m/Acme/Ideas.md"
expect "a list that both started" 0 bash "$SP" "$G/m/Acme/Ideas.md" x; on_list "keeps every idea" One Two Three
[ "$(on_main Acme/Ideas.md | grep -c '^# ')" = 1 ] && ok "under one heading" || bad "under one heading"
expect "the list alone, unchanged" 0 bash "$SP" "$G/m/Acme/Ideas.md" x; has "has nothing to save" "$T/out" "nothing to save"
echo dirty >>"$G/m/Acme/Chat/Chat - Tech Plan.md"; echo '- Four' >>"$G/m/Acme/Ideas.md"
expect "the list alone, from inside the product" 0 in_dir "$G/m/Acme" bash "$SP" Ideas.md x; on_list "is saved" One Two Three Four
on_main "Acme/Chat/Chat - Tech Plan.md" >"$T/out"; hasnt "without anything else" "$T/out" "dirty"
echo x >"$T/plans/k/Ideas.md"; expect "a list outside a product" 2 bash "$SP" "$G/k/Ideas.md" x
# fresh: bring both checkouts to main
fresh() { local c; for c in l m; do git -C "$G/$c" checkout -q -- . && git -C "$G/$c" pull -q origin main 2>/dev/null; done; }
fresh; echo '- From l' >>"$G/l/Acme/Ideas.md"; echo '- From m' >>"$G/m/Acme/Ideas.md"
at_once l Acme/Ideas.md m Acme/Ideas.md
[ "$ra $rb" = "0 0" ] && ok "two ideas saved at once" || bad "two ideas saved at once" "$(cat "$T/out.1" "$T/out.2")"
on_main Acme/Ideas.md >"$T/out"; has "the one is kept" "$T/out" "- From l"; has "and the other" "$T/out" "- From m"
[ -z "$(git -C "$G/m" status --porcelain)" ] && [ "$(git -C "$G/m" worktree list | wc -l | tr -d ' ')" = 1 ] && ok "nothing is left half done" || bad "nothing is left half done"
# One takes the last idea off while the other adds one after it, in both orders
fresh; sed -i '$d' "$G/l/Acme/Ideas.md"; echo '- Five' >>"$G/m/Acme/Ideas.md"; stays=$(tail -n 1 "$G/l/Acme/Ideas.md")
expect "one save takes an idea off" 0 bash "$SP" "$G/l/Acme/Ideas.md" x; expect "and another adds one" 0 bash "$SP" "$G/m/Acme/Ideas.md" x
on_list "the idea doesn't come back" One Two Three Four "${stays#- }" Five
fresh; sed -i '$d' "$G/l/Acme/Ideas.md"; echo '- Six' >>"$G/m/Acme/Ideas.md"
expect "one save adds an idea" 0 bash "$SP" "$G/m/Acme/Ideas.md" x; expect "and another takes one off" 0 bash "$SP" "$G/l/Acme/Ideas.md" x
on_list "it doesn't come back either" One Two Three Four "${stays#- }" Six
# A clash in the list and in the plan
fresh; for c in l m; do plan $c "Acme/ACM-1 Notes" "Draft" "Clash $c."; echo "- Clash $c" >>"$G/$c/Acme/Ideas.md"; done
expect "the first of two that clash twice" 0 bash "$SP" "$G/l/Acme/ACM-1 Notes" x
expect "the second is refused" 1 bash "$SP" "$G/m/Acme/ACM-1 Notes" x; has "names the plan" "$T/out" "ACM-1 Notes - Tech Plan.md"; has "and the list" "$T/out" "Acme/Ideas.md"
on_main Acme/Ideas.md >"$T/out"; hasnt "and nothing of it is on main" "$T/out" "Clash m"
# A checkout that can't be brought up to date still knows what it has sent
clone n; fresh
echo loose >>"$G/n/Acme/Chat/Chat - Tech Plan.md"; echo '- Seven' >>"$G/n/Acme/Ideas.md"
plan l Acme/Chat "Draft" "Changed by l."; echo '- Eight' >>"$G/l/Acme/Ideas.md"; bash "$SP" "$G/l/Acme/Chat" x >/dev/null
plan n "Acme/ACM-17 Wind" "Draft"
expect "a save that leaves the checkout behind" 0 bash "$SP" "$G/n/Acme/ACM-17 Wind" x; has "says so" "$T/out" "is behind GitHub"
git -C "$G/l" pull -q origin main 2>/dev/null; sed -i '/Seven/d' "$G/l/Acme/Ideas.md"; bash "$SP" "$G/l/Acme/Ideas.md" x >/dev/null
expect "it has nothing more to send" 0 bash "$SP" "$G/n/Acme/ACM-17 Wind" x; has "and knows it" "$T/out" "nothing to save"
plan n "Acme/ACM-17 Wind" "Draft" "More."; expect "and can save again" 0 bash "$SP" "$G/n/Acme/ACM-17 Wind" x
on_main Acme/Ideas.md >"$T/out"; hasnt "without bringing an idea back" "$T/out" "Seven"; has "or losing one" "$T/out" "Eight"

# Owners
clone o; main=$(git -C "$G/origin.git" rev-parse main)
no_owner="a new plan needs an owner. Add this line under the ID line: - **Owner:** <GitHub login>"
PLAN_OWNER='' plan o "Farm/FRM-1 Goat" "Draft"; refused "a new folder without an owner" o "Farm/FRM-1 Goat" "$no_owner"
PLAN_OWNER='' plan o "Farm/FRM-1 Goat" "Draft" "Text.

## Example

- **Owner:** robin"
refused "one that only quotes an owner below its header" o "Farm/FRM-1 Goat" "$no_owner"
expect "one that is renamed before its first save" 1 bash "$SP" --rename "$G/o/Farm/FRM-1 Goat" "FRM-1 Kid" x; has "  and says why" "$T/out" "$no_owner"
for w in "<login>" "@robin" "robin, sam" "-robin"; do
	PLAN_OWNER=$w plan o "Farm/FRM-1 Goat" "Draft"; refused "an owner that isn't a login: $w" o "Farm/FRM-1 Goat" "the plan's Owner must be a GitHub login, but is: $w"
done
[ "$(git -C "$G/origin.git" rev-parse main)" = "$main" ] && ok "nothing of these reached main" || bad "nothing of these reached main"
PLAN_OWNER="robin-2 (before: sam until 2026-01-02, kim_acme until 2026-01-03)" plan o "Farm/FRM-1 Goat" "Draft"
expect "an owner with earlier ones in brackets" 0 bash "$SP" "$G/o/Farm/FRM-1 Goat" x
on_main "Farm/FRM-1 Goat/FRM-1 Goat - Tech Plan.md" >"$T/out"; has "is on main" "$T/out" "- **Owner:** robin-2 (before: sam"
# Plans from before there were owners
PLAN_OWNER='' plan o "Farm/FRM-2 Hen" "Draft"; git -C "$G/o" add Farm; git -C "$G/o" commit -qm old; git -C "$G/o" push -q origin main 2>/dev/null
PLAN_OWNER='' plan o "Farm/FRM-2 Hen" "Draft" "Still no owner."; expect "a folder on main without an owner" 0 bash "$SP" "$G/o/Farm/FRM-2 Hen" x
on_main "Farm/FRM-2 Hen/FRM-2 Hen - Tech Plan.md" >"$T/out"; has "is saved" "$T/out" "Still no owner."
expect "and can be renamed" 0 bash "$SP" --rename "$G/o/Farm/FRM-2 Hen" "FRM-2 Duck" x
on_main "Farm/FRM-2 Duck/FRM-2 Duck - Tech Plan.md" >"$T/out"; has "still without one" "$T/out" "Still no owner."; hasnt "and none is made up" "$T/out" "Owner:"
PLAN_OWNER="<login>" plan o "Farm/FRM-2 Duck" "Draft"; refused "but not with one that isn't a login" o "Farm/FRM-2 Duck" "must be a GitHub login"

echo "# units.sh"
U="$T/units"; mkdir -p "$U/bin" "$U/plans"
# A stand-in for gh: serves the plans and their list from plans/<url path>, or
# from main of the repository GH_PLANS, and page N of the pull requests from
# page-N.json. A page that isn't there is empty, a file fail-N makes page N
# fail, and a file truncated cuts the list short. The account is robin, or what the
# file login says. Pull request N of the plans is plans-N.json, page P of its reviews
# is reviews-N-P.json, and access holds "<login> <permission>" lines. A file broken
# holds a part of the requests that get an answer without sense. Closing a pull
# request of the plans fails while there is a file no-close. Every request is logged.
# With GH_CASE, the plans and the pull requests are those of that folder instead,
# which holds plans/ and a file pulls-<name>.json for each repository acme/<name>.
cat >"$U/bin/gh" <<'EOF'
#!/usr/bin/env bash
filter= method=GET sent=
while [ $# -gt 0 ]; do
	case "$1" in
		--jq) filter=$2; shift ;;
		-H) shift ;;
		-X) method=$2; shift ;;
		-f) sent=$2; shift ;;
		user | repos/*) url=$1 ;;
	esac
	shift
done
echo "$url" >>"$GH_DIR/log"
if [ -f "$GH_DIR/broken" ] && [[ $url == *"$(cat "$GH_DIR/broken")"* ]]; then echo '{"message": "Oops"}' | jq -r "$filter"; exit; fi
if [ $method != GET ]; then
	f="$GH_DIR/plans-${url##*/}.json"
	if [ "$method $url $sent" = "PATCH repos/acme/plans/pulls/${url##*/} state=closed" ] && [ -f "$f" ] && [ ! -e "$GH_DIR/no-close" ]; then
		jq '.state = "closed"' "$f" >"$f.new" && mv "$f.new" "$f"; exec jq -r "$filter" "$f"
	fi
	echo "gh: Server Error (HTTP 502)" >&2; exit 1
fi
decode() { local s; while IFS= read -r s; do printf '%b\n' "${s//%/\\x}"; done; }
case "$url" in
	user)
		if [ -f "$GH_DIR/login" ]; then cat "$GH_DIR/login"; else echo robin; fi
		exit ;;
	repos/acme/*/'git/trees/main?recursive=1')
		cut=false; [ ! -e "$GH_DIR/truncated" ] || cut=true
		if [ -n "${GH_PLANS:-}" ]; then git -C "$GH_PLANS" -c core.quotePath=false ls-tree -r --name-only main
		elif [ -n "${GH_CASE:-}" ]; then (cd "$GH_CASE/plans" && find . -type f | sed 's#^\./##')
		else (cd "$GH_DIR/plans" && find . -type f | sed 's#^\./##' | decode); fi |
			jq -R . | jq -s --argjson cut $cut '{truncated: $cut, tree: ([{type: "tree", path: "Acme"}] + map({type: "blob", path: .}))}' | jq -r "$filter"
		exit ;;
	repos/acme/*/contents/*'?ref=main')
		f=${url#*/contents/}; f=${f%\?ref=main}
		if [ -n "${GH_PLANS:-}" ]; then git -C "$GH_PLANS" show "main:$(echo "$f" | decode)" && exit; fi
		if [ -n "${GH_CASE:-}" ]; then f="$GH_CASE/plans/$(echo "$f" | decode)"; else f="$GH_DIR/plans/$f"; fi
		[ -f "$f" ] && exec cat "$f" ;;
	repos/acme/plans/pulls/*/reviews\?per_page=100\&page=*)
		n=${url#*/pulls/}; f="$GH_DIR/reviews-${n%%/*}-${url##*=}.json"
		if [ -f "$f" ]; then exec jq -r "$filter" "$f"; fi
		echo '[]' | jq -r "$filter"; exit ;;
	repos/acme/plans/pulls/*)
		f="$GH_DIR/plans-${url##*/}.json"
		[ -f "$f" ] && exec jq -r "$filter" "$f" ;;
	repos/acme/plans/collaborators/*/permission)
		n=${url%/permission}; n=${n##*/}
		a=$(sed -n "s/^$n //p" "$GH_DIR/access")
		if [ -n "$a" ]; then jq -n --arg a "$a" '{permission: $a}' | jq -r "$filter"; exit; fi ;;
	repos/acme/*/'pulls?state=all&per_page=100&page='*)
		n=${url##*=}; name=${url#repos/acme/}; name=${name%%/*}
		if [ -n "${GH_CASE:-}" ]; then
			f="$GH_CASE/pulls-$name.json"
			if [ -f "$f" ] && [ "$n" = 1 ]; then exec jq -r "$filter" "$f"; fi
			if [ -f "$f" ]; then echo '[]' | jq -r "$filter"; exit; fi
		elif [ "$name" = demo ] && [ ! -e "$GH_DIR/fail-$n" ]; then
			if [ -f "$GH_DIR/page-$n.json" ]; then exec jq -r "$filter" "$GH_DIR/page-$n.json"; fi
			echo '[]' | jq -r "$filter"; exit
		fi ;;
esac
echo "gh: Not Found (HTTP 404)" >&2; exit 1
EOF
chmod +x "$U/bin/gh"
# units <feature>: units.sh with the stand-in
units() { PATH="$U/bin:$PATH" GH_DIR="$U" TATTY_PLANS_REPO=acme/plans bash "$S/units.sh" "$@"; }
# pr <number> <open|draft|merged|closed> <description> [fork]: one pull request
pr() {
	jq -n --argjson n "$1" --arg s "$2" --arg b "$3" --arg f "${4:-}" '{number: $n, body: $b,
		state: (if $s == "open" or $s == "draft" then "open" else "closed" end), draft: ($s == "draft"),
		merged_at: (if $s == "merged" then "2026-01-02T03:04:05Z" else null end), html_url: "https://example.test/\($n)",
		base: {repo: {id: 1}}, head: {repo: (if $f == "" then {id: 1} else {id: 2} end)}}'
}
# uplan <product/folder> <status> [<identifier>]: a plan in the stand-in
uplan() {
	local d="$U/plans/${1// /%20}"
	mkdir -p "$d"; printf '# Plan\r\n\r\n- **Status:** %s\r\n%s\r\n' "$2" "${3:+- **ID:** $3}" >"$d/$(basename "$d")%20-%20Tech%20Plan.md"
}
uplan "Acme/Big Map" "Signed off 2026-01-01 · **Revision:** 1"
# The breakdown: every unit needs revision 1, and WU4 needs 2
bd="$U/plans/Acme/Big%20Map"; mkdir -p "$bd"; bd="$bd/Big%20Map%20-%20Task%20Breakdown.md"
{
	printf '# Big Map: Task Breakdown\n\n- **Repo:** `acme/demo` · base `main`\n- **Go-ahead:** 2026-01-01, Sam: "go"\n\n## Work Units\n\n'
	printf '| ID | After this unit you can… | Tasks | Validated by | Depends on |\n|---|---|---|---|---|\n'
	printf '| WU1 | a \\| b | T01 | Agent | — |\n| WU2 | b | T02 | Agent | WU1 |\n| WU3 | c | T03 | Agent | WU1 |\n| WU4 | d | T04 | Agent | WU1 |\n| WU5 | e | T05 | Agent | WU1 |\n| WU6 | f | T06 | Agent | WU1, WU2 |\n'
	for n in 1 2 3 4 5 6; do printf '\n## WU%s — Unit\n\n| | |\n|---|---|\n| **Needs revision** | %s |\n' $n $((n == 4 ? 2 : 1)); done
} >"$bd"
L="Tatty-Unit: Acme/Big Map"
merged=$(printf 'Text.\r\n\r\n%s WU1 r1\r\n\r\n## Checked by Claude\r\n\r\n- [ ] Not one of yours\r\n\r\n## For you to check\r\n\r\n- [x] The map opens\r\n- [ ] The map zooms\r\n\r\n## Notes\r\n\r\n- [ ] Not a check' "$L")
{ pr 7 closed "$L WU5 r1"; pr 6 draft "$L WU4 r1"; pr 5 draft "$L WU3 r1"; pr 4 open "$L WU2 r1"
	pr 3 open "Tatty-Unit: Acme/Map WU5 r1"; pr 2 open "It says $L WU5 r1 in a sentence"; } | jq -s . >"$U/page-1.json"
pr 1 merged "$merged" | jq -s . >"$U/page-2.json"
expect "every state" 0 units "Acme/Big Map"
printf 'WU1\tdone\thttps://example.test/1\tThe map zooms\nWU2\tin-review\thttps://example.test/4\nWU3\tbuilding\thttps://example.test/5\nWU4\tout-of-date\thttps://example.test/6\nWU5\tready\t-\nWU6\twaiting\t-\n' >"$T/want"
cmp -s "$T/want" "$T/out" && ok "each is right, with the unticked check" || bad "each is right, with the unticked check" "$(cat "$T/out")"
has "it read to the empty page" "$U/log" "page=3"
sed -i 's/^\(- \*\*Go-ahead:\*\*\).*/\1 not yet/' "$bd"
units "Acme/Big Map" >"$T/out"; has "nothing is ready before the go-ahead" "$T/out" "WU5	waiting	-"
sed -i 's/^\(- \*\*Go-ahead:\*\*\).*/\1 2026-01-01, Sam: "go"/' "$bd"
: >"$U/fail-2"
expect "a page that can't be read" 2 units "Acme/Big Map"; has "says which" "$T/out" "page 2"; hasnt "and prints no states" "$T/out" "WU1"
rm "$U/fail-2"
{ pr 9 open "$L WU2 r1"; pr 8 merged "$L WU5 r1"; pr 10 open "$L WU6 r1" fork; pr 11 open "$L WU9 r1"; pr 1 merged "$merged"; } | jq -s . >"$U/page-3.json"
expect "two pull requests for one unit" 0 units "Acme/Big Map"
has "the lower number counts" "$T/out" "WU2	in-review	https://example.test/4"
has "the other is reported" "$T/out" "# WU2 is also named by https://example.test/9"
has "an open pull request from a fork doesn't count" "$T/out" "WU6	waiting	-"
has "an unknown unit is reported" "$T/out" "# WU9 is not in the breakdown: https://example.test/11"
hasnt "one listed on two pages is not a second one" "$T/out" "# WU1"
rm "$U/page-3.json"
uplan Acme/Other "Draft"
expect "a breakdown that isn't there" 2 units "Acme/Other"; has "says it can't be read" "$T/out" "can't read"
expect "a feature that isn't there" 2 units "Acme/Nothing"; has "says so" "$T/out" "no feature Acme/Nothing"
: >"$U/truncated"; expect "a list of files that was cut short" 2 units "Acme/Big Map"; has "says so" "$T/out" "too long"; rm "$U/truncated"

# Finding a feature. found <name> <argument> <unit 1's pull request>
found() { expect "$1" 0 units "$2"; has "  the right one" "$T/out" "WU1	done	https://example.test/$3"; }
# ufeature <product/folder> <status> [<identifier>]: a plan with the breakdown
ufeature() { local d="$U/plans/${1// /%20}"; uplan "$@"; cp "$bd" "$d/$(basename "$d")%20-%20Task%20Breakdown.md"; }
so="Signed off 2026-01-01 · **Revision:** 1"
ufeature "Acme/ACM-2 Lake" "$so" ACM-2; ufeature "Acme/ACM-21 Sea" "$so" ACM-21; uplan "Acme/Big Map" "$so" ACM-3
ufeature "Zoo/ZOO-2 Lake" "$so" ZOO-2
rm "$U"/page-*.json
{ pr 32 merged "Tatty-Unit: ACM-2 WU1 r1"; pr 33 merged "Tatty-Unit: Acme/Big Map WU1 r1"; pr 34 open "Tatty-Unit: ACM-3 WU2 r1"; pr 35 merged "Tatty-Unit: ACM-21 WU1 r1"
	pr 36 merged "Tatty-Unit: Acme/ACM-2 Lake WU2 r1"; pr 37 merged "Tatty-Unit: Acme/Lake WU2 r1"; pr 38 merged "Tatty-Unit: ZOO-2 WU1 r1"; } | jq -s . >"$U/page-1.json"
found "by its identifier" ACM-2 32
has "a label with the folder's name doesn't count when that has an identifier" "$T/out" "WU2	ready	-"
found "by its folder" "Acme/ACM-2 Lake" 32
found "by its name without the identifier" "Acme/Lake" 32
found "the same name in another product" "Zoo/Lake" 38
found "by an identifier that is only on the plan's ID line" ACM-3 33
has "both labels count for it" "$T/out" "WU2	in-review	https://example.test/34"
found "by its name, with an identifier only on the ID line" "Acme/Big Map" 33
expect "an identifier that nobody has" 2 units ACM-9; has "says so" "$T/out" "no feature ACM-9"
expect "something that isn't an identifier" 2 units acm-2
mv "$U/plans/Acme/ACM-2%20Lake" "$U/plans/Acme/ACM-2%20Pond"
(cd "$U/plans/Acme/ACM-2%20Pond" && for f in *; do mv "$f" "${f/Lake/Pond}"; done)
found "a renamed feature keeps its units" ACM-2 32; found "under its new name too" "Acme/Pond" 32
expect "but not under the old one" 2 units "Acme/Lake"
uplan "Acme/ACM-1 Pond" "Shipped 2026-01-02" ACM-1; uplan "Acme/ACM-4 Pond" "Dropped 2026-01-03 · **Reason:** no need" ACM-4
found "a name that finished features also have" "Acme/Pond" 32
ufeature "Acme/ACM-5 Pond" "Draft" ACM-5
expect "a name that two unfinished ones have" 2 units "Acme/Pond"; has "names the one" "$T/out" "Acme/ACM-2 Pond"; has "and the other" "$T/out" "Acme/ACM-5 Pond"
# says <name> <argument> <output>: exactly that is printed
says() { expect "$1" 0 units "$2"; [ "$(cat "$T/out")" = "$3" ] && ok "  and prints just that" || bad "  and prints just that" "$(cat "$T/out")"; }
says "a shipped feature" ACM-1 "# shipped 2026-01-02"
ufeature "Acme/ACM-1 Pond" "Shipped 2026-01-02" ACM-1; says "a shipped one with a breakdown" ACM-1 "# shipped 2026-01-02"
says "a dropped feature without a breakdown" ACM-4 "# dropped 2026-01-03"
ufeature "Acme/ACM-2 Pond" "Dropped 2026-01-04 · **Reason:** no need" ACM-2
says "a dropped feature with a breakdown has nothing ready" ACM-2 "# dropped 2026-01-04
WU1	done	https://example.test/32
$(for n in 2 3 4 5 6; do printf 'WU%s\twaiting\t-\n' $n; done)"

# A plan that waits for its approval
# waitline <product/folder> <text>: give the plan in the stand-in a waiting line
waitline() { local d="$U/plans/${1// /%20}"; printf -- '- **Waiting for approval:** %s\r\n' "$2" >>"$d/$(basename "$d")%20-%20Tech%20Plan.md"; }
mv "$U/page-1.json" "$T/page-1.json"
M="Tatty-Unit: ACM-6"
{ pr 61 merged "$M WU1 r1"; pr 62 draft "$M WU2 r1"; pr 63 open "$M WU3 r1"; pr 64 open "$M WU4 r1"; } | jq -s . >"$U/page-1.json"
ufeature "Acme/ACM-6 Hill" "$so" ACM-6
says "a plan without a waiting line" ACM-6 "$(printf 'WU1\tdone\thttps://example.test/61\nWU2\tbuilding\thttps://example.test/62\nWU3\tin-review\thttps://example.test/63\nWU4\tout-of-date\thttps://example.test/64\nWU5\tready\t-\nWU6\twaiting\t-')"
cp "$T/out" "$T/free"
ask="[#9](https://example.test/plans/9) · revision 2"; first="# waiting for approval: https://example.test/plans/9"
waitline "Acme/ACM-6 Hill" "$ask"
says "a waiting change that holds no unit" ACM-6 "$first
$(cat "$T/free")"
ufeature "Acme/ACM-6 Hill" "$so" ACM-6; printf '\r\n## Steps\r\n\r\n' >>"$U/plans/Acme/ACM-6%20Hill/ACM-6%20Hill%20-%20Tech%20Plan.md"; waitline "Acme/ACM-6 Hill" "$ask · holds WU2"
says "a plan that only quotes such a line below its header" ACM-6 "$(cat "$T/free")"
ufeature "Acme/ACM-6 Hill" "$so" ACM-6; waitline "Acme/ACM-6 Hill" "$ask · holds WU2, WU5"
says "held units, with a draft and without a pull request" ACM-6 "$first
$(sed -E '/^WU[25]/s/building|ready/waiting/' "$T/free")"
ufeature "Acme/ACM-6 Hill" "$so" ACM-6; waitline "Acme/ACM-6 Hill" "$ask · holds WU1, WU3, WU4, WU9"
says "held units that are merged, ready for review, out of date and unknown" ACM-6 "$first
$(sed -E '/^WU[34]/s/in-review|out-of-date/waiting/' "$T/free")
# WU9 is held, but is not in the breakdown"
: >"$U/fail-1"; expect "a waiting change when GitHub can't be read" 2 units ACM-6; hasnt "prints no waiting line" "$T/out" "# waiting"; rm "$U/fail-1"
uplan "Acme/ACM-7 Dale" "Draft · **Revision:** 1" ACM-7; waitline "Acme/ACM-7 Dale" "$ask"
says "a draft that waits, without a breakdown" ACM-7 "$first"
uplan "Acme/ACM-7 Dale" "Shipped 2026-01-02" ACM-7; waitline "Acme/ACM-7 Dale" "$ask"
says "a shipped plan ignores the line" ACM-7 "# shipped 2026-01-02"
ufeature "Acme/ACM-6 Hill" "Dropped 2026-01-04" ACM-6; waitline "Acme/ACM-6 Hill" "$ask · holds WU2, WU9"
says "and so does a dropped one" ACM-6 "# dropped 2026-01-04
$(sed '/^WU5/s/ready/waiting/' "$T/free")"
mv "$T/page-1.json" "$U/page-1.json"

: >"$U/fail-1"; expect "a dropped one that can't be read" 2 units ACM-2; hasnt "prints no status either" "$T/out" "# dropped"; rm "$U/fail-1"
sed -i '/Needs revision/d' "$bd"
expect "a breakdown without the revisions" 2 units "Acme/Big Map"; has "says what is missing" "$T/out" "no Needs revision for WU1"
expect "no product" 2 units "Big Map"
: >"$U/log"; checkout "$U/tatty" https://github.com/acme/tatty.git; checkout "$U/tatty-plans" https://github.com/acme/tatty-plans; cp "$S/"{units,plans-repo}.sh "$U/tatty/"
PATH="$U/bin:$PATH" GH_DIR="$U" expect "the plans repository by default" 2 in_dir "$U/tatty" env -u TATTY_PLANS_REPO bash "$U/tatty/units.sh" "Acme/Big Map"
has "is the one beside the checkout" "$U/log" "repos/acme/tatty-plans/contents/Acme/Big%20Map/Big%20Map%20-%20Task%20Breakdown.md?ref=main"

# Units that wait for another feature
mv "$U/page-1.json" "$T/page-1.json"
# breakdown <product/folder> <repository> <Depends on>...: a breakdown with a
# unit for each cell, in the stand-in
breakdown() {
	local d="$U/plans/${1// /%20}" r=$2 n=0 c; shift 2
	{
		printf '# Breakdown\n\n- **Repo:** `%s` · base `main`\n- **Go-ahead:** 2026-01-01, Sam: "go"\n\n## Work Units\n\n| ID | Depends on |\n|---|---|\n' "$r"
		for c in "$@"; do n=$((n + 1)); printf '| WU%s | %s |\n' $n "$c"; done
		while [ $n -gt 0 ]; do printf '\n## WU%s — Unit\n\n| | |\n|---|---|\n| **Needs revision** | 1 |\n' $n; n=$((n - 1)); done
	} >"$d/$(basename "$d")%20-%20Task%20Breakdown.md"
}
# pulls "<number> <state> <identifier> <unit>"...: the pull requests of the stand-in
pulls() { local p; for p in "$@"; do pr "${p%% *}" "$(echo "$p" | cut -d' ' -f2)" "Tatty-Unit: $(echo "$p" | cut -d' ' -f3-) r1"; done | jq -s . >"$U/page-1.json"; }
# related <row>...: rows under Other Features in the plan of WAI-1
related() { printf '\r\n## Other Features\r\n| Feature | Link | Files or reason |\r\n|---|---|---|\r\n' >>"$wp"; printf '| %s |\r\n' "$@" >>"$wp"; }
uplan "Wait/WAI-1 Boat" "$so" WAI-1; wp="$U/plans/Wait/WAI-1%20Boat/WAI-1%20Boat%20-%20Tech%20Plan.md"
uplan "Wait/WAI-2 Big River" "$so" WAI-2; breakdown "Wait/WAI-2 Big River" acme/demo — —
breakdown "Wait/WAI-1 Boat" acme/demo — WAI-2 "WU1, WAI-2/WU1" WU1
pulls "71 merged WAI-1 WU1" "72 draft WAI-2 WU1"
one="WU1	done	https://example.test/71"
says "units that wait for a whole feature and for one unit" WAI-1 "$one
WU2	waiting	-
WU3	waiting	-
WU4	ready	-
# WU2 waits for WAI-2, Big River: 0 of 2 units are merged
# WU3 waits for WAI-2/WU1, Big River: building"
pulls "71 merged WAI-1 WU1" "72 merged WAI-2 WU1"
says "the unit is merged" WAI-1 "$one
WU2	waiting	-
WU3	ready	-
WU4	ready	-
# WU2 waits for WAI-2, Big River: 1 of 2 units are merged"
free="$one
WU2	ready	-
WU3	ready	-
WU4	ready	-"
pulls "71 merged WAI-1 WU1" "72 merged WAI-2 WU1" "73 merged WAI-2 WU2"
says "the whole feature is merged" WAI-1 "$free"
pulls "71 merged WAI-1 WU1"
uplan "Wait/WAI-2 Big River" "Shipped 2026-01-02" WAI-2; says "the feature has shipped" WAI-1 "$free"
pulls "71 merged WAI-1 WU1" "72 merged WAI-2 WU1" "74 merged WAI-1 WU2" "75 open WAI-1 WU3"
uplan "Wait/WAI-2 Big River" "$so" WAI-2; breakdown "Wait/WAI-1 Boat" acme/demo — WAI-2/WU2 WAI-2/WU9
says "only a unit that isn't merged says what it waits for" WAI-1 "$one
WU2	done	https://example.test/74
WU3	in-review	https://example.test/75
# WU3 waits for WAI-2/WU9, Big River: there is no such unit"

# held <name> <reason for the whole feature> <reason for the unit, or none>: WU2 waits
# for a whole feature and WU3 for one unit of it, and WU4 for neither
held() {
	local two="# WU2 waits for WAI-2$2" three="
# WU3 waits for WAI-2/WU1$3" s=waiting
	[ -n "$3" ] || three= s=ready
	says "$1" WAI-1 "$one
WU2	waiting	-
WU3	$s	-
WU4	ready	-
$two$three"
}
river="$U/plans/Wait/WAI-2%20Big%20River"
breakdown "Wait/WAI-1 Boat" acme/demo — WAI-2 WAI-2/WU1 WU1
pulls "71 merged WAI-1 WU1"
uplan "Wait/WAI-2 Big River" "Dropped 2026-01-03 · **Reason:** no need" WAI-2; r=", Big River: it was dropped"
held "a dropped feature" "$r" "$r"
pulls "71 merged WAI-1 WU1" "72 merged WAI-2 WU1"
held "a unit that was merged before the drop" "$r" ""
rm "$river/"*Breakdown.md
held "a dropped feature whose record links nothing" "$r" "$r"
printf -- '- **Pull requests:** [#72](https://github.com/acme/demo/pull/72), [#9](https://github.com/acme/other/pull/9)\r\n' >>"$river/WAI-2%20Big%20River%20-%20Tech%20Plan.md"
held "a merged unit that only the record leads to" "$r" ""
pulls "71 merged WAI-1 WU1" "72 closed WAI-2 WU1"
held "a unit that the drop closed" "$r" "$r"
sed -i 's#acme/demo/pull#acme/gone/pull#' "$river/WAI-2%20Big%20River%20-%20Tech%20Plan.md"
held "a record whose repository can't be read" "$r" ", Big River: its units can't be read: can't read page 1 of the pull requests of acme/gone: gh: Not Found (HTTP 404)"
cp "$wp" "$T/plain"
related 'WAI-2 | after | `src/a.js`'; says "a wait only because of a clash ends with the drop" WAI-1 "$free"
related "WAI-2 | needs | The river"; held "but not if the feature is needed too" "$r" ", Big River: its units can't be read: can't read page 1 of the pull requests of acme/gone: gh: Not Found (HTTP 404)"
cp "$T/plain" "$wp"; related 'WAI-3 | after | `src/a.js`'
held "nor because of a clash with a third one" "$r" ", Big River: its units can't be read: can't read page 1 of the pull requests of acme/gone: gh: Not Found (HTTP 404)"
cp "$T/plain" "$wp"; related 'WAI-2 | after | `src/a.js`'; uplan "Wait/WAI-2 Big River" "$so" WAI-2; r=", Big River: it isn't split into units yet"
held "a feature that isn't split yet, also after a clash" "$r" "$r"
cp "$T/plain" "$wp"
breakdown "Wait/WAI-2 Big River" acme/gone —; r=", Big River: its units can't be read: can't read page 1 of the pull requests of acme/gone: gh: Not Found (HTTP 404)"
held "a feature whose repository can't be read holds only what waits for it" "$r" "$r"
mv "$river" "$T/river"; r=": there is no such feature"
held "a feature that doesn't exist" "$r" "$r"
mv "$T/river" "$river"
breakdown "Wait/WAI-2 Big River" acme/demo WAI-1/WU3 —; pulls "71 merged WAI-1 WU1"; : >"$U/log"
held "two features that wait for each other" ", Big River: 0 of 2 units are merged" ", Big River: waiting"
[ "$(grep -c 'WAI-2.*Tech%20Plan' "$U/log")" = 2 ] && ok "the other one is looked up once" || bad "the other one is looked up once" "$(cat "$U/log")"
TATTY_UNITS_ALONE=1 says "alone, nothing is looked up" WAI-1 "$one
WU2	waiting	-
WU3	waiting	-
WU4	ready	-"
for c in WAI-2/ "WAI-2/WU1–WU2" wai-2 WU9; do
	breakdown "Wait/WAI-1 Boat" acme/demo "$c"
	expect "$c isn't something to wait for" 2 units WAI-1; has "  and it says so" "$T/out" "says WU1 depends on $c, which is not one of its units"
done
cp -r "$root/tools/fixtures/demo-draft" "$T/waits"; sed "s#^| WU1 \(.*\) | — | \(.*\)#| WU1 \1 | ABC-2/WU3 | \2#; s#^| WU2 \(.*\) | WU1 | #| WU2 \1 | WU1, ABC-2/WU3 | #" "$T/skeleton.good" >"$T/waits/skeleton.md"
[ "$(grep -c 'ABC-2/WU3' "$T/waits/skeleton.md")" = 2 ] && ok "a skeleton whose units wait for ABC-2/WU3" || bad "a skeleton whose units wait for ABC-2/WU3"
expect "  passes its check" 0 bash "$S/skeleton-check.sh" "$T/waits"
mv "$T/page-1.json" "$U/page-1.json"

# The cases that the app is tested with too, by pulls.rs in app/github-plans. Each
# also runs with Windows line endings, which Git could change in a file
for c in "$root/tools/fixtures/units/"*/; do
	c=${c%/}; n=${c##*/}
	for endings in unix windows; do
		rm -rf "$T/case"; cp -r "$c" "$T/case"
		find "$T/case" -type f -exec sed -i 's/\r$//' {} +
		[ $endings = unix ] || find "$T/case/plans" -type f -exec sed -i 's/$/\r/' {} +
		cut -f 1 "$T/case/expected.tsv" | uniq | while IFS= read -r feature; do
			GH_CASE="$T/case" units "$feature" 2>&1 | grep -v '^# ' | while IFS= read -r line; do printf '%s\t%s\n' "$feature" "$line"; done
		done >"$T/states"
		difference=$(diff "$T/case/expected.tsv" "$T/states") && ok "the shared case $n, with $endings line endings" || bad "the shared case $n, with $endings line endings" "$difference"
	done
done

echo "# features.sh"
FE="$S/features.sh"
C="$T/compare"; mkdir -p "$C"
git init -q --bare -b main "$C/origin.git"; git clone -q "$C/origin.git" "$C/a" 2>/dev/null
git -C "$C/a" symbolic-ref HEAD refs/heads/main; git -C "$C/a" config user.email t@t; git -C "$C/a" config user.name t; git -C "$C/a" config core.autocrlf false
# features <arguments>: features.sh with the stand-in, which serves the same plans
features() { PATH="$U/bin:$PATH" GH_DIR="$U" GH_PLANS="$C/origin.git" TATTY_PLANS_REPO=acme/plans bash "$FE" "$@"; }
# fplan <product/folder> <status> <repository or -> <files or -> [<row>...]: a plan with
# these files, separated by spaces, and rows under Other Features
fplan() {
	local d="$C/a/$1" s=$2 r=$3 l=$4 f; shift 4; mkdir -p "$d"
	{
		printf '# Plan\r\n\r\n- **Status:** %s\r\n- **ID:** %s\r\n- **Owner:** robin (before: sam until 2026-01-01)\r\n' "$s" "$(basename "$d" | cut -d' ' -f1)"
		[ "$r" = - ] || printf -- '- **Repository:** `%s`\r\n' "$r"
		printf '\r\n## Other Features\r\n| Feature | Link | Files or reason |\r\n|---|---|---|\r\n'
		[ $# = 0 ] || printf '| %s |\r\n' "$@"
		printf '\r\n## Affected Files\r\n| File | Status | Area |\r\n|---|---|---|\r\n'
		[ "$l" = - ] || for f in $l; do printf '| `%s` | changed | app |\r\n' "$f"; done
	} >"$d/$(basename "$d") - Tech Plan.md"
}
# funits <product/folder> <Depends on>[ = <file>]...: a breakdown with a unit for each,
# whose card changes the file
funits() {
	local d="$C/a/$1" n=0 c; shift
	{
		printf '# Breakdown\n\n- **Repo:** `acme/demo` · base `main`\n- **Go-ahead:** 2026-01-01, Sam: "go"\n\n## Work Units\n\n| ID | Depends on |\n|---|---|\n'
		for c in "$@"; do n=$((n + 1)); printf '| WU%s | %s |\n' $n "${c%% = *}"; done
		n=0
		for c in "$@"; do
			n=$((n + 1)); printf '\n## WU%s — Unit\n\n| | |\n|---|---|\n| **Needs revision** | 1 |\n' $n
			[ "${c#* = }" = "$c" ] || printf '\n### T0%s — Task\n\n**Files** (nothing outside this list)\n- change `%s`: like `src/quoted.js`\n\n**Steps**\n- change `src/step.js`\n' $n "${c#* = }"
		done
	} >"$d/$(basename "$d") - Task Breakdown.md"
}
# publish: put every plan on main
publish() { git -C "$C/a" add -A && git -C "$C/a" commit -q --allow-empty -m plans && git -C "$C/a" push -q origin main 2>/dev/null; }
# finds <name> <product/folder> [<line>...]: check prints exactly these lines
finds() {
	local n=$1 d=$2 want; shift 2; want=$(printf '%s\n' "$@")
	expect "$n" $(($# > 0)) features check "$C/a/$d"
	[ "$(cat "$T/out")" = "$want" ] && ok "  and prints just that" || bad "  and prints just that" "$(cat "$T/out")"
}
# lists <name> <output> <arguments>: the command prints exactly that
lists() { local n=$1 want=$2; shift 2; expect "$n" 0 features "$@"; [ "$(cat "$T/out")" = "$want" ] && ok "  and prints just that" || bad "  and prints just that" "$(cat "$T/out")"; }

for w in check waiting overview files clash undecided link unheld circle feature before unit unread; do
	bash "$FE" -h 2>&1 | grep -qw -- "$w" || bad "the usage describes $w"
done
expect "the usage" 2 bash "$FE" -h
expect "no command" 2 features; expect "an unknown command" 2 features compare "$C/a"
expect "an identifier in small letters" 2 features waiting "$C/a" cat-1

# Clashes. CAT-1 is the feature that is checked, DOG another product
boat="Cats/CAT-1 Boat" pond="Cats/CAT-2 Pond" kennel="Dogs/DOG-1 Kennel" so="Signed off 2026-01-01 · **Revision:** 1"
fplan "$boat" "Draft (not signed off)" acme/demo "src/a.js src/b.js"
fplan "$pond" "Draft · **Stage:** Scope" acme/demo "src/c.js"; publish
finds "no shared file" "$boat"
fplan "$pond" "Draft · **Stage:** Scope" acme/demo "src/c.js src/a.js"; publish
c2="clash	CAT-2	$pond	Draft	robin"
finds "a clash between two drafts" "$boat" "$c2	src/a.js"
finds "  seen from the other side too" "$pond" "clash	CAT-1	$boat	Draft (not signed off)	robin	src/a.js"
fplan "$pond" "Draft" acme/demo "lib/{x, a}.js"; publish; finds "the end of a path is not the path" "$boat"
fplan "$pond" "Draft" acme/demo "src/"; publish; finds "a folder and the files in it" "$boat" "$c2	src/a.js, src/b.js"
fplan "$pond" "Draft" acme/demo -; printf '| `src/{a, d}.js`, `src/{b, e}.js` | new |\r\n| `src/z.js` | **unchanged** |\r\n' >>"$C/a/$pond/CAT-2 Pond - Tech Plan.md"; publish
finds "names in braces, twice in one cell" "$boat" "$c2	src/a.js, src/b.js"
fplan "$boat" "Draft" acme/demo "src/z.js"; finds "a file that stays unchanged is no clash" "$boat"
fplan "$boat" "Draft" acme/demo "src/a.js src/b.js"
fplan "$pond" "Draft" acme/demo -; printf '\r\n## Steps\r\n````markdown\r\n```\r\n## Affected Files\r\n| File | Status |\r\n|---|---|\r\n| `src/a.js` | new |\r\n````\r\n' >>"$C/a/$pond/CAT-2 Pond - Tech Plan.md"; publish
finds "a list that a plan only quotes" "$boat"
finds "a plan without a list of files" "$pond" "files	this plan has no list of files yet"
for s in "Shipped 2026-01-02" "Dropped 2026-01-02 · **Reason:** no need"; do
	fplan "$pond" "$s" acme/demo "src/a.js"; publish; finds "no clash with one that is ${s%% *}" "$boat"
done
fplan "$pond" "Draft" acme/demo "README.md docs/a.md docs/"; fplan "$boat" "Draft" acme/demo "README.md docs/a.md"; publish
finds "documentation that both change is no clash" "$boat"
fplan "$boat" "Draft" acme/demo "src/a.js src/b.js"
expect "a folder that isn't a feature's" 2 features check "$C/a/Cats"
mkdir -p "$C/a/Cats/CAT-9 None"; expect "a folder without a plan" 2 features check "$C/a/Cats/CAT-9 None"; has "says so" "$T/out" "no \"CAT-9 None - Tech Plan.md\""

# The same paths, one at a time, in two features and in two units side by side
for f in README.md docs/a.md src/docs/a.md CLAUDE.md src/a.md; do
	fplan "$pond" "Draft" acme/demo "$f"; publish; fplan "$boat" "Draft" acme/demo "$f"
	features check "$C/a/$boat" >"$T/out" 2>&1; a=$?
	side_by_side "$f"; bash "$S/skeleton-check.sh" "$D" >"$T/out" 2>&1; b=$?
	want=0; [ $f != src/a.md ] || want=1
	[ "$a $b" = "$want $want" ] && ok "both scripts agree whether $f is documentation" || bad "both scripts agree whether $f is documentation" "features.sh $a, skeleton-check.sh $b, wanted $want"
done
cp "$T/skeleton.good" "$D/skeleton.md"; cp "$T/plan.good" "$PL"

# Repositories
fplan "$pond" "Shipped 2026-01-02" - -; fplan "$boat" "Draft" acme/demo "src/a.js src/b.js"
fplan "$kennel" "$so" Acme/Demo "src/b.js"; publish
c1="clash	DOG-1	$kennel	Signed off 2026-01-01	robin"
finds "a clash across products, whatever the capitals" "$boat" "$c1	src/b.js"
fplan "$kennel" "$so" acme/other "src/b.js"; publish; finds "none for another repository" "$boat"
fplan "$kennel" "$so" - "src/b.js"; publish; finds "none with another product that names no repository" "$boat"
funits "$kennel" —; publish; finds "the repository in the breakdown counts" "$boat" "$c1	src/b.js"
rm "$C/a/$kennel/"*Breakdown.md
fplan "Dogs/DOG-2 Leash" "Shipped 2026-01-02" acme/other -; fplan "Dogs/DOG-10 Bone" "Shipped 2026-01-02" acme/demo -; publish
finds "or else that of the product's plan with the highest number" "$boat" "$c1	src/b.js"
rm -r "$C/a/Dogs"; fplan "$pond" "Draft" - "src/a.js"; fplan "$boat" "Draft" - "src/a.js"; publish
finds "without any, the plans of one product are compared" "$boat" "$c2	src/a.js"

# Rows. A row covers its files from either side
fplan "$boat" "Draft" acme/demo "src/a.js src/b.js"
for k in after beside; do
	fplan "$pond" "Draft" acme/demo "src/a.js" "CAT-1 | $k | \`src/a.js\`"; publish
	finds "a clash that the other plan covers with $k" "$boat"; finds "  and from its own side" "$pond"
done
fplan "$pond" "Draft" acme/demo "src/a.js src/b.js" 'CAT-1 | beside | `src/a.js`'; publish
finds "a new shared file is a clash again" "$boat" "$c2	src/b.js"
fplan "$pond" "Draft" acme/demo "src/a.js" 'CAT-1 | needs | See `src/a.js`'; publish; finds "a needs row covers nothing" "$boat" "$c2	src/a.js"
fplan "$pond" "Draft" acme/demo "src/a.js src/b.js" 'CAT-1 | undecided | `src/a.js` · asked: this one goes after CAT-1'; publish
u2="undecided	CAT-2	$pond	Draft	robin	src/a.js	CAT-2 goes after CAT-1"
finds "an undecided clash, beside a new one" "$boat" "$c2	src/b.js" "$u2"
fplan "$pond" "Draft" acme/demo "src/a.js" 'CAT-1 | undecided | `src/a.js` · asked: this one goes after CAT-1'; publish
finds "an undecided clash" "$boat" "$u2"
finds "  from both sides" "$pond" "undecided	CAT-1	$boat	Draft	robin	src/a.js	CAT-2 goes after CAT-1"
fplan "$pond" "Draft" acme/demo "src/a.js" 'CAT-1 | undecided | `src/a.js`'; publish; finds "  without an order" "$boat" "undecided	CAT-2	$pond	Draft	robin	src/a.js	-"
fplan "$boat" "Draft" acme/demo "src/a.js src/b.js" 'CAT-2 | beside | `src/a.js`'; publish
finds "once one plan has the answer, neither side reports it" "$boat"; finds "  nor the other" "$pond"

# Links
fplan "$pond" "$so" acme/demo "src/c.js"
fplan "$boat" "$so" acme/demo "src/a.js" "CAT-7 | needs | A mast"; publish
finds "a row that names a missing feature" "$boat" "link	row	CAT-7	there is no such feature"
fplan "$boat" "$so" acme/demo "src/a.js" "CAT-2 | needs | Water"; finds "without a breakdown, waits are left out" "$boat"
funits "$boat" — CAT-2/WU1 CAT-7
finds "waits for a feature that isn't split and for a missing one" "$boat" "link	WU2	CAT-2/WU1	the feature isn't split into units yet" "link	WU3	CAT-7	there is no such feature"
funits "$pond" — —; publish; funits "$boat" — CAT-2/WU2 CAT-2/WU9 WU8
finds "waits for a missing unit" "$boat" "link	WU3	CAT-2/WU9	there is no such unit" "link	WU4	WU8	there is no such unit"
fplan "$pond" "Dropped 2026-01-02" acme/demo -; rm "$C/a/$pond/"*Breakdown.md; publish; funits "$boat" — CAT-2/WU2
finds "a dropped feature that is needed" "$boat" "link	row	CAT-2	it is needed, but was dropped"
fplan "$boat" "$so" acme/demo "src/a.js" 'CAT-2 | after | `src/a.js`'; finds "but not one that it only clashed with" "$boat"
fplan "$pond" "Shipped 2026-01-02" acme/demo -; publish; finds "nor a unit of one that has shipped" "$boat"

# Rows that no unit waits for
fplan "$pond" "$so" acme/demo "src/a.js"; funits "$pond" — —
fplan "$boat" "$so" acme/demo "src/b.js" "CAT-2 | needs | Water"; publish
funits "$boat" — WU1; finds "a needed feature that no unit waits for" "$boat" "unheld	CAT-2	needs	-	-"
funits "$boat" — CAT-2/WU1; finds "a wait for one unit of it is enough" "$boat"
fplan "$boat" "$so" acme/demo "src/a.js src/b.js" 'CAT-2 | after | `src/a.js`'
funits "$boat" "— = src/a.js" "CAT-2 = src/a.js" "WU2 = src/a.js" "— = src/b.js"
finds "a unit that changes a shared file and doesn't wait" "$boat" "unheld	CAT-2	after	WU1	src/a.js"
funits "$boat" "— = src/b.js" "CAT-2 = src/a.js" "WU2 = src/a.js"; finds "all of them wait, one through another" "$boat"
funits "$boat" "— = src/a.js"; finds "nobody waits after a clash" "$boat" "unheld	CAT-2	after	-	-" "unheld	CAT-2	after	WU1	src/a.js"

# Circles
fplan "$pond" "$so" acme/demo "src/c.js"; fplan "$boat" "$so" acme/demo "src/a.js"
funits "$pond" — CAT-1/WU1; publish; funits "$boat" — CAT-2/WU1; finds "each needs an early unit of the other" "$boat"
funits "$boat" CAT-2/WU2 WU1; finds "a real circle" "$boat" "circle	CAT-1/WU1, CAT-2/WU2"
funits "$pond" — "WU1, CAT-1/WU2"; publish; funits "$boat" — CAT-2; finds "a circle through a whole feature" "$boat" "circle	CAT-1/WU2, CAT-2/WU2"
funits "$boat" WU2 WU1 —; finds "a circle within the feature" "$boat" "circle	CAT-1/WU1, CAT-1/WU2"
fplan "Cats/CAT-3 Reed" "$so" acme/demo "src/d.js"; funits "Cats/CAT-3 Reed" CAT-2/WU1; funits "$pond" CAT-3/WU1; publish
funits "$boat" CAT-2; finds "a circle of other features only" "$boat"
rm "$C/a/$pond/"*Breakdown.md; rm -r "$C/a/Cats/CAT-3 Reed"; publish; finds "a whole feature that isn't split leads nowhere" "$boat"

# Who waits, and the overview
heron="Cats/CAT-4 Heron" frog="Cats/CAT-5 Frog" newt="Cats/CAT-10 Newt"
fplan "$boat" "$so" acme/demo "src/a.js src/b.js"; funits "$boat" — WU1
fplan "$pond" "Signed off 2026-01-03 · **Revision:** 1" acme/demo "src/a.js" 'CAT-1 | after | `src/a.js`' "CAT-1 | needs | A mast"; funits "$pond" — CAT-1/WU1 "WU1, CAT-1"
fplan "$heron" "Shipped 2026-01-02" - - "CAT-1 | needs | A mast"
fplan "$frog" "$so" acme/gone "src/a.js"; funits "$frog" — CAT-1/WU2; sed -i 's#acme/demo#acme/gone#' "$C/a/$frog/"*Breakdown.md
fplan "$newt" "Draft" acme/demo - "CAT-1 | needs | A mast" "CAT-7 | needs | A tail"
fplan "$kennel" "Draft" acme/demo "src/b.js" 'CAT-1 | undecided | `src/b.js`'; publish
expect "an older checkout" 0 git -C "$C/a" reset -q --hard HEAD~1; before=$(git -C "$C/a" rev-parse HEAD)
lists "who waits, also in other ways than with a row" "CAT-10	$newt	robin	needs	-
CAT-2	$pond	robin	after, needs	WU2, WU3
CAT-5	$frog	robin	-	WU2" waiting "$C/a" CAT-1
lists "nobody waits" "" waiting "$C/a" DOG-1
mv "$U/page-1.json" "$T/page-1.json"; pulls "81 merged CAT-1 WU1" "82 open CAT-2 WU1"
cat >"$T/dogs" <<EOF
feature	Dogs	DOG-1 Kennel	Draft	robin
link	undecided	$boat	\`src/b.js\`
clash	CAT-1	$boat	Signed off 2026-01-01	robin	src/b.js
EOF
cat >"$T/cats" <<EOF
feature	Cats	CAT-1 Boat	Signed off 2026-01-01	robin
link	before	$pond	\`src/a.js\`
clash	DOG-1	$kennel	Draft	robin	src/b.js
unit	WU1	done	https://example.test/81
unit	WU2	ready	-
feature	Cats	CAT-2 Pond	Signed off 2026-01-03	robin
link	after	$boat	\`src/a.js\`
link	needs	$boat	A mast
unit	WU1	in-review	https://example.test/82
unit	WU2	ready	-
unit	WU3	waiting	-
unit	# WU3 waits for CAT-1, Boat: 1 of 2 units are merged
feature	Cats	CAT-4 Heron	Shipped 2026-01-02	robin
feature	Cats	CAT-5 Frog	Signed off 2026-01-01	robin
unread	can't read page 1 of the pull requests of acme/gone: gh: Not Found (HTTP 404)
feature	Cats	CAT-10 Newt	Draft	robin
link	needs	$boat	A mast
link	needs	CAT-7	A tail
files	this plan has no list of files yet
EOF
lists "the overview of a product goes on past a feature that can't be read" "$(cat "$T/cats")" overview "$C/a" Cats
lists "the overview of all products" "$(cat "$T/cats" "$T/dogs")" overview "$C/a"
[ -z "$(git -C "$C/a" status --porcelain)" ] && [ "$(git -C "$C/a" rev-parse HEAD)" = "$before" ] && ok "nothing is changed or saved" || bad "nothing is changed or saved" "$(git -C "$C/a" status --porcelain)"
expect "a product that doesn't exist" 2 features overview "$C/a" Birds; has "says so" "$T/out" "no product Birds"
mkdir "$C/a/Birds"; echo "- An idea" >"$C/a/Birds/Ideas.md"; publish; git -C "$C/a" pull -q --rebase origin main 2>/dev/null; publish
lists "a product that has only ideas" "" overview "$C/a" Birds
mkdir "$C/a/Cats/Design"; echo "# Vision" >"$C/a/Cats/Design/Vision.md"; publish
[ -n "$(git -C "$C/origin.git" ls-tree -r --name-only main -- Cats/Design/Vision.md)" ] && ok "a design document on main" || bad "a design document on main"
lists "leaves the overview as it is" "$(cat "$T/cats" "$T/dogs")" overview "$C/a"
mv "$C/origin.git" "$C/away.git"; expect "plans that can't be fetched" 2 features check "$C/a/$boat"; has "says so" "$T/out" "can't read main"; mv "$C/away.git" "$C/origin.git"
mv "$T/page-1.json" "$U/page-1.json"

echo "# ship-plan.sh"
SH="$S/ship-plan.sh"
DL="$T/ship/Map"; mkdir -p "$DL"; DP="$DL/Map - Tech Plan.md" DD="$DL/Map - Decisions.md"
cat >"$DP" <<'EOF'
# Map: Tech Plan

- **Status:** Signed off 2026-01-01 · **Revision:** 1 (see Change Log)

## Requirements
- **R1:** The map opens. It is never empty, whatever the
  screen: a phone | a PC. ^r1
- **R2:** It shows:
  - roads; and
  - rivers. ^r2
- **R3 (removed 2026-01-02, rev 1):** It sings. ^r3
- **R4:** ~~It dances.~~ (removed 2026-01-02, rev 1) ^r4
- **R5:** It prints. A removed road is gone (removed 2025-01-01, rev 9). ^r5

## Approach
- **A1** One file.

Some other text, not part of it (R1).

## Scope
- **S1:** Not a globe. ^s1
  - Why: too round.
- **C1:** Fast. ^c1

## Decisions
| # | Decision | Outcome | Proposal |
|---|---|---|---|
| CD1 | Where tiles live | On disk, as `a\|b` | |
| CD2 | ~~Whether to cache~~ (removed 2026-01-02, rev 1) | ~~Yes~~ | |
| NB1 | Colours | Green | Blue | |

### §1. Step
- Uses **T1** and R1.
EOF
expect "a first list" 0 bash "$SH" list "$DL/"
cat >"$T/want" <<'EOF'
# Map: Decisions

- **Plan:** revision 1

## For you to judge

| Entry | What was decided | Where it lives now, or why it ended |
|---|---|---|
| R1 | The map opens. It is never empty, whatever the screen: a phone \| a PC. | |
| R2 | It shows: · roads; and · rivers. | |
| R5 | It prints. A removed road is gone (removed 2025-01-01, rev 9). | |
| A1 | One file. | |
| S1 | Not a globe. · Why: too round. | |
| C1 | Fast. | |
| CD1 | Where tiles live: On disk, as `a\|b` | |
| NB1 | Colours: Green | |

## Shown by the code, or ended with the plan

| Entry | What was decided | Where it lives now, or why it ended |
|---|---|---|
EOF
cmp -s "$DD" "$T/want" && ok "has every entry in whole, without the removed ones" || bad "has every entry in whole, without the removed ones" "$(diff "$DD" "$T/want")"
expect "a list with nothing filled in" 1 bash "$SH" check "$DL"
[ "$(wc -l <"$T/out" | tr -d ' ')" = 8 ] && ok "has a line for each entry" || bad "has a line for each entry" "$(cat "$T/out")"
has "that names it" "$T/out" "R1 has no place yet: The map opens."
# Fill every cell, and move two rows to the second table
sed -i -E '/^\| [A-Z]+[0-9]+ /s/\| \|$/| docs\/map.md |/' "$DD"
sed -i 's/^\(| R2 .*\) docs.map.md |$/\1 [Map \\| roads](docs\/map.md#a) and `x\\|y` |/' "$DD"
{ grep -vE '^\| (C1|S1) ' "$DD"; grep -E '^\| S1 ' "$DD"; grep -E '^\| C1 ' "$DD"; } >"$T/list" && cp "$T/list" "$DD"
expect "a filled list" 0 bash "$SH" check "$DL"
bash "$SH" list "$DL" >/dev/null; sort "$DD" >"$T/sorted"; sort "$T/list" | cmp -s - "$T/sorted" && ok "a second run changes nothing" || bad "a second run changes nothing" "$(diff "$T/list" "$DD")"
has "not a cell with a link and a bar" "$DD" '| [Map \| roads](docs/map.md#a) and `x\|y` |'
[ "$(sed -n '/^## Shown/,$p' "$DD" | grep -cE '^\| (S1|C1) ')" = 2 ] && ok "nor where a row was moved to" || bad "nor where a row was moved to"
sed -i 's/never empty/never blank/; s/too round/too big/' "$DP"; bash "$SH" list "$DL" >/dev/null
has "an entry with new words loses its place" "$DD" "| R1 | The map opens. It is never blank, whatever the screen: a phone \\| a PC. | |"
sed -n '/^## Shown/,$p' "$DD" >"$T/out"; has "and stays in its table" "$T/out" "| S1 | Not a globe. · Why: too big. | |"
has "the others keep theirs" "$DD" "| A1 | One file. | docs/map.md |"
expect "it is reported" 1 bash "$SH" check "$DL"; [ "$(cut -d: -f1 "$T/out" | tr '\n' ,)" = "R1 has no place yet,S1 has no place yet," ] && ok "and nothing else is" || bad "and nothing else is" "$(cat "$T/out")"
sed -i -E '/^\| [A-Z]+[0-9]+ /s/\| \|$/| docs\/map.md |/' "$DD"
sed -i 's/Revision:\*\* 1/Revision:** 2/; s/One file\./Two files./; s/^- \*\*C1:/- **C2:** Small.\n&/' "$DP"
expect "a list older than the plan" 1 bash "$SH" check "$DL"
has "says so" "$T/out" "made from revision 1, but the plan is at revision 2"; has "and names the new entry" "$T/out" "C2 has no row: Small."
sed -i 's/^- \*\*C1:\*\* Fast\./- **C1:** ~~Fast.~~ (removed 2026-01-05, rev 2)/' "$DP"
bash "$SH" list "$DL" >/dev/null; has "a new list has the new revision" "$DD" "- **Plan:** revision 2"
hasnt "no row for a removed entry" "$DD" "| C1 |"; has "no place for a reworded one" "$DD" "| A1 | Two files. | |"; has "and the other places" "$DD" "| CD1 | Where tiles live: On disk, as \`a\\|b\` | docs/map.md |"
sed 's/$/\r/' "$DP" >"$T/crlf"; cp "$DD" "$T/list"; cp "$T/crlf" "$DP"; bash "$SH" list "$DL" >/dev/null; cmp -s "$T/list" "$DD" && ok "the same list from a CRLF plan" || bad "the same list from a CRLF plan"
rm "$DD"; expect "no list" 1 bash "$SH" check "$DL"; has "says so" "$T/out" "there is no list"
sed -i 's/Signed off.*/Draft/' "$DP"; expect "a draft needs no list" 1 bash "$SH" list "$DL"
expect "a folder without a plan" 2 bash "$SH" list "$T/empty"

# Cutting. The plans are on main of the stand-in repository of save-plan.sh, and
# the pull requests are those of the stand-in for gh.
# ship <arguments>: ship-plan.sh with both
ship() { PATH="$U/bin:$PATH" GH_DIR="$U" GH_PLANS="$G/origin.git" TATTY_PLANS_REPO=acme/plans bash "$SH" "$@"; }
# Straight to main, because these plans are too short for the check at a sign-off
straight() { { git -C "$1" add . && git -C "$1" commit -qm x && git -C "$1" pull -q --rebase origin main && git -C "$1" push -q origin main; } >"$T/out" 2>&1 || bad "push ${1##*/}" "$(cat "$T/out")"; }
clone s; C="$G/s/Acme"
# feature <folder> <status> [<identifier>]: a plan with one entry, a breakdown of
# three units, a draft folder and a filled list, all on main
feature() {
	local d="$C/$1" n
	mkdir -p "$d/.tt/$1 - Plan/parts"; echo part >"$d/.tt/$1 - Plan/parts/1.md"; echo hidden >"$d/.note"
	plan s "Acme/$1" "$2" "- **R1:** It works. ^r1

## Steps

- **Waiting for approval:** [#8](https://example.test/plans/8) · an example, not in the header" "${3:-}"
	{
		printf '# Task Breakdown\n\n- **Repo:** `acme/demo`\n- **Go-ahead:** 2026-01-01\n\n## Work Units\n\n| ID | Depends on |\n|---|---|\n| WU1 | — |\n| WU2 | WU1 |\n| WU3 | WU2 |\n'
		for n in 1 2 3; do printf '\n## WU%s — Unit\n\n| | |\n|---|---|\n| **Needs revision** | 1 |\n' $n; done
	} >"$d/$1 - Task Breakdown.md"
	if [ "${2#Signed}" != "$2" ]; then bash "$SH" list "$d" >/dev/null; sed -i 's/^\(| R1 .*\)| |$/\1| docs |/' "$d/$1 - Decisions.md"; fi
	straight "$d"
}
# cant <name> <words> <arguments>: the cut is refused, says why, and changes nothing
cant() {
	local n=$1 w=$2 main; shift 2; main=$(git -C "$G/origin.git" rev-parse main)
	(cd "$C" && find . -type f -exec cksum {} + | sort) >"$T/before"
	expect "$n" 1 ship cut "$@"; has "  and says why" "$T/out" "$w"
	(cd "$C" && find . -type f -exec cksum {} + | sort) | cmp -s - "$T/before" && [ "$(git -C "$G/origin.git" rev-parse main)" = "$main" ] && ok "  and changes nothing" || bad "  and changes nothing"
}
# pulls <pr output>...: the only pull requests there are
pulls() { rm -f "$U"/page-*.json; printf '%s\n' "$@" | jq -s . >"$U/page-1.json"; }
so="Signed off 2026-01-01 · **Revision:** 1"
feature "ACM-30 Fire & Ice" "$so"; X="$C/ACM-30 Fire & Ice"; XP="$X/ACM-30 Fire & Ice - Tech Plan.md" XD="$X/ACM-30 Fire & Ice - Decisions.md"
one=$(pr 41 merged "$(printf 'Tatty-Unit: ACM-30 WU1 r1\n\n## For you to check\n\n- [ ] It burns & freezes\n- [x] It opens')")
two=$(pr 42 merged "$(printf 'Tatty-Unit: ACM-30 WU2 r1\n\n## For you to check\n\n- [ ] It melts')")
three=$(pr 43 merged "Tatty-Unit: ACM-30 WU3 r1")
OK=(--what "Fire & ice, with \\n in it." --docs "[Fire](https://example.test/fire)")
pulls "$one" "$two"
cant "a unit that was never built" "WU3 is ready" "$X" "${OK[@]}"
pulls "$one" "$two" "$(pr 43 draft "Tatty-Unit: ACM-30 WU3 r1")"
cant "a unit that isn't merged" "WU3 is building: https://example.test/43" "$X" "${OK[@]}"
pulls "$one" "$two" "$three"
cant "no documentation" "give at least one --docs" "$X" --what "Fire."
echo more >>"$X/.note"; cant "a changed file" "Acme/ACM-30 Fire & Ice/.note" "$X" "${OK[@]}"; echo hidden >"$X/.note"
echo x >"$X/new.md"; cant "a new file" "Acme/ACM-30 Fire & Ice/new.md" "$X" "${OK[@]}"
echo new.md >>"$G/s/.git/info/exclude"; cant "even one that Git ignores" "Acme/ACM-30 Fire & Ice/new.md" "$X" "${OK[@]}"; rm "$X/new.md"
mv "$X/.note" "$T/note"; cant "a deleted file" "Acme/ACM-30 Fire & Ice/.note" "$X" "${OK[@]}"; mv "$T/note" "$X/.note"
echo late >>"$X/.note"; git -C "$G/s" commit -qam late; cant "a commit that is not on GitHub" "Acme/ACM-30 Fire & Ice/.note" "$X" "${OK[@]}"; git -C "$G/s" reset -q --hard origin/main
clone t; echo else >"$G/t/Acme/ACM-30 Fire & Ice/other.md"; bash "$SP" "$G/t/Acme/ACM-30 Fire & Ice" x >/dev/null
cant "a file that another thread saved since" "Acme/ACM-30 Fire & Ice/other.md" "$X" "${OK[@]}"; git -C "$G/s" pull -q origin main 2>/dev/null
resave() { bash "$SP" "$X" x >"$T/out" 2>&1 || bad "save again" "$(cat "$T/out")"; }
sed -i 's/| docs |$/| |/' "$XD"; resave; cant "an entry without a place" "R1 has no place yet" "$X" "${OK[@]}"
sed -i '/^| R1/d' "$XD"; resave; cant "an entry without a row" "R1 has no row" "$X" "${OK[@]}"
sed -i 's/^- \*\*R1:/- **Waiting for approval:** [#9](https:\/\/example.test\/plans\/9) · revision 2\n&/' "$XP"
rm "$XD"; bash "$SH" list "$X" >/dev/null; sed -i 's/^\(| R1 .*\)| |$/\1| docs |/' "$XD"; resave; pulls "$one" "$two" "$three"
cant "a change that waits for its approval" "- a change to the plan still waits for its approval: https://example.test/plans/9" "$X" "${OK[@]}"
[ "$(grep -c '^- ' "$T/out")" = 1 ] && ok "  as the only reason" || bad "  as the only reason" "$(cat "$T/out")"
sed -i '/Waiting for approval/d' "$XP"
rm "$XD"; resave; cant "no list at all" "there is no list" "$X" "${OK[@]}"
bash "$SH" list "$X" >/dev/null; sed -i 's/^\(| R1 .*\)| |$/\1| docs |/' "$XD"; sed -i 's/Revision:\*\* 1/Revision:** 2/' "$XP"; resave
cant "a list older than the plan" "made from revision 1" "$X" "${OK[@]}"
sed -i 's/Signed off/Draft, not signed off/' "$XP"; resave; cant "a draft" "its Status is: Draft" "$X" "${OK[@]}"
sed -i 's/Draft, not signed off/Signed off/' "$XP"; rm "$XD"; straight "$X"; pulls "$one"; echo x >"$X/new.md"; sed -i '/ID:/d' "$XP"
cant "several reasons" "new.md" "$X" --what "Fire."
for w in "WU2 is ready" "there is no list" "at least one --docs"; do has "  all are given: $w" "$T/out" "$w"; done
rm "$X/new.md"; git -C "$G/s" checkout -q -- Acme; cant "a new name without an identifier" "must start with an identifier" "$X" "${OK[@]}" --name "Fire"
cant "a new name that exists" "already exists" "$X" "${OK[@]}" --name "Chat"
expect "no sentence" 2 ship cut "$X" --docs x; expect "an option without its value" 2 ship cut "$X" --what
expect "a product folder" 2 ship cut "$C" "${OK[@]}"
bash "$SH" list "$X" >/dev/null; sed -i 's/^\(| R1 .*\)| |$/\1| docs |/' "$XD"; resave; pulls "$one" "$two" "$three"

# A cut that can't be sent is undone, and the same command works afterwards
echo loose >>"$C/Chat/Chat - Tech Plan.md"; echo '- Loose idea' >>"$C/Ideas.md"
git -C "$G/s" status --porcelain >"$T/dirty"; head=$(git -C "$G/s" rev-parse HEAD); full=$(git -C "$G/origin.git" rev-parse main)
: >"$G/shut"
# undone <name>: the checkout is as it was
undone() {
	[ "$(git -C "$G/s" status --porcelain)" = "$(cat "$T/dirty")" ] && [ "$(git -C "$G/s" rev-parse HEAD)" = "$head" ] && [ "$(cat "$X/.tt/ACM-30 Fire & Ice - Plan/parts/1.md")" = part ] &&
		ok "$1" || bad "$1" "$(git -C "$G/s" status --porcelain)"
}
expect "a cut that can't be sent" 2 ship cut "$X" "${OK[@]}"
has "says that nothing was" "$T/out" "Nothing has reached GitHub"; has "and what to do" "$T/out" "run the same cut again"; undone "the folder is as it was"
expect "nor under a new name" 2 ship cut "$X" "${OK[@]}" --name "ACM-31 Fire"; undone "and is as it was again"
[ ! -e "$C/ACM-31 Fire" ] && ok "with no folder of the new name" || bad "with no folder of the new name"
rm "$G/shut"
expect "an identifier that is taken" 1 ship cut "$X" "${OK[@]}" --name "ACM-1 Fire"; has "is refused by the save" "$T/out" "ACM-1 already belongs to"; undone "which leaves it as it was too"

expect "the same cut once it can be sent" 0 ship cut "$X" "${OK[@]}"
has "links the record" "$T/out" "https://github.com/acme/plans/blob/main/Acme/ACM-30%20Fire%20%26%20Ice/ACM-30%20Fire%20%26%20Ice%20-%20Tech%20Plan.md"
cat >"$T/want" <<EOF
# Fire & Ice

- **Status:** Shipped $(date +%F)
- **ID:** ACM-30

This is history. How it works now is in the code and its documentation, never here.

- **What shipped:** Fire & ice, with \\n in it.
- **Documented in:** [Fire](https://example.test/fire)
- **Pull requests:** [#41](https://example.test/41), [#42](https://example.test/42), [#43](https://example.test/43)
- **Left unticked:** It burns & freezes; It melts
- **Full plan:** https://github.com/acme/plans/tree/$full/Acme/ACM-30%20Fire%20%26%20Ice
EOF
on_main "Acme/ACM-30 Fire & Ice/ACM-30 Fire & Ice - Tech Plan.md" | cmp -s - "$T/want" && ok "main has the record" || bad "main has the record" "$(diff "$XP" "$T/want")"
[ "$(git -C "$G/origin.git" ls-tree -r --name-only main -- "Acme/ACM-30 Fire & Ice" | wc -l | tr -d ' ')" = 1 ] && ok "and nothing else of it" || bad "and nothing else of it"
[ "$(git -C "$G/origin.git" ls-tree -r --name-only "$full" -- "Acme/ACM-30 Fire & Ice" | wc -l | tr -d ' ')" = 6 ] && ok "the linked commit has every file" || bad "the linked commit has every file"
has "other changes stay" "$C/Chat/Chat - Tech Plan.md" "loose"
main=$(git -C "$G/origin.git" rev-parse main)
expect "cutting it again" 0 ship cut "$X" "${OK[@]}"; has "says it is done" "$T/out" "is cut already: Shipped"
[ "$(git -C "$G/origin.git" rev-parse main)" = "$main" ] && ok "and changes nothing" || bad "and changes nothing"
expect "also from a checkout that is behind" 0 ship cut "$G/t/Acme/ACM-30 Fire & Ice" "${OK[@]}"; has "says so there" "$T/out" "is cut already"

# A folder without an identifier gets one with the cut. It is on main from before,
# and has no owner either.
git -C "$G/s" checkout -q -- Acme; mkdir -p "$C/Old Mill"; PLAN_OWNER='' plan s "Acme/Old Mill" "$so"; git -C "$G/s" add Acme; git -C "$G/s" commit -qm old; git -C "$G/s" push -q origin main 2>/dev/null
PLAN_OWNER='' feature "Old Mill" "$so"
pulls "$(pr 51 merged "Tatty-Unit: Acme/Old Mill WU1 r1")" "$(pr 52 merged "Tatty-Unit: Acme/Old Mill WU2 r1")" "$(pr 53 merged "Tatty-Unit: Acme/Old Mill WU3 r1")"
cant "a feature without an identifier" "the plan has no identifier" "$C/Old Mill" "${OK[@]}"
full=$(git -C "$G/origin.git" rev-parse main)
expect "with one in its new name" 0 ship cut "$C/Old Mill" "${OK[@]}" --docs second --name "ACM-32 Old Mill"
on_main "Acme/ACM-32 Old Mill/ACM-32 Old Mill - Tech Plan.md" >"$T/out"
has "the record has it" "$T/out" "- **ID:** ACM-32"; has "and the name" "$T/out" "# Old Mill"; has "both links" "$T/out" "- **Documented in:** [Fire](https://example.test/fire), second"
has "no check was left" "$T/out" "- **Left unticked:** none"; has "the full plan is under the old name" "$T/out" "/tree/$full/Acme/Old%20Mill"
git -C "$G/origin.git" ls-tree -r --name-only main >"$T/out"; hasnt "which main no longer has" "$T/out" "Acme/Old Mill/"
expect "the same command again" 0 ship cut "$C/Old Mill" "${OK[@]}" --name "ACM-32 Old Mill"; has "says it is done" "$T/out" "ACM-32 Old Mill is cut already"

# Dropped features
feature "ACM-33 Barn" "$so"; B="$C/ACM-33 Barn"
sed -i 's/Status:\*\*.*/Status:** Dropped 2026-02-03 · **Reason:** no cows\n- **Waiting for approval:** [#9](https:\/\/example.test\/plans\/9) · revision 2 · holds WU2/' "$B/ACM-33 Barn - Tech Plan.md"; rm "$B/ACM-33 Barn - Decisions.md"
bash "$SP" "$B" dropped >/dev/null 2>&1
one=$(pr 61 merged "Tatty-Unit: ACM-33 WU1 r1")
for st in draft open; do
	pulls "$one" "$(pr 62 $st "Tatty-Unit: ACM-33 WU2 r1")"
	cant "a dropped feature with a pull request that is $st" "WU2 is $([ $st = draft ] && echo building || echo in-review): https://example.test/62" "$B" --what "The door."
done
pulls "$one" "$(pr 62 open "Tatty-Unit: ACM-33 WU2 r0")"; cant "or out of date" "WU2 is out-of-date" "$B" --what "The door."
pulls "$one" "$(pr 62 closed "Tatty-Unit: ACM-33 WU2 r1")"
expect "with merged and unbuilt units, and a change that waited" 0 ship cut "$B" --what "The door."
on_main "Acme/ACM-33 Barn/ACM-33 Barn - Tech Plan.md" >"$T/out"
has "keeps its date and reason" "$T/out" "- **Status:** Dropped 2026-02-03 · **Reason:** no cows"; has "says what was merged" "$T/out" "- **What was merged:** The door."
has "and links it" "$T/out" "- **Pull requests:** [#61](https://example.test/61)"; has "without documentation" "$T/out" "- **Documented in:** none"
expect "cutting that again" 0 ship cut "$B" --what "The door."; has "is done too" "$T/out" "is cut already: Dropped"
pulls; plan s "Acme/ACM-34 Pig" "Dropped 2026-02-04 · **Reason:** muddy"; bash "$SP" "$C/ACM-34 Pig" x >/dev/null 2>&1
expect "a dropped draft with only its plan" 0 ship cut "$C/ACM-34 Pig" --what "nothing"
on_main "Acme/ACM-34 Pig/ACM-34 Pig - Tech Plan.md" >"$T/out"; has "becomes a record" "$T/out" "- **Full plan:** https://github.com/acme/plans/tree/"; has "with no pull requests" "$T/out" "- **Pull requests:** none"

# A checkout that is behind GitHub in other files compares with GitHub
feature "ACM-35 Duck" "$so"; clone v
echo loose >>"$G/v/Acme/Chat/Chat - Tech Plan.md"; plan s Acme/Chat "Draft" "Changed by s."; bash "$SP" "$C/Chat" x >/dev/null 2>&1
echo note >>"$G/v/Acme/ACM-35 Duck/.note"; bash "$SP" "$G/v/Acme/ACM-35 Duck" x >"$T/out" 2>&1; has "a checkout that stays behind" "$T/out" "is behind GitHub"
pulls "$(pr 71 merged "Tatty-Unit: ACM-35 WU1 r1")" "$(pr 72 merged "Tatty-Unit: ACM-35 WU2 r1")" "$(pr 73 merged "Tatty-Unit: ACM-35 WU3 r1")"
expect "can still cut what it saved" 0 ship cut "$G/v/Acme/ACM-35 Duck" "${OK[@]}"
on_main "Acme/ACM-35 Duck/ACM-35 Duck - Tech Plan.md" >"$T/out"; has "and the record is on main" "$T/out" "Shipped"

echo "# approval.sh"
AP="$S/approval.sh"
# approval <arguments>: approval.sh with both stand-ins
approval() { PATH="$U/bin:$PATH" GH_DIR="$U" TATTY_PLANS_REPO=acme/plans bash "$AP" "$@"; }
clone x; clone y; mkdir -p "$G/x/Garden" "$G/y/Garden"; set="Garden/Settings.md"
# setting <name> <exit code> <output>: what the setting on main is
setting() { expect "$1" "$2" approval setting "$G/x/Garden"; has "  $3" "$T/out" "$3"; }
# push_setting <line>: put a settings file on main
push_setting() { git -C "$G/y" pull -q origin main 2>/dev/null; printf '# Garden: Settings\n\n%b\n' "$1" >"$G/y/$set"; bash "$SP" "$G/y/$set" x >"$T/out" 2>&1 || bad "save the setting" "$(cat "$T/out")"; }
setting "a product without a setting" 0 off
[ "$(cat "$T/out")" = off ] && ok "  and nothing else" || bad "  and nothing else" "$(cat "$T/out")"
expect "a product that isn't in the checkout" 0 approval setting "$G/x/Orchard"
main=$(git -C "$G/origin.git" rev-parse main)
expect "turning it off when it never was on" 0 approval turn off "$G/x/Garden"; has "says so" "$T/out" "off already"
[ "$(git -C "$G/origin.git" rev-parse main)" = "$main" ] && [ ! -e "$G/x/$set" ] && ok "which writes nothing" || bad "which writes nothing"
by="changed by robin, 2026-01-02T03:04:05Z"
push_setting "- **Second approval:** on · $by"; setting "a setting that is on" 0 on
echo "- **Second approval:** off · $by" >"$G/x/$set"; setting "a change that isn't saved doesn't count" 0 on; rm "$G/x/$set"
push_setting "- **Second approval:** off · $by\r"; setting "one that is off, with CRLF" 0 off
for w in "Text." "- **Second approval:** maybe · $by" "- **Second approval:** off" "- **Second approval:** off · changed by robin" "## Example\n\n- **Second approval:** off · $by"; do
	push_setting "$w"; setting "a setting that can't be read: $(printf '%b' "$w" | head -n 1)" 2 "can't read the setting"
done
push_setting "- **Second approval:** on · $by"; echo '- Loose' >"$G/x/Garden/Ideas.md"
echo "not a login" >"$U/login"; expect "turning it off without knowing who asks" 2 approval turn off "$G/x/Garden"; has "says so" "$T/out" "can't tell who is asking"
echo Sam-2 >"$U/login"; expect "turning it off, in a checkout that is behind" 0 approval turn off "$G/x/Garden"; rm "$U/login"
on_main "$set" >"$T/set"
[ "$(sed -E 's/[0-9]{4}(-[0-9]{2}){2}T[0-9]{2}(:[0-9]{2}){2}Z$/TIME/' "$T/set")" = "# Garden: Settings

- **Second approval:** off · changed by Sam-2, TIME" ] && ok "is on main, with who and when" || bad "is on main, with who and when" "$(cat "$T/set")"
[ -z "$(on_main Garden/Ideas.md)" ] && ok "without the ideas list" || bad "without the ideas list"
setting "and is read back" 0 off
# again <on|off>: the same setting a second time leaves the file, with its name and
# time, and main as they are
again() {
	local main was; main=$(git -C "$G/origin.git" rev-parse main) was=$(on_main "$set"); echo kim >"$U/login"
	expect "turning it $1 again" 0 approval turn "$1" "$G/x/Garden"; has "says so" "$T/out" "is $1 already"; rm "$U/login"
	[ "$(git -C "$G/origin.git" rev-parse main)" = "$main" ] && [ "$(on_main "$set")" = "$was" ] && [ "$(cat "$G/x/$set")" = "$was" ] &&
		ok "and saves nothing" || bad "and saves nothing" "$(on_main "$set")"
}
again off
expect "turning it on" 0 approval turn on "$G/x/Garden"; setting "is on main" 0 on
on_main "$set" >"$T/out"; has "with who asked for it" "$T/out" "on · changed by robin, "
again on
expect "and off once more" 0 approval turn off "$G/x/Garden"; setting "which is on main too" 0 off
expect "turning it on in a product without a folder" 0 approval turn on "$G/x/Barn"; expect "is on there" 0 approval setting "$G/x/Barn"; has "  on" "$T/out" on
setting "and leaves the other product alone" 0 off
sed -i 's/ off / on /' "$G/x/$set"; git -C "$G/x" commit -qam unsent
expect "turning it off, with a change to it that was never sent" 0 approval turn off "$G/x/Garden"
[ -z "$(git -C "$G/x" diff origin/main HEAD -- "$set")" ] && ok "leaves none behind" || bad "leaves none behind"; setting "and it stays off" 0 off
echo '- Loose' >"$G/y/Garden/new.md"; echo '- Loose' >"$G/x/Garden/new.md"; git -C "$G/y" add -A; git -C "$G/y" commit -qm new; git -C "$G/y" pull -q --rebase origin main 2>/dev/null; git -C "$G/y" push -q origin main 2>/dev/null
expect "turning it on in a checkout that can't be brought up to date" 0 approval turn on "$G/x/Garden"; setting "is on main as well" 0 on; again on
rm "$G/x/Garden/new.md"; git -C "$G/x" fetch -q; git -C "$G/x" reset -q --hard origin/main
push_setting "Text."; expect "turning it off when it can't be read" 0 approval turn off "$G/x/Garden"; setting "puts it right" 0 off
git -C "$G/x" checkout -q -b other; expect "turning it off from another branch" 2 approval turn off "$G/x/Garden"; git -C "$G/x" checkout -q main
expect "a feature's folder has no setting" 2 approval setting "$G/x/Farm/FRM-1 Goat"
expect "nor has the top of the checkout" 2 approval setting "$G/x"
expect "neither on nor off" 2 approval turn maybe "$G/x/Garden"
mv "$G/origin.git" "$G/gone.git"; expect "GitHub out of reach" 2 approval setting "$G/x/Garden"; mv "$G/gone.git" "$G/origin.git"
# How save-plan.sh treats the file
plan x "Garden/GRD-1 Pond" "Draft"; echo '- Loose' >>"$G/x/$set"
expect "saving a feature" 0 bash "$SP" "$G/x/Garden/GRD-1 Pond" x; on_main "$set" >"$T/out"; hasnt "leaves the settings out" "$T/out" "Loose"
on_main Garden/Ideas.md >"$T/out"; has "but not the ideas" "$T/out" "Loose"
git -C "$G/x" checkout -q -- "$set"; echo '- Unsent' >>"$G/x/Garden/Ideas.md"; git -C "$G/x" commit -qam ideas; echo >>"$G/x/$set"
expect "the settings don't take along an idea that was never sent" 1 bash "$SP" "$G/x/$set" x; has "and say so" "$T/out" "Garden/Ideas.md"
git -C "$G/x" reset -q --hard origin/main; echo '- Mine' >>"$G/x/$set"; git -C "$G/x" commit -qam settings
expect "a settings change that was never sent" 0 bash "$SP" "$G/x/$set" x; on_main "$set" >"$T/out"; has "is sent the next time" "$T/out" "- Mine"
git -C "$G/y" pull -q origin main 2>/dev/null; echo '- Theirs' >>"$G/y/$set"; echo '- Ours' >>"$G/x/$set"; bash "$SP" "$G/y/$set" x >/dev/null 2>&1
expect "two changes at once are not settled line by line" 1 bash "$SP" "$G/x/$set" x; has "and the file is named" "$T/out" "$set"
git -C "$G/x" reset -q --hard origin/main
expect "a feature can't be called Settings.md" 2 bash "$SP" --rename "$G/x/Garden/GRD-1 Pond" "Settings.md" x
echo x >"$G/x/Settings.md"; expect "settings outside a product" 2 bash "$SP" "$G/x/Settings.md" x; rm "$G/x/Settings.md"

# Design documents
D="$G/x/Garden/Design"; mkdir -p "$D/Old"; echo "# Vision" >"$D/Vision.md"; echo other >"$D/Other.md"; echo '- Loose' >>"$G/x/Garden/Ideas.md"
expect "a new design document" 0 bash "$SP" "$D/Vision.md" "Garden: vision"
[ "$(on_main Garden/Design/Vision.md)" = "# Vision" ] && ok "is on main" || bad "is on main"
[ "$(git -C "$G/origin.git" show --format= --name-only main)" = "Garden/Design/Vision.md" ] && ok "without any other file" || bad "without any other file"
echo "More." >>"$D/Vision.md"; expect "a changed one, from inside its folder" 0 in_dir "$D" bash "$SP" Vision.md x
on_main Garden/Design/Vision.md >"$T/out"; has "is on main too" "$T/out" "More."
expect "one that hasn't changed" 0 bash "$SP" "$D/Vision.md" x; has "has nothing to save" "$T/out" "nothing to save"
echo "Unsent." >>"$D/Vision.md"; git -C "$G/x" commit -qm unsent -- Garden/Design/Vision.md
expect "one that was never sent" 0 bash "$SP" "$D/Vision.md" x; on_main Garden/Design/Vision.md >"$T/out"; has "is sent the next time" "$T/out" "Unsent."
git -C "$G/y" pull -q origin main 2>/dev/null; echo "Theirs." >>"$G/y/Garden/Design/Vision.md"; echo "Ours." >>"$D/Vision.md"; bash "$SP" "$G/y/Garden/Design/Vision.md" x >/dev/null 2>&1
expect "two changes to one at once" 1 bash "$SP" "$D/Vision.md" x; has "name the file" "$T/out" "Garden/Design/Vision.md"
git -C "$G/x" reset -q --hard origin/main
main=$(git -C "$G/origin.git" rev-parse main); mkdir -p "$D/Old" "$G/x/Design" "$G/x/Garden/GRD-1 Pond/Design"
for f in Garden/Design/Old/Vision.md Garden/Design/Vision.txt Garden/Design/.Vision.md Design/Vision.md "Garden/GRD-1 Pond/Design/Vision.md" "Garden/GRD-1 Pond/Vision.md" Garden/Vision.md; do
	echo x >"$G/x/$f"; expect "no design document: $f" 2 bash "$SP" "$G/x/$f" x; has "  says what is allowed" "$T/out" "<product>/Design/<name>.md"; rm "$G/x/$f"
done
expect "a folder in the Design folder" 2 bash "$SP" "$D/Old" x; has "  says what is allowed" "$T/out" "<product>/Design/<name>.md"
plan x Garden/Design "Signed off 2026-01-02"
expect "a plan saved as a design document" 2 bash "$SP" "$D/Design - Tech Plan.md" x
plan x Garden/Design "Draft"; refused "a feature called Design, where there are design documents" x Garden/Design "must start with the feature's identifier"
[ "$(git -C "$G/origin.git" rev-parse main)" = "$main" ] && ok "nothing of these reached main" || bad "nothing of these reached main"
rm -r "$D/Design - Tech Plan.md" "$D/Other.md" "$D/Old" "$G/x/Design" "$G/x/Garden/GRD-1 Pond/Design"

# Whether an approval counts. live is the checkout on main, and next the one in
# which the waiting version is made.
clone live; clone next; W="$G/live/Garden/GRD-2 Rose"; wait="- **Waiting for approval:** [#5](https://example.test/plans/5) · revision 2 · holds WU3"
printf '%s\n' 'sam write' 'kim admin' 'lee write' 'ann read' 'bob none' 'robin admin' >"$U/access"
# rose <checkout> [<waiting line>] [<revision>]: write the plan. SIGNED is the line
# about its sign-off, and STATUS its status, if they aren't the usual ones. The
# steps quote lines of the header.
rose() { plan "$1" "Garden/GRD-2 Rose" "${STATUS:-Signed off 2026-01-01 · **Revision:** ${3:-1}}" "${SIGNED-- **Signed off by:** robin, 2026-01-03T00:00:00Z}
${2:+$2
}$steps"; }
steps="
## Steps

- **Status:** Draft
- **Signed off by:** kim, 2020-01-01T00:00:00Z
- **Approved by:** kim, 2020-01-01T00:00:00Z
$wait · only an example"
# scene: a signed-off plan on main, and a version of it that waits in pull request
# 5, opened by robin. It changes the plan and one file, removes another and adds one.
scene() {
	git -C "$G/live" fetch -q; git -C "$G/live" reset -q --hard origin/main
	rose live; rm -f "$W/new.md"; echo old >"$W/card.md"; echo old >"$W/gone.md"; echo old >"$W/other.md"; echo hers >"$G/live/Garden/else.md"; push_main
	git -C "$G/next" fetch -q; git -C "$G/next" checkout -q -B version origin/main
	V="$G/next/Garden/GRD-2 Rose"; rose next "$wait" 2; echo new >"$V/card.md"; echo new >"$V/new.md"; rm "$V/gone.md"
	version; rose live "$wait"; push_main; pull open; reviews
}
push_main() { git -C "$G/live" add -A; git -C "$G/live" commit -qm main; git -C "$G/live" push -q origin main 2>/dev/null; }
# version: commit the waiting version to the pull request, and set head
version() { git -C "$G/next" add -A; git -C "$G/next" commit -qm version >/dev/null; git -C "$G/next" push -qf origin HEAD:refs/pull/5/head 2>/dev/null; head=$(git -C "$G/next" rev-parse HEAD); }
# pull <open|closed|merged> [<merge commit>] [<author>] [<target>] [<repository>]
pull() {
	jq -n --arg s "$1" --arg m "${2:-}" --arg u "${3:-robin}" --arg b "${4:-main}" --arg r "${5:-1}" --arg h "$head" '{number: 5,
		state: (if $s == "open" then "open" else "closed" end), merged: ($s == "merged"), user: {login: $u, type: "User"},
		merge_commit_sha: (if $m == "" then null else $m end), base: {ref: $b, repo: {id: 1}},
		head: {sha: $h, repo: (if $r == "none" then null else {id: ($r | tonumber)} end)}}' >"$U/plans-5.json"
}
# review <login> <state> [<commit>] [<type>]: one review, for the last commit unless
# it says otherwise. reviews <review>...: all there are, on one page
review() { jq -n --arg l "$1" --arg s "$2" --arg c "${3:-$head}" --arg t "${4:-User}" '{state: $s, commit_id: $c, submitted_at: "2026-01-05T06:07:08Z", user: (if $l == "" then null else {login: $l, type: $t} end)}'; }
reviews() { rm -f "$U"/reviews-*.json; printf '%s\n' "$@" | jq -s . >"$U/reviews-5-1.json"; }
# stands <name> <exit code> <output>: check prints exactly that
stands() { expect "$1" "$2" approval check "$W"; [ "$(cat "$T/out")" = "$3" ] && ok "  and prints just that" || bad "  and prints just that" "$(cat "$T/out")"; }
yes() { printf 'approved\t%s\t%s\t2026-01-05T06:07:08Z' "$1" "$head"; }
no() { printf 'waiting\t%s' "$1"; }

scene; stands "nobody has looked yet" 1 "$(no "nobody has approved it yet")"
main=$(git -C "$G/origin.git" rev-parse main)
reviews "$(review sam APPROVED)"; stands "an approval that counts" 0 "$(yes sam)"
[ "$(git -C "$G/origin.git" rev-parse main)" = "$main" ] && [ -z "$(git -C "$G/live" status --porcelain)" ] && ok "checking changes nothing" || bad "checking changes nothing"
reviews "$(review kim APPROVED)"; stands "one from an administrator" 0 "$(yes kim)"
reviews "$(review sam COMMENTED)"; stands "a remark is no approval" 1 "$(no "nobody has approved it yet")"
reviews "$(review sam APPROVED)" "$(review sam COMMENTED)"; stands "a remark after an approval" 0 "$(yes sam)"
reviews "$(review robin APPROVED)"; stands "the owner's own approval" 1 "$(no "robin is the owner")"
reviews "$(review ROBIN APPROVED)"; stands "in capitals too" 1 "$(no "ROBIN is the owner")"
reviews "$(review ann APPROVED)" "$(review bob APPROVED)"; stands "people without write access" 1 "$(no "ann has no write access to acme/plans	bob has no write access to acme/plans")"
reviews "$(review ann APPROVED)" "$(review sam APPROVED)"; stands "with someone who has it" 0 "$(yes sam)"
reviews "$(review helper APPROVED "" Bot)"; stands "an app" 1 "$(no "helper is not a person")"
reviews "$(review "" APPROVED)"; stands "an account that was deleted" 1 "$(no "ghost is not a person")"
reviews "$(review sam DISMISSED)"; stands "an approval that was dismissed" 1 "$(no "nobody has approved it yet")"
reviews "$(review sam APPROVED)" "$(review lee CHANGES_REQUESTED)"; stands "someone else asks for changes" 1 "changes	lee"
reviews "$(review lee CHANGES_REQUESTED)" "$(review sam APPROVED)"; stands "also when they asked first" 1 "changes	lee"
reviews "$(review lee CHANGES_REQUESTED)" "$(review sam APPROVED)" "$(review lee APPROVED)"; stands "until they approve" 0 "$(yes lee)"
reviews "$(review lee DISMISSED)" "$(review sam APPROVED)"; stands "or are dismissed" 0 "$(yes sam)"
reviews "$(review sam APPROVED)" "$(review sam CHANGES_REQUESTED)" "$(review sam COMMENTED)"; stands "someone who approved and then asks for changes" 1 "changes	sam"
reviews "$(review ann CHANGES_REQUESTED)" "$(review sam APPROVED)"; stands "changes asked for without write access" 0 "$(yes sam)"
reviews "$(review sam COMMENTED)"; review lee CHANGES_REQUESTED | jq -s . >"$U/reviews-5-2.json"; review sam APPROVED | jq -s . >"$U/reviews-5-3.json"
stands "reviews on three pages" 1 "changes	lee"
reviews "$(review sam APPROVED)"; approved=$head; echo newer >"$V/card.md"; version; pull open
stands "an approval of an older version" 1 "$(no "sam approved an older version")"
reviews "$(review sam APPROVED "$approved")" "$(review sam APPROVED)"; stands "and of the new one" 0 "$(yes sam)"

# The pull request itself
pull closed; stands "one that is closed" 1 closed
pull open "" Lee; stands "another owner's pull request" 1 "$(no "Lee opened the pull request, but the owner on main is robin")"
pull open "" Robin; stands "the owner's login with a capital" 0 "$(yes sam)"
pull open "" robin next; stands "one to another branch" 1 "$(no "the pull request goes to next, not to main")"
pull open "" robin main 2; stands "one from another repository" 1 "$(no "the pull request comes from another repository")"
pull open "" robin main none; stands "or from one that was deleted" 1 "$(no "the pull request comes from another repository")"
PLAN_OWNER=lee rose next "$wait" 2; version; pull open; reviews "$(review sam APPROVED)"
stands "a version with another owner" 1 "$(no "the owner in the pull request is lee, but on main it is robin")"
PLAN_OWNER="lee (before: robin until 2026-01-04)" rose live "$wait"; push_main
stands "a new owner on main and in the version, in the old one's pull request" 1 "outdated	Garden/GRD-2 Rose/GRD-2 Rose - Tech Plan.md"
scene; echo x >"$G/next/Garden/else.md"; version; pull open; reviews "$(review sam APPROVED)"
stands "a file outside the feature's folder" 1 "$(no "the pull request changes files outside the feature's folder: Garden/else.md")"

# What happened on main meanwhile
scene; reviews "$(review sam APPROVED)"
echo late >"$W/other.md"; echo late >"$G/live/Garden/else.md"; push_main; stands "other files that were edited on main" 0 "$(yes sam)"
echo new >"$W/card.md"; rm "$W/gone.md"; push_main; stands "files that main has like the version" 0 "$(yes sam)"
echo late >"$W/card.md"; echo late >"$W/new.md"; echo late >"$W/gone.md"; push_main
stands "files that the version changes too" 1 "outdated	Garden/GRD-2 Rose/card.md	Garden/GRD-2 Rose/gone.md	Garden/GRD-2 Rose/new.md"
scene; reviews "$(review sam APPROVED)"; sed -i 's/only an example/edited/' "$W/GRD-2 Rose - Tech Plan.md"; push_main
stands "the plan, also where it quotes such a line" 1 "outdated	Garden/GRD-2 Rose/GRD-2 Rose - Tech Plan.md"
git -C "$G/next" fetch -q; git -C "$G/next" merge -q -s ours -m merge origin/main; version; pull open
stands "a version that was brought up to date has to be approved again" 1 "$(no "sam approved an older version")"
reviews "$(review sam APPROVED)"; stands "and then counts" 0 "$(yes sam)"
scene; git -C "$G/next" mv "Garden/GRD-2 Rose/other.md" "Garden/GRD-2 Rose/moved.md"; version; pull open; echo late >"$W/other.md"; push_main
stands "a file that the version renames" 1 "outdated	Garden/GRD-2 Rose/other.md"

# Merged by hand: with a merge commit, and squashed into one
for how in --no-ff --squash; do
	scene; git -C "$G/live" fetch -q origin refs/pull/5/head
	git -C "$G/live" merge -q $how -X theirs -m merge FETCH_HEAD >/dev/null 2>&1; [ $how = --no-ff ] || git -C "$G/live" commit -qm squash
	git -C "$G/live" push -q origin main 2>/dev/null; merge=$(git -C "$G/live" rev-parse HEAD); pull merged "$merge"
	stands "merged by hand without an approval ($how)" 1 "merged	$merge"
	reviews "$(review sam APPROVED "$merge")"; stands "with one of an older version" 1 "merged	$merge"
	reviews "$(review sam APPROVED)"; stands "with one that counts" 0 "$(yes sam)"
	reviews "$(review sam APPROVED)" "$(review lee CHANGES_REQUESTED)"; stands "while someone asks for changes" 1 "changes	lee"
	reviews "$(review sam APPROVED)"; echo late >"$W/card.md"; push_main; stands "and edited since" 1 "outdated	Garden/GRD-2 Rose/card.md"
done

# What can't be read is an error, and never "not approved"
scene; reviews "$(review sam APPROVED)"
# unread <name> <words>: check ends with exit 2, says why, and prints no state
unread() { expect "$1" 2 approval check "$W"; has "  says why" "$T/out" "$2"; grep -qE '^(closed|changes|outdated|approved|merged|waiting)' "$T/out" && bad "  prints no state" "$(cat "$T/out")" || ok "  prints no state"; }
for w in "pulls/5" "reviews" "page=2" "permission"; do echo "$w" >"$U/broken"; unread "an answer without sense: $w" "can't read"; done; rm "$U/broken"
sed -i '/^sam/d' "$U/access"; unread "an access that GitHub doesn't tell" "can't read what access sam has"; echo 'sam write' >>"$U/access"
mv "$U/plans-5.json" "$U/x.json"; unread "a pull request that isn't there" "can't read pull request 5"; mv "$U/x.json" "$U/plans-5.json"
right=$head; head=0123456789012345678901234567890123456789; pull open; unread "a commit that isn't there" "changed while it was read"; head=$right; pull open
rose live "- **Waiting for approval:** soon"; push_main; unread "a waiting line without a pull request" "can't read the plan's line about its approval"
rose live; push_main; expect "a plan that only quotes the line" 1 approval check "$W"; has "waits for nothing" "$T/out" "nothing waits for an approval"
expect "a product folder" 2 approval check "$G/live/Garden"; expect "a folder that isn't on main" 2 approval check "$G/live/Garden/GRD-9 Weed"
PLAN_OWNER='' rose live "$wait"; push_main; PLAN_OWNER='' rose next "$wait"; git -C "$G/next" fetch -q; git -C "$G/next" merge -q -s ours -m merge origin/main; version; pull open; reviews "$(review sam APPROVED)"
stands "a plan without an owner" 1 "$(no "robin opened the pull request, but the owner on main is missing	the owner in the pull request is missing, but on main it is missing")"

# Putting a version into effect
notes=".tt/GRD-2 Rose - Plan/ideas.md"; tp="Garden/GRD-2 Rose/GRD-2 Rose - Tech Plan.md"
apply() { approval apply "$W" "Rose: approved"; }
now_main() { git -C "$G/origin.git" rev-parse main; }
is_open() { [ "$(jq -r .state "$U/plans-5.json")" = open ]; }
# in_effect <name> <status> <who approved> [<revision>]: the plan on main is exactly
# what it has to be, with its files, the checkout is clean, and the page is closed
in_effect() {
	printf '# GRD-2 Rose\n\n- **Status:** %s\n- **ID:** GRD-2\n- **Owner:** robin\n- **Signed off by:** robin, 2026-01-03T00:00:00Z\n- **Approved by:** %s, revision %s, [#5](https://example.test/plans/5) at `%s`\n%s\n' \
		"$2" "$3" "${4:-2}" "$(git -C "$G/live" rev-parse --short "$head")" "$steps" >"$T/want"
	on_main "$tp" >"$T/got"; cmp -s "$T/want" "$T/got" && ok "$1" || bad "$1" "$(diff "$T/want" "$T/got")"
	[ "$(on_main "Garden/GRD-2 Rose/card.md")$(on_main "Garden/GRD-2 Rose/new.md")$(on_main "Garden/GRD-2 Rose/gone.md")" = newnew ] && ok "  with the version's files" || bad "  with the version's files"
	[ -z "$(git -C "$G/live" status --porcelain)" ] && [ "$(git -C "$G/live" rev-parse HEAD)" = "$(now_main)" ] && ok "  and nothing left over here" || bad "  and nothing left over here" "$(git -C "$G/live" status --porcelain)"
	is_open && bad "  and the page closed" || ok "  and the page closed"
}
# held <name> <exit code> <words>...: apply refuses, says so, and changes nothing
held() {
	local n=$1 rc=$2 w main before
	shift 2; main=$(now_main); before=$(git -C "$G/live" status --porcelain)
	expect "$n" "$rc" apply
	for w in "$@"; do has "  says: ${w//	/ }" "$T/out" "$w"; done
	[ "$(now_main)" = "$main" ] && [ "$(git -C "$G/live" status --porcelain)" = "$before" ] && ok "  and changes nothing" || bad "  and changes nothing" "$(git -C "$G/live" status --porcelain)"
}
r2="Signed off 2026-01-01 · **Revision:** 2"; sams="sam, 2026-01-05T06:07:08Z"
push_setting "- **Second approval:** on · $by"
git -C "$G/live" pull -q origin main 2>/dev/null; echo '- Bees' >"$G/live/Garden/Ideas.md"; push_main
scene; held "a version that nobody approved" 1 "waiting	nobody has approved it yet" "is not approved"
reviews "$(review sam APPROVED)" "$(review lee CHANGES_REQUESTED)"; held "one with a request for changes" 1 "changes	lee"
pull closed; held "one that was closed" 1 closed; pull open
reviews "$(review sam APPROVED)"; echo loose >"$W/card.md"; held "an edit here that isn't saved" 1 "card.md"; git -C "$G/live" checkout -q -- .
echo loose >"$W/loose.md"; held "a new file here" 1 "loose.md"; rm "$W/loose.md"
echo '- Loose' >>"$G/live/Garden/Ideas.md"; held "an unsaved idea" 1 "Garden/Ideas.md"; git -C "$G/live" checkout -q -- .
git -C "$G/live" checkout -q -b other; held "another branch" 2 "plans are saved from main"; git -C "$G/live" checkout -q main
expect "no message" 2 approval apply "$W"
echo reviews >"$U/broken"; held "reviews that can't be read" 2 "can't read"; rm "$U/broken"

# A save that fails, and then a page that can't be closed
printf '#!/bin/sh\nexit 1\n' >"$G/live/.git/hooks/pre-push"; chmod +x "$G/live/.git/hooks/pre-push"
echo mine >"$G/live/Garden/else.md"; before=$(git -C "$G/live" rev-parse HEAD)
held "a save that fails" 2 "is as it was"; is_open && ok "  and leaves the page open" || bad "  and leaves the page open"
[ "$(git -C "$G/live" rev-parse HEAD)" = "$before" ] && [ ! -e "$W/new.md" ] && [ "$(cat "$W/gone.md" "$W/card.md" "$G/live/Garden/else.md")" = "old
old
mine" ] && ok "  and every file as it was" || bad "  and every file as it was"
rm "$G/live/.git/hooks/pre-push"; git -C "$G/live" checkout -q -- .
echo late >"$W/other.md"; echo late >"$G/live/Garden/else.md"; push_main; git -C "$G/live" reset -q --hard HEAD~1
: >"$U/no-close"; expect "a page that can't be closed" 2 apply; has "  says that the version is in effect" "$T/out" "is in effect, but pull request 5 could not be closed"
rm "$U/no-close"; main=$(now_main)
expect "running it again" 0 apply; has "  says so" "$T/out" "in effect already"; [ "$(now_main)" = "$main" ] && ok "  saves nothing" || bad "  saves nothing"
in_effect "an approved version, in a checkout that was behind" "$r2" "$sams"
[ "$(on_main "Garden/GRD-2 Rose/other.md")$(on_main Garden/else.md)" = latelate ] && ok "other files stay as they were saved meanwhile" || bad "other files stay as they were saved meanwhile"
expect "and once more" 0 apply; has "is in effect already" "$T/out" "in effect already"

# A new plan, with an earlier approval on it and CRLF, and the ideas list
new="Draft (waiting for approval; not for breakdown) · **Stage:** Second approval"
# ideas <change>...: a scene in which the version has these changes to the list, which
# another thread adds an idea to meanwhile
ideas() {
	printf '# Garden: Ideas\n\n- Bees\n- Bees and roses\n- Roses\n' >"$G/live/Garden/Ideas.md"; push_main
	scene; mkdir -p "$V/.tt/GRD-2 Rose - Plan"; printf '%s\n' "$@" >"$V/$notes"; version; pull open; reviews "$(review sam APPROVED)"
	echo '- Meanwhile' >>"$G/live/Garden/Ideas.md"; push_main
}
listed() { [ "$(on_main Garden/Ideas.md | grep '^- ' | paste -sd, -)" = "$2" ] && ok "$1" || bad "$1" "$(on_main Garden/Ideas.md)"; }
STATUS=$new ideas "add: - A pond" "" "remove: - Roses" "add: - Bees"
main=$(now_main); expect "a new plan" 0 apply; in_effect "is signed off on the day of the sign-off" "Signed off 2026-01-03 · **Revision:** 1 (see Change Log)" "$sams"
listed "the plan's idea is gone, and the one added meanwhile is there" "- Bees,- Bees and roses,- Meanwhile,- A pond"
[ -z "$(on_main "Garden/GRD-2 Rose/$notes")" ] && ok "the changes to the list are not kept" || bad "the changes to the list are not kept"
[ "$(git -C "$G/origin.git" log --format=%s "$main..main")" = "Rose: approved" ] && ok "all in one save, with the message" || bad "all in one save, with the message"
ideas "add: - A pond" "A wall"; held "a change to the list that isn't one" 2 "but is: A wall" "Nothing was saved"
[ ! -e "$W/new.md" ] && [ ! -e "$W/.tt" ] && ok "  and leaves no file behind" || bad "  and leaves no file behind"
scene; git -C "$G/live" rm -q Garden/Ideas.md; push_main; mkdir -p "$V/.tt/GRD-2 Rose - Plan"; echo "add: - First" >"$V/$notes"
SIGNED="- **Signed off by:** robin, 2026-01-03T00:00:00Z
- **Approved by:** lee, 2025-01-01T00:00:00Z, revision 1, [#4](https://example.test/plans/4) at \`1234567\`" rose next "$wait" 2
sed -i 's/$/\r/' "$V/GRD-2 Rose - Tech Plan.md"; version; pull open; reviews "$(review sam APPROVED)"
printf '#!/bin/sh\nexit 1\n' >"$G/live/.git/hooks/pre-push"; chmod +x "$G/live/.git/hooks/pre-push"
held "a failed save in a product without a list" 2 "is as it was"; [ ! -e "$G/live/Garden/Ideas.md" ] && ok "  leaves no list behind" || bad "  leaves no list behind"
rm "$G/live/.git/hooks/pre-push"
expect "the next change to a plan that was approved before, with CRLF" 0 apply; listed "starts the list" "- First"
[ "$(on_main "$tp" | grep -c $'\r$')" = "$(on_main "$tp" | wc -l)" ] && ok "keeps the line ends" || bad "keeps the line ends"
[ "$(on_main "$tp" | sed '/^## /,$d' | grep -c 'Approved by')" = 1 ] && ok "has one line about the approval" || bad "has one line about the approval"
on_main "$tp" >"$T/out"; has "the new one" "$T/out" "- **Approved by:** $sams, revision 2, [#5]"

# Without an approval: only when the setting is off, and the owner signed off later
nobody="nobody, because the second approval was turned off"
push_setting "- **Second approval:** off · changed by kim, 2026-01-03T00:00:00Z"
scene; held "the setting off, and a sign-off that isn't later" 1 "waiting	nobody" "signed off before the second approval was turned off"
push_setting "- **Second approval:** off · $by"
scene; expect "a sign-off after it was turned off" 0 apply; in_effect "says that nobody approved" "$r2" "$nobody"
scene; reviews "$(review sam APPROVED)"; expect "an approval with the setting off" 0 apply; in_effect "still names who approved" "$r2" "$sams"
scene; reviews "$(review lee CHANGES_REQUESTED)"; echo late >"$W/card.md"; push_main
held "a request for changes, and a file edited since" 1 "outdated	Garden/GRD-2 Rose/card.md"
git -C "$G/live" revert --no-edit HEAD >/dev/null; git -C "$G/live" push -q origin main 2>/dev/null; expect "a request for changes alone" 0 apply; in_effect "doesn't hold it up" "$r2" "$nobody"
SIGNED="- **Signed off by:** kim, 2026-01-03T00:00:00Z" scene; held "a sign-off by someone else" 1 "kim, who signed it off, is not its owner"
SIGNED= scene; reviews "$(review sam APPROVED)"; held "a version that nobody signed off" 2 "can't read who signed off"
scene; echo x >"$G/next/Garden/else.md"; version; pull open; held "a file outside the feature's folder, also with the setting off" 1 "outside the feature's folder: Garden/else.md"

# Merged by hand
# by_hand: merge pull request 5 on main
by_hand() {
	git -C "$G/live" fetch -q origin refs/pull/5/head; git -C "$G/live" merge -q --no-ff -X theirs -m merge FETCH_HEAD >/dev/null 2>&1
	git -C "$G/live" push -q origin main 2>/dev/null; pull merged "$(git -C "$G/live" rev-parse HEAD)"
}
STATUS=$new scene; by_hand; held "merged by hand without an approval" 1 "merged	" "is not approved"
on_main "$tp" >"$T/out"; has "  so the plan is still a draft" "$T/out" "- **Status:** Draft (waiting"; has "  that waits" "$T/out" "$wait"
reviews "$(review sam APPROVED)" "$(review lee CHANGES_REQUESTED)"; held "or while someone asks for changes" 1 "merged by hand and is not approved"
reviews "$(review sam APPROVED)"; expect "with an approval" 0 apply
in_effect "is finished" "Signed off 2026-01-03 · **Revision:** 1 (see Change Log)" "$sams"

# save-plan.sh refuses a first sign-off without an approval. The text quotes the line.
push_setting "- **Second approval:** on · $by"; git -C "$G/x" pull -q origin main 2>/dev/null
so="Signed off 2026-01-03 · **Revision:** 1"; quoted="## Steps

- **Approved by:** sam, only an example"
plan x "Garden/GRD-1 Pond" "$so" "$quoted"; refused "a first sign-off with the setting on" x "Garden/GRD-1 Pond" "this product needs a second approval before a plan counts as signed off"
expect "also under a new name" 1 bash "$SP" --rename "$G/x/Garden/GRD-1 Pond" "GRD-1 Lake" x; has "  and says why" "$T/out" "needs a second approval"
plan x "Garden/GRD-3 Fern" "$so" "$quoted"; refused "a new plan that is signed off already" x "Garden/GRD-3 Fern" "needs a second approval"
plan x "Garden/GRD-1 Pond" "Draft" "$quoted"; expect "a draft" 0 bash "$SP" "$G/x/Garden/GRD-1 Pond" x
plan x "Garden/GRD-1 Pond" "$so" "- **Approved by:** sam, 2026-01-05T06:07:08Z"; expect "a first sign-off with the line" 0 bash "$SP" "$G/x/Garden/GRD-1 Pond" x
plan x "Garden/GRD-1 Pond" "Signed off 2026-01-03 · **Revision:** 2" "$quoted"; expect "a later revision without it" 0 bash "$SP" "$G/x/Garden/GRD-1 Pond" x
expect "and a new name for it" 0 bash "$SP" --rename "$G/x/Garden/GRD-1 Pond" "GRD-1 Lake" x
push_setting "Text."; refused_by=$(now_main); expect "a setting that can't be read" 2 bash "$SP" "$G/x/Garden/GRD-3 Fern" x; has "  says so" "$T/out" "can't read the setting"
[ "$(now_main)" = "$refused_by" ] && ok "  and saves nothing" || bad "  and saves nothing"
push_setting "- **Second approval:** off · $by"; plan x "Garden/GRD-3 Fern" "$so" "$quoted

$(whole)"; expect "a first sign-off with the setting off" 0 bash "$SP" "$G/x/Garden/GRD-3 Fern" x
plan x "Shed/SHD-1 Door" "$so" "$(whole)"; expect "and in a product without a setting" 0 bash "$SP" "$G/x/Shed/SHD-1 Door" x
plan live "Shed/SHD-2 Lock" "$so" "- **Waiting for approval:** [#5](https://example.test/plans/5) · revision 1"
git -C "$G/live" pull -q origin main 2>/dev/null; push_main; pull open; reviews
expect "a version that waits in such a product" 1 approval apply "$G/live/Shed/SHD-2 Lock" x; has "still needs an approval" "$T/out" "Shed never turned the second approval off"

echo "# the plans repository that each script uses"
# recipe-app-plans is the stand-in repository, behind an address that goes through ssh
mkdir "$T/ssh"; printf '#!/bin/sh\nfor c; do :; done\nexec ${c%%%% *} "%s"\n' "$G/origin.git" >"$T/ssh/ssh"; chmod +x "$T/ssh/ssh"
export GIT_SSH="$T/ssh/ssh" GIT_SSH_VARIANT=simple
work="$T/one product"; mkdir "$work"; checkout "$work/recipe-app" https://github.com/kim/recipe-app
git -C "$G/s" reset -q --hard origin/main; feature "ACM-60 Kite" "$so"; pulls "$(pr 61 merged "Tatty-Unit: ACM-60 WU1 r1")" "$(pr 62 merged "Tatty-Unit: ACM-60 WU2 r1")" "$(pr 63 merged "Tatty-Unit: ACM-60 WU3 r1")"
git clone -q ssh://git@example.test/acme/recipe-app-plans "$work/recipe-app-plans" 2>/dev/null
git -C "$work/recipe-app-plans" config user.email t@t; git -C "$work/recipe-app-plans" config user.name t; git -C "$work/recipe-app-plans" config core.autocrlf false
mine="$work/recipe-app-plans/Acme"
# own <folder> <script> <arguments>: a script of the copy, started in the folder, with
# an empty log of what it asks GitHub
own() { local d=$1 s=$2; shift 2; : >"$U/log"; in_dir "$d" env -u TATTY_PLANS_REPO PATH="$U/bin:$PATH" GH_DIR="$U" GH_PLANS="$G/origin.git" bash "$P/scripts/$s" "$@"; }
# asked <name>: GitHub was asked for recipe-app-plans, and for no other plans
asked() { grep -q '^repos/acme/recipe-app-plans/' "$U/log" && ! grep '^repos/.*-plans/' "$U/log" | grep -qv '^repos/acme/recipe-app-plans/' && ok "$1" || bad "$1" "$(sort -u "$U/log")"; }
silent() { [ ! -s "$U/log" ] && ok "  and asks GitHub nothing" || bad "  and asks GitHub nothing" "$(cat "$U/log")"; }
# unsaved <name> <checkout> <words> <folder>: the save is refused, says why, and leaves
# no commit, here or in the stand-in
unsaved() {
	local here main; here=$(git -C "$2" rev-parse -q --verify HEAD) main=$(now_main)
	expect "$1" 1 own "$2" save-plan.sh "$4" x; has "  and says why" "$T/out" "$3"
	[ "$(git -C "$2" rev-parse -q --verify HEAD)" = "$here" ] && [ "$(now_main)" = "$main" ] && ok "  and commits nothing" || bad "  and commits nothing"
}
expect "units.sh, from the code" 0 own "$work/recipe-app" units.sh ACM-60; asked "asks for the plans beside it"
draft() { mkdir -p "$1/ACM-61 Rope"; printf '# Rope\n\n- **Status:** Draft\n- **ID:** ACM-61\n- **Owner:** robin\n' >"$1/ACM-61 Rope/ACM-61 Rope - Tech Plan.md"; }
draft "$work/recipe-app/Acme"
unsaved "save-plan.sh, in the checkout of the code" "$work/recipe-app" "is not a checkout of the plans repository, which is acme/recipe-app-plans" "$work/recipe-app/Acme/ACM-61 Rope"
mv "$work/recipe-app-plans" "$T/aside"
expect "units.sh without a plans repository" 2 own "$work/recipe-app" units.sh ACM-60; has "  says so" "$T/out" "units.sh: there is no plans repository"; silent
unsaved "save-plan.sh without one" "$work/recipe-app" "there is no plans repository" "$work/recipe-app/Acme/ACM-61 Rope"
mv "$T/aside" "$work/recipe-app-plans"; checkout "$work/chess-plans" https://github.com/zoe/chess-plans
two="acme/recipe-app-plans, zoe/chess-plans"
expect "units.sh with two" 2 own "$work/recipe-app" units.sh ACM-60; has "  names both" "$T/out" "$two"; silent
draft "$mine"; unsaved "save-plan.sh with two" "$work/recipe-app-plans" "$two" "$mine/ACM-61 Rope"
unsaved "also when it is started elsewhere" "$work/recipe-app-plans" "$two" "../recipe-app-plans/Acme/ACM-61 Rope"
expect "nor does it rename" 1 own "$work" save-plan.sh --rename "$mine/ACM-60 Kite" "ACM-60 Glider" x; [ -d "$mine/ACM-60 Kite" ] && ok "  and moves nothing" || bad "  and moves nothing"
expect "the next identifier needs no answer" 0 own "$work" save-plan.sh --next-id "$mine"; rm -r "$mine/ACM-61 Rope"
expect "features.sh overview with two" 0 own "$work/chess-plans" features.sh overview "$work/recipe-app-plans" Acme; asked "asks for the folder's own"; has "  and reads its units" "$T/out" "unit	WU3	done"
own "$work/chess-plans" approval.sh check "$work/recipe-app-plans/Shed/SHD-2 Lock" >/dev/null 2>&1; asked "so does approval.sh check"
has "  for the pull request" "$U/log" "repos/acme/recipe-app-plans/pulls/5"
kite="$mine/ACM-60 Kite"; OK=(--what "It flies." --docs "[Kite](https://example.test/kite)")
expect "features.sh waiting needs no address" 0 own "$work" features.sh waiting "$G/s" ACM-60
main=$(now_main)
# whole_kite <name>: the feature is as it was, here and in the stand-in
whole_kite() { [ -z "$(git -C "$work/recipe-app-plans" status --porcelain)" ] && [ "$(git -C "$work/recipe-app-plans" rev-parse HEAD)" = "$main" ] && [ "$(now_main)" = "$main" ] && ok "$1" || bad "$1" "$(git -C "$work/recipe-app-plans" status --porcelain)"; }
expect "ship-plan.sh cut, when the save is refused" 1 own "$work" ship-plan.sh cut "$kite" "${OK[@]}"; has "  names both" "$T/out" "$two"
asked "  after it asked for the folder's own"; whole_kite "  and puts everything back"
PATH="$U/bin:$PATH" GH_DIR="$U" GH_PLANS="$G/origin.git" expect "ship-plan.sh cut with the variable of another one" 2 env TATTY_PLANS_REPO=zoe/chess-plans bash "$P/scripts/ship-plan.sh" cut "$kite" "${OK[@]}"
has "  names it" "$T/out" "zoe/chess-plans"; whole_kite "  and changes nothing"
rm -rf "$work/chess-plans"
expect "ship-plan.sh cut with one" 0 own "$work" ship-plan.sh cut "$kite" "${OK[@]}"; has "  links the record there" "$T/out" "https://github.com/acme/recipe-app-plans/blob/main/Acme/"
draft "$mine"; expect "save-plan.sh with one" 0 own "$work" save-plan.sh "$mine/ACM-61 Rope" x
on_main "Acme/ACM-61 Rope/ACM-61 Rope - Tech Plan.md" >"$T/out"; has "  reaches main" "$T/out" "ACM-61"

echo
echo "$pass passed, $fail failed"
[ "$fail" = 0 ]
