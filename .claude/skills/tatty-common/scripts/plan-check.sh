#!/usr/bin/env bash
# plan-check.sh: check a finished plan for faults that a script can see.
# save-plan.sh runs it before a plan is saved as signed off for the first time.
set -euo pipefail
export LC_ALL=C

usage() {
	cat >&2 <<'EOF'
usage: plan-check.sh "<feature folder>" [--repo <checkout>]

Prints one line for each finding, "<kind><TAB><what>".

problem  has to be put right before the plan is signed off:
  - an R, A, S or C entry without its block id, or with a wrong one
  - an ID that the plan cites and no document of the feature defines, apart from a
    unit or a task, which can be another feature's
  - a plan without steps, a step without a "Done when" check, or a check that cites
    no ID
  - a file that a step names and Affected Files doesn't, or the reverse
  - a challenge or a proposal that is undecided, or decided and not yet applied
  - "In short" isn't written, or the Stages table of the draft is still there
  - a clash without an answer, a link that leads nowhere, or units that wait for each
    other (features.sh check, which reads the other plans from GitHub)
look     may be fine, so judge each one:
  - a requirement that no check cites
  - a reference that verify-refs.sh can't confirm, and a planning ID in a code block.
    References are only checked with --repo, at the commit on the plan's line
    "Verified against"

Changes nothing. Exit: 0 no problem, 1 a problem, 2 usage error, or something could
not be read.
EOF
	exit 2
}
die() { echo "plan-check.sh: $*" >&2; exit 2; }

folder= repo=
while [ $# -gt 0 ]; do
	case "$1" in
		-h | --help) usage ;;
		--repo) [ $# -ge 2 ] || usage; repo=$2; shift 2 ;;
		-*) usage ;;
		*) [ -z "$folder" ] || usage; folder=$1; shift ;;
	esac
