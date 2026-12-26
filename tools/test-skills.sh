#!/usr/bin/env bash
# test-skills.sh: tests for the scripts in .claude/skills/tatty-common, run
# against tools/fixtures in a throwaway folder. Needs only bash, awk and git.
# Prints one line per check and a count; exit 1 on failure.
set -u

root=$(cd "$(dirname "$0")/.." && pwd)
S="$root/.claude/skills/tatty-common/scripts"
F="$root/tools/fixtures/demo"
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
pass=0; fail=0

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
has "a deferred one is noted for Future Iterations" "$FI" "- CH1 (deferred "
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

echo
echo "$pass passed, $fail failed"
[ "$fail" = 0 ]