done
[ -n "$folder" ] || usage
[ -d "$folder" ] || die "no such folder: $folder"
folder=$(cd "$folder" && pwd)
name=${folder##*/}
plan="$folder/$name - Tech Plan.md"
proposals="$folder/$name - Tech Proposals.md"
challenges="$folder/$name - Challenges.md"
breakdown="$folder/$name - Task Breakdown.md"
[ -f "$plan" ] || die "no plan in $folder"
S=$(cd "$(dirname "$0")" && pwd)
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT

# run <highest exit code that isn't an error> <script> <arguments...>: its output
# goes to $T/out
run() {
	local most=$1 script=$2 rc=0
	shift 2
	bash "$S/$script" "$@" >"$T/out" 2>"$T/err" || rc=$?
	[ $rc -le "$most" ] || die "$script: $(head -n 3 "$T/err")"
}
: >"$T/found"

run 1 ids.sh anchor "$plan"
awk -F '\t' '
	$1 == "MISSING" { print "problem\t" $2 " has no block id at its end (line " $3 "); ids.sh anchor --fix adds it" }
	$1 == "MISMATCH" { print "problem\t" $2 " ends with another entry\047s block id (line " $3 ")" }' "$T/out" >>"$T/found"

defining=("$plan")
for f in "$proposals" "$challenges" "$breakdown"; do [ ! -f "$f" ] || defining+=("$f"); done
run 1 ids.sh xref "$plan" "${defining[@]}"
awk -F '\t' '$1 == "UNDEFINED" { print ($2 ~ /^(WU|T)/ ? "look" : "problem") "\t" $2 " is cited but not defined (line " $3 ")" }' "$T/out" >>"$T/found"

run 1 donewhen.sh "$plan"
cp "$T/out" "$T/checks"
tr -d '\r' <"$plan" | awk -v CHECKS="$T/checks" '
	function trim(s) { sub(/^[ \t]+/, "", s); sub(/[ \t]+$/, "", s); return s }
	# expand(kind, step, before, p): note the path, with "{a, b}" written out
	function expand(kind, step, before, p,    pre, post, alt, m, j) {
		if (match(p, /\{[^{}]*\}/)) {
			pre = substr(p, 1, RSTART - 1); post = substr(p, RSTART + RLENGTH)
			m = split(substr(p, RSTART + 1, RLENGTH - 2), alt, ",")
			for (j = 1; j <= m; j++) expand(kind, step, before, pre trim(alt[j]) post)
			return
		}
		sub(/^\.\//, "", p)
		if (p == "") return
		if (kind == "table") { listed[++nl] = p; unchanged[nl] = before }
		else { named[++nn] = p; at[nn] = step }
	}
	function paths(kind, step, before, s,    p) {
		while (match(s, /`[^`]+`/)) {
			p = substr(s, RSTART + 1, RLENGTH - 2); s = substr(s, RSTART + RLENGTH)
			expand(kind, step, before, p)
		}
	}
	# same(a, b): the same file, one inside the other, or one with a shorter path
	function same(a, b) {
		return a == b || (a ~ /\/$/ && index(b, a) == 1) || (b ~ /\/$/ && index(a, b) == 1) || ends(a, b) || ends(b, a)
	}
	function ends(long, short) {
		return length(long) > length(short) && substr(long, length(long) - length(short)) == "/" short
	}
	function problem(s) { print "problem\t" s }
	BEGIN {
		while ((getline l < CHECKS) > 0) {
			split(l, c, "\t"); has[c[1]] = 1; text[++nc] = c[3]; where[nc] = c[1] " #" c[2]
		}
	}
	/^(```|~~~)/ { fence = !fence; next }
	fence { next }
	/^## / { section = trim(substr($0, 4)); step = ""; files = 0 }
	section == "In short" && !/^## / && $0 !~ /^(---)?[ \t]*$/ && $0 !~ /^_\(written at sign-off\)_/ { short = 1 }
	/^\*\*Stages\*\*/ { stages = 1 }
	section == "Requirements" && match($0, /^- \*\*R[0-9]+:\*\*/) { req[++nr] = substr($0, 5, RLENGTH - 7) }
	/^#+[ \t]+§[0-9]+[a-z]?\./ {
		s = $0; sub(/^#+[ \t]+/, "", s); match(s, /^§[0-9]+[a-z]?/); step = substr(s, 1, RLENGTH)
		steps[++ns] = step; files = 0; next
	}
	/^\*\*/ { files = step != "" && /^\*\*Files:?\*\*/; next }
	files && /^[-*] / {
		s = $0; if (match(s, /`:[ \t]/)) s = substr(s, 1, RSTART)
		paths("step", step, "", s)
	}
	section == "Affected Files" && /^\|/ {
		n = split($0, cell, "|")
		paths("table", "", (n >= 3 && tolower(cell[3]) ~ /unchanged/), cell[2])
	}
	END {
		if (!short) problem("In short is not written yet")
		if (stages) problem("the Stages table of the draft is still there")
		if (!ns) problem("the plan has no steps")
		for (i = 1; i <= ns; i++) if (!(steps[i] in has)) problem(steps[i] " has no \"Done when\" check")
		for (i = 1; i <= nc; i++) {
			if (text[i] !~ /(^|[^A-Za-z0-9])((R|A|S|C|CD|NB)[0-9]|§[0-9])/) problem("the check " where[i] " cites no ID")
			all = all " " text[i]
		}
		if (ns && !nl) problem("Affected Files is empty")
		for (i = 1; i <= nn && nl; i++) {
			for (j = 1; j <= nl && !same(named[i], listed[j]); j++);
			if (j > nl && !told[named[i]]++) problem(named[i] " is in " at[i] " but not in Affected Files")
		}
		for (j = 1; j <= nl && nn; j++) {
			if (unchanged[j]) continue
			for (i = 1; i <= nn && !same(named[i], listed[j]); i++);
			if (i > nn && !told[listed[j]]++) problem(listed[j] " is in Affected Files but in no step")
		}
		# A range such as R3–R6 or R3-6 cites every one in between
		s = all
		while (match(s, /R[0-9]+((–|-)R?[0-9]+)?/)) {
			t = substr(s, RSTART + 1, RLENGTH - 1); s = substr(s, RSTART + RLENGTH)
			a = t; sub(/[^0-9].*/, "", a); b = t; sub(/.*[^0-9]/, "", b)
			for (k = a + 0; k <= b + 0; k++) cited["R" k] = 1
		}
		for (i = 1; i <= nr; i++) if (!(req[i] in cited)) print "look\tno check cites " req[i]
	}' >>"$T/found"

for f in "$proposals" "$challenges"; do
	[ -f "$f" ] || continue
	script=proposals.sh word=proposal
	[ "$f" = "$proposals" ] || { script=challenges.sh word=challenge; }
	run 1 "$script" list --tsv "$f"
	# The state is the fourth column of a proposal and the sixth of a challenge
	awk -F '\t' -v WORD=$word -v COL=$([ $word = proposal ] && echo 4 || echo 6) '
		$COL == "open" { print "problem\t" $1 ": the " WORD " has no decision yet" }
		$COL == "apply" { print "problem\t" $1 ": the " WORD " is decided but not marked as applied" }' "$T/out" >>"$T/found"
done

run 1 check-planning-ids.sh --md "$plan"
awk -F '\t' 'NF >= 3 { sub(/.*:/, "", $1); print "look\ta code block has the planning ID " $3 " (line " $1 ")" }' "$T/out" >>"$T/found"

if [ -n "$repo" ]; then
	sha=$(sed -n 's/.*\*\*Verified against:\*\*.*@ `\([0-9a-f]*\)`.*/\1/p' "$plan" | head -n 1)
	[ -n "$sha" ] || die "the plan names no commit on its line \"Verified against\""
	run 1 verify-refs.sh --ref "$sha" --repo "$repo" --only-problems "$plan"
	awk -F '\t' '!/^#/ && $1 ~ /^[0-9]+$/ { print "look\t" $3 ": " $5 " (line " $1 ")" }' "$T/out" >>"$T/found"
fi

run 1 features.sh check "$folder"
awk -F '\t' '
	$1 == "clash" { print "problem\tno answer yet to the clash with " $3 ": " $6 }
	$1 == "link" { print "problem\ta link leads nowhere: " $2 ", " $3 ": " $4 }
	$1 == "circle" { print "problem\tthese units wait for each other: " $2 }' "$T/out" >>"$T/found"

sort -s -t "$(printf '\t')" -k 1,1r "$T/found"
! grep -q '^problem' "$T/found"
