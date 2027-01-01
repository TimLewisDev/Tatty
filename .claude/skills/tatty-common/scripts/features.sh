#!/usr/bin/env bash
# features.sh: compare the plans of all features: which ones change the same
# files, which links lead nowhere, who waits for whom, and how everything stands.
set -eu

usage() {
	cat >&2 <<'EOF'
usage: features.sh check "<feature folder>"
       features.sh waiting "<plans checkout>" <identifier>
       features.sh overview "<plans checkout>" ["<product>"]

Each command fetches main of the plans repository first, and reads the plans from
there. Only "check" reads its own feature from the folder on disk, so that a plan
can be checked before it is saved. Nothing in the checkout is changed.

A feature is unfinished if its Status starts with "Draft" or "Signed off". A
folder is printed as <product>/<folder>, a status without what follows the first
" · ", and an empty value as "-". Columns are separated by tabs, and files, units
and kinds within one column by ", ".

check: compare one feature with every other unfinished one, and check its links.
  files      this plan has no list of files yet
  clash      identifier, folder, status, owner, and the files that both change and
             no row covers
  undecided  the same columns, for files that only an "undecided" row in either
             plan names, and then the order that was asked for, or "-". "This one"
             in that row is printed as the identifier of the plan it is in
  link       "row" or the unit that waits, what it names, and what is wrong: there
             is no such feature or unit, a feature that is needed was dropped, or a
             unit is named of a feature that isn't split into units yet
  unheld     the other feature's identifier, "needs" or "after", a unit or "-", and
             files or "-". With "-" for the unit, no unit waits for the feature in
             that row. Otherwise the unit changes these files of an "after" row,
             while neither it nor a unit it depends on waits for that feature
  circle     units that wait for each other, each for the next one and the last for
             the first, so that none of them could ever start
Waits, "unheld" and "circle" need a breakdown, and are left out without one. A row
for a feature that has shipped or was dropped needs no unit that waits.

waiting: the unfinished features that wait for this one, one line for each, without
a word in front: identifier, folder, owner, the kinds of row in its plan that name
this feature ("needs", "after") or "-", and the units that wait for it, or "-".

overview: every feature of the product, or of all products.
  feature    product, folder, status, owner
For an unfinished one, these lines follow it:
  link       the kind, the other feature's folder, and the row's third cell. The kind
             "before" is the other side of an "after" row in the other plan. A
             feature that doesn't exist is given as the row names it
  clash      as above, also for files that an "undecided" row names
  files      as above
  unit       for a signed-off feature with a breakdown: a line that units.sh prints
  unread     instead of its units: why units.sh can't read them

Two features clash when both change the same file, or a folder and a file in it, in
the same repository. Documentation that both change is no clash: README.md,
CLAUDE.md, AGENTS.md and anything in a docs/ folder. The files are those in
backticks in the first column of Affected Files, unless their status is unchanged,
with "{a, b}" written out. An "after" or "beside" row in either plan covers the
files that it names. The repository is the one on the plan's Repository line, else
on its breakdown's Repo line, else the one of the plan with the highest number in
the same product that names one. If none does, only the plans of that product are
compared.

"overview" also needs gh, because it runs units.sh, for the repository that the
checkout is from. TATTY_PLANS_REPO=<owner>/<name> names it if the checkout doesn't say.

Exit: check: 0 nothing found, 1 findings. waiting and overview: 0, also if there is
nothing to print. All: 2 usage error, no such folder or product, or something could
not be read.
EOF
	exit 2
}

die() { echo "features.sh: $*" >&2; exit 2; }

ID='[A-Z][A-Z][A-Z]?[A-Z]?[A-Z]?-[1-9][0-9]*'
cmd=${1:-} own= arg=
case "$cmd" in
	check) [ $# -eq 2 ] || usage ;;
	waiting) [ $# -eq 3 ] && [[ $3 =~ ^$ID$ ]] || usage; arg=$3 ;;
	overview)
		[ $# -eq 2 ] || { [ $# -eq 3 ] && [ -n "$3" ]; } || usage
		arg=${3:-}; arg=${arg%/} ;;
	*) usage ;;
esac
[ -n "$2" ] || usage
[ -d "$2" ] || die "no such folder: $2"
top=$(git -C "$2" rev-parse --show-toplevel 2>/dev/null) || die "not in a Git checkout: $2"
if [ "$cmd" = check ]; then
	own=$(git -C "$2" rev-parse --show-prefix); own=${own%/}
	case "$own" in
		*/*/* | .git/*) die "not a <product>/<feature> folder: $own" ;;
		*/*) ;;
		*) die "not a <product>/<feature> folder: ${own:-the top of the checkout}" ;;
	esac
	[ -f "$top/$own/${own#*/} - Tech Plan.md" ] || die "no \"${own#*/} - Tech Plan.md\" in $own"
fi

# Only the units are read from GitHub by the repository's name
here=$(cd "$(dirname "$0")" && pwd)
if [ "$cmd" = overview ]; then
	plans=$(bash "$here/plans-repo.sh" "$top" 2>&1) || die "${plans#plans-repo.sh: }"
	plans=${plans%%$'\t'*}
fi

T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
g() { git --literal-pathspecs -C "$top" "$@"; }

g fetch -q origin '+refs/heads/main:refs/remotes/origin/main' 2>"$T/err" || die "can't read main from origin: $(cat "$T/err")"
g ls-tree -r -z --name-only origin/main >"$T/files" || die "can't read the list of files on main"

# Functions that the readers and the comparison share
LIB='
function trim(s) { sub(/^[ \t]+/, "", s); sub(/[ \t]+$/, "", s); return s }
function plain(s) { gsub(/[`*]/, "", s); return trim(s) }
function norm(p) { gsub(/\\/, "/", p); sub(/^\.\//, "", p); return p }
# isdoc: documentation, which features may share
# the same as in skeleton-check.sh; change both together
function isdoc(p) { p = norm(p); return p ~ /(^|\/)(README|CLAUDE|AGENTS)\.md$/ || p ~ /(^|\/)docs\// }
# holds: the same path, or a folder and something inside it
function holds(a, b) { return a == b || (a ~ /\/$/ && index(b, a) == 1) }
# shared: the file that two paths have in common, or "" if there is none
function shared(a, b) { if (isdoc(a) && isdoc(b)) return ""; return holds(a, b) ? b : (holds(b, a) ? a : "") }
'
# Functions and rules for reading a Markdown document. A line that a code block
# quotes is skipped.
READ='
function split_row(l, arr,   n, i) {
	gsub(/\\\|/, "\001", l); sub(/^[ \t]*\|/, "", l); sub(/\|[ \t]*$/, "", l)
	n = split(l, arr, "|"); for (i = 1; i <= n; i++) { gsub(/\001/, "|", arr[i]); arr[i] = trim(arr[i]) }
	return n
}
# expand: print the path, or each path that its braces stand for, after a text
function expand(before, p,   pre, post, alt, m, j) {
	if (!match(p, /\{[^}]*\}/)) { print before norm(trim(p)); return }
	pre = substr(p, 1, RSTART - 1); post = substr(p, RSTART + RLENGTH)
	m = split(substr(p, RSTART + 1, RLENGTH - 2), alt, ",")
	for (j = 1; j <= m; j++) expand(before, pre trim(alt[j]) post)
}
# paths: print each path in backticks. A word such as `.md` is no path
function paths(before, l,   p) {
	while (match(l, /`[^`]+`/)) {
		p = substr(l, RSTART + 1, RLENGTH - 2); l = substr(l, RSTART + RLENGTH)
		if (p ~ /\{/ || (p ~ /[\/.]/ ? p !~ /^\.[a-z]+$/ : p !~ /[ \t]/)) expand(before, p)
	}
}
# repository: the <owner>/<name> in a line, in small letters
function repository(l) {
	sub(/https?:\/\/github\.com\//, "", l)
	if (!match(l, /[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+/)) return ""
	l = tolower(substr(l, RSTART, RLENGTH)); sub(/\.git$/, "", l); return l
}
{ sub(/\r$/, ""); gsub(/\t/, " ") }
match($0, /^ *(```+|~~~+)/) {
	mark = substr($0, 1, RLENGTH); gsub(/ /, "", mark)
	if (fence == "") { fence = mark; next }
	# Only a line of at least as many of the same marks ends the block
	if (index(mark, fence) == 1 && trim(substr($0, RLENGTH + 1)) == "") { fence = ""; next }
}
fence != "" { next }
/^## / { sec = trim(substr($0, 4)); row = 0 }
'

# read_plan <number> <file>: a plan as rows that start with a word and the
# feature's number: status, id, owner and repo, "listed" if it has a list of
# files, "file" for each that it changes, and for each row under Other Features
# "link" with its own number, the other feature, the kind and the third cell, then
# "names" for each file in it and "asked" for the order that was asked for
read_plan() {
	awk -v N="$1" "$LIB$READ"'
function field(name,   f) {
	f = "- **" name ":**"
	if (index($0, f) != 1 || (name in got)) return 0
	got[name] = 1; value = trim(substr($0, length(f) + 1)); return value != ""
}
sec == "" && field("Status") { if (i = index(value, " · ")) value = substr(value, 1, i - 1); print "status\t" N "\t" trim(value) }
sec == "" && field("ID") { print "id\t" N "\t" value }
sec == "" && field("Owner") { sub(/ .*/, "", value); print "owner\t" N "\t" value }
sec == "" && field("Repository") && (r = repository(value)) != "" { print "repo\t" N "\t" r }
!/^ *\|/ { next }
{ row++; n = split_row($0, c) }
sec == "Affected Files" && row == 1 { for (i = 1; i <= n; i++) if (tolower(c[i]) ~ /^status/) cs = i }
sec == "Affected Files" && row > 2 && c[1] ~ /`[^`]+`/ {
	print "listed\t" N
	if (!cs || tolower(c[cs]) !~ /unchanged/) paths("file\t" N "\t", c[1])
}
sec == "Other Features" && row > 2 && plain(c[1]) != "" {
	print "link\t" N "\t" ++links "\t" plain(c[1]) "\t" plain(c[2]) "\t" c[3]
	files = c[3]; asked = ""
	if (match(files, /asked:/)) { asked = trim(substr(files, RSTART + 6)); files = substr(files, 1, RSTART - 1) }
	paths("names\t" N "\t" links "\t", files)
	if (asked != "") print "asked\t" N "\t" links "\t" asked
}' "$2"
}
# read_breakdown <number> <file>: "repo2", then "unit" for each unit, "dep" for each
# thing it depends on, and "touch" for each file that its cards change
read_breakdown() {
	awk -v N="$1" "$LIB$READ"'
/^#/ || /^\*\*/ { infiles = 0 }
/^## / { unit = sec; sub(/[ \t].*$/, "", unit) }
sec == "" && index($0, "- **Repo:**") == 1 && (r = repository($0)) != "" { print "repo2\t" N "\t" r }
/^\*\*Files\*\*/ { infiles = 1; next }
infiles && (unit in known) && /^- / {
	# What follows the paths says what changes, and may name others
	if (i = index($0, "`:")) $0 = substr($0, 1, i)
	paths("touch\t" N "\t" unit "\t", $0)
}
sec == "Work Units" && /^ *\|/ {
	row++; n = split_row($0, c)
	if (row == 1) for (i = 1; i <= n; i++) { t = tolower(plain(c[i])); if (t == "id") ci = i; if (t == "depends on") cd = i }
	if (row < 3 || !ci || !cd || (u = plain(c[ci])) == "") next
	known[u] = 1; print "unit\t" N "\t" u
	n = split(plain(c[cd]), d, ",")
	for (i = 1; i <= n; i++) { x = trim(d[i]); if (x != "" && x != "—" && x != "-") print "dep\t" N "\t" u "\t" x }
}' "$2"
}

# Every feature, as rows. This one is read from disk, so its copy on main is left out
n=0
: >"$T/facts"
add() { # <product>/<folder> <plan> [<breakdown>]
	n=$((n + 1))
	printf 'feature\t%s\t%s\t%s\n' $n "${1%%/*}" "${1#*/}" >>"$T/facts"
	read_plan $n "$2" >>"$T/facts"
	[ -z "${3:-}" ] || read_breakdown $n "$3" >>"$T/facts"
}
if [ -n "$own" ]; then
	doc="$top/$own/${own#*/} - Task Breakdown.md"
	[ -f "$doc" ] || doc=
	add "$own" "$top/$own/${own#*/} - Tech Plan.md" "$doc"
fi
declare -A there=()
features=() known=
while IFS= read -r -d '' path; do
	there[$path]=1
	[ -z "$arg" ] || [ "${path%%/*}" != "$arg" ] || [ "$path" = "$arg" ] || known=1
	f=${path%/*}
	[[ $f == */* && $f != */*/* ]] && [ "$path" = "$f/${f#*/} - Tech Plan.md" ] || continue
	[ "$f" = "$own" ] || features+=("$f")
done <"$T/files"
[ "$cmd" != overview ] || [ -z "$arg" ] || [ -n "$known" ] || die "no product $arg on main"
for f in "${features[@]+"${features[@]}"}"; do
	name=${f#*/} doc=
	g cat-file blob "origin/main:$f/$name - Tech Plan.md" >"$T/plan" || die "can't read \"$f/$name - Tech Plan.md\" from main"
	if [ -n "${there["$f/$name - Task Breakdown.md"]:-}" ]; then
		doc="$T/doc"
		g cat-file blob "origin/main:$f/$name - Task Breakdown.md" >"$doc" || die "can't read \"$f/$name - Task Breakdown.md\" from main"
	fi
	add "$f" "$T/plan" "$doc"
done

rc=0
CMD=$cmd ARG=$arg awk -F'\t' -v PREFIX="^$ID " -v OTHER="^$ID(/[A-Za-z0-9]+)?\$" "$LIB"'
$1 == "feature" {
	nf = $2; project[nf] = $3; folder[nf] = $4; path[nf] = $3 "/" $4
	if ($4 ~ PREFIX) { id[nf] = $4; sub(/ .*/, "", id[nf]) }
	next
}
$1 == "status" { status[$2] = $3; open[$2] = ($3 ~ /^(Draft|Signed off)([^A-Za-z0-9]|$)/); next }
$1 == "id" { if (!($2 in id)) id[$2] = $3; next }
$1 == "owner" { owner[$2] = $3; next }
$1 == "repo" { repo[$2] = $3; next }
$1 == "repo2" { if (!($2 in repo)) repo[$2] = $3; next }
$1 == "listed" { listed[$2] = 1; next }
$1 == "file" { file[$2, ++files[$2]] = $3; next }
$1 == "link" { links[$2] = $3; other[$2, $3] = $4; kind[$2, $3] = $5; third[$2, $3] = $6; next }
$1 == "names" { named[$2, $3, ++names[$2, $3]] = $4; next }
$1 == "asked" { asked[$2, $3] = $4; next }
$1 == "unit" { unit[$2, ++units[$2]] = $3; isunit[$2, $3] = 1; next }
$1 == "dep" { dep[$2, $3, ++deps[$2, $3]] = $4; next }
$1 == "touch" { touch[$2, $3, ++touches[$2, $3]] = $4; next }

function or_dash(s) { return s == "" ? "-" : s }
function add(list, s) { return list == "" ? s : list ", " s }
function finding(s) { print s; found = 1 }
# lead <f>: the first columns of a line about a feature
function lead(f) { return or_dash(id[f]) "\t" path[f] "\t" or_dash(status[f]) "\t" or_dash(owner[f]) }
# head <wait>: the feature in "ABC-2/WU1", and tail: the unit
function head(w) { sub(/\/.*/, "", w); return w }
function tail(w) { return w ~ /\// ? substr(w, index(w, "/") + 1) : "" }
# number: what an identifier ends with
function number(f,   s) { s = id[f]; sub(/.*-/, "", s); return s + 0 }
# row_covers <f> <g> <file> <after or beside, or undecided>: the number of a row in
# the plan of f that names the file for g, or 0
function row_covers(f, g, s, undecided,   r, k, j) {
	if (id[g] == "") return 0
	for (r = 1; r <= links[f]; r++) {
		k = kind[f, r]
		if (other[f, r] != id[g] || !(undecided ? k == "undecided" : k == "after" || k == "beside")) continue
		for (j = 1; j <= names[f, r]; j++) if (holds(named[f, r, j], s)) return r
	}
	return 0
}
# order <f> <row>: the order that a row asks for. "This one" is the plan it is in
function order(f, r,   s, i) {
	s = asked[f, r]
	if (id[f] != "" && (i = index(tolower(s), "this one"))) s = substr(s, 1, i - 1) id[f] substr(s, i + 8)
	if (s != "" && index("; " orders "; ", "; " s "; ") == 0) orders = orders (orders == "" ? "" : "; ") s
}
# compare <f> <g>: put the files that both change in clash, and those that only an
# undecided row names in undecided, with the orders asked for in orders
function compare(f, g,   i, j, s, r, q, seen) {
	clash = undecided = orders = ""
	if (where[f] != where[g]) return
	for (i = 1; i <= files[f]; i++) for (j = 1; j <= files[g]; j++) {
		s = shared(file[f, i], file[g, j])
		if (s == "" || (s in seen)) continue
		seen[s] = 1
		if (row_covers(f, g, s, 0) || row_covers(g, f, s, 0)) continue
		r = row_covers(f, g, s, 1); q = row_covers(g, f, s, 1)
		if (!r && !q) { clash = add(clash, s); continue }
		undecided = add(undecided, s)
		if (r) order(f, r)
		if (q) order(g, q)
	}
}
# awaits <f> <unit> <identifier>: whether the unit itself waits for the feature
function awaits(f, u, x,   i) { for (i = 1; i <= deps[f, u]; i++) if (head(dep[f, u, i]) == x) return 1; return 0 }
# held <f> <unit> <identifier>: the same, also through the units it depends on
function held(f, u, x,   i) {
	if (visited[u]++) return 0
	if (awaits(f, u, x)) return 1
	for (i = 1; i <= deps[f, u]; i++) if (((f, dep[f, u, i]) in isunit) && held(f, dep[f, u, i], x)) return 1
	return 0
}
# waiters <f> <identifier>: the units that wait for the feature
function waiters(f, x,   i, s) { for (i = 1; i <= units[f]; i++) if (awaits(f, unit[f, i], x)) s = add(s, unit[f, i]); return s }

function check_links(f,   r, x, g, i, j, u, w) {
	for (r = 1; r <= links[f]; r++) {
		x = other[f, r]
		if (!(x in by)) finding("link\trow\t" x "\tthere is no such feature")
		else if (kind[f, r] == "needs" && status[by[x]] ~ /^Dropped/) finding("link\trow\t" x "\tit is needed, but was dropped")
	}
	for (i = 1; i <= units[f]; i++) { u = unit[f, i]
		for (j = 1; j <= deps[f, u]; j++) { w = dep[f, u, j]
			if ((f, w) in isunit) continue
			x = head(w)
			if (w !~ OTHER) finding("link\t" u "\t" w "\tthere is no such unit")
			else if (!(x in by)) finding("link\t" u "\t" w "\tthere is no such feature")
			else if (tail(w) == "" || !open[g = by[x]]) continue
			else if (!units[g]) finding("link\t" u "\t" w "\tthe feature isn\047t split into units yet")
			else if (!((g, tail(w)) in isunit)) finding("link\t" u "\t" w "\tthere is no such unit")
		}
	}
}
function check_unheld(f,   r, x, k, i, j, m, u, s, list, seen) {
	for (r = 1; r <= links[f]; r++) {
		x = other[f, r]; k = kind[f, r]
		if ((k != "needs" && k != "after") || !(x in by) || !open[by[x]]) continue
		if (waiters(f, x) == "" && !((x, k) in said)) { said[x, k] = 1; finding("unheld\t" x "\t" k "\t-\t-") }
		if (k != "after") continue
		for (i = 1; i <= units[f]; i++) {
			u = unit[f, i]; split("", visited)
			if (held(f, u, x)) continue
			list = ""; split("", seen)
			for (j = 1; j <= touches[f, u]; j++) for (m = 1; m <= names[f, r]; m++) {
				s = shared(touch[f, u, j], named[f, r, m])
				if (s != "" && !(s in seen)) { seen[s] = 1; list = add(list, s) }
			}
			if (list != "") finding("unheld\t" x "\tafter\t" u "\t" list)
		}
	}
}
# reach <node>: remember a unit that the current one waits for
function reach(node) { if (!(node in from)) { from[node] = at; queue[++last] = node } }
# check_circles: for each unit of f, the shortest way back to itself
function check_circles(f,   i, j, k, g, u, w, start, next_at, list) {
	for (i = 1; i <= units[f]; i++) {
		start = f SUBSEP unit[f, i]
		if (start in circled) continue
		split("", from); split("", queue); queue[1] = start; last = 1
		for (next_at = 1; next_at <= last && !(start in from); next_at++) {
			at = queue[next_at]; split(at, part, SUBSEP); g = part[1]; u = part[2]
			for (j = 1; j <= deps[g, u]; j++) {
				w = dep[g, u, j]
				if ((g, w) in isunit) { reach(g SUBSEP w); continue }
				if (w !~ OTHER || !(head(w) in by) || !open[by[head(w)]]) continue
				k = by[head(w)]
				if (tail(w) != "") { if ((k, tail(w)) in isunit) reach(k SUBSEP tail(w)) }
				else for (m = 1; m <= units[k]; m++) reach(k SUBSEP unit[k, m])
			}
		}
		if (!(start in from)) continue
		list = ""
		for (at = from[start]; ; at = from[at]) {
			circled[at] = 1; split(at, part, SUBSEP); w = or_dash(id[part[1]]) "/" part[2]
			if (at == start) break
			list = ", " w list
		}
		finding("circle\t" w list)
	}
}

END {
	cmd = ENVIRON["CMD"]; arg = ENVIRON["ARG"]
	for (f = 1; f <= nf; f++) {
		# A feature that was renamed on disk is still on main under its old name
		if (cmd == "check" && f > 1 && id[f] != "" && id[f] == id[1]) { gone[f] = 1; open[f] = 0; continue }
		if (id[f] != "" && (!(id[f] in by) || (open[f] && !open[by[id[f]]]))) by[id[f]] = f
	}
	for (f = 1; f <= nf; f++) if (!(f in gone) && (f in repo) && (!(project[f] in newest) || number(f) > number(newest[project[f]]))) newest[project[f]] = f
	# Where a feature changes code: a repository, or else only its own product
	for (f = 1; f <= nf; f++) where[f] = (f in repo) ? repo[f] : (project[f] in newest) ? repo[newest[project[f]]] : "\001" project[f]

	if (cmd == "check") {
		if (!listed[1]) finding("files\tthis plan has no list of files yet")
		for (g = 2; g <= nf; g++) if (open[g]) {
			compare(1, g)
			if (clash != "") finding("clash\t" lead(g) "\t" clash)
			if (undecided != "") finding("undecided\t" lead(g) "\t" undecided "\t" or_dash(orders))
		}
		check_links(1)
		if (units[1]) { check_unheld(1); check_circles(1) }
		exit found
	}
	if (cmd == "waiting") {
		for (f = 1; f <= nf; f++) if (open[f] && id[f] != arg) {
			kinds = ""; split("", seen)
			for (r = 1; r <= links[f]; r++) { k = kind[f, r]
				if (other[f, r] == arg && (k == "needs" || k == "after") && !(k in seen)) { seen[k] = 1; kinds = add(kinds, k) } }
			list = waiters(f, arg)
			if (kinds != "" || list != "") print or_dash(id[f]) "\t" path[f] "\t" or_dash(owner[f]) "\t" or_dash(kinds) "\t" or_dash(list)
		}
		exit 0
	}
	# The files are sorted by name, which puts ABC-10 before ABC-2
	for (f = 1; f <= nf; f++) {
		for (i = f; i > 1 && project[sorted[i - 1]] == project[f] && number(sorted[i - 1]) > number(f); i--) sorted[i] = sorted[i - 1]
		sorted[i] = f
	}
	for (i = 1; i <= nf; i++) {
		f = sorted[i]
		if (arg != "" && project[f] != arg) continue
		print "feature\t" project[f] "\t" folder[f] "\t" or_dash(status[f]) "\t" or_dash(owner[f])
		if (!open[f]) continue
		for (r = 1; r <= links[f]; r++) { x = other[f, r]; print "link\t" kind[f, r] "\t" (x in by ? path[by[x]] : x) "\t" or_dash(third[f, r]) }
		for (j = 1; j <= nf; j++) { g = sorted[j]
			if (g != f && open[g] && id[f] != "") for (r = 1; r <= links[g]; r++) if (kind[g, r] == "after" && other[g, r] == id[f]) print "link\tbefore\t" path[g] "\t" or_dash(third[g, r]) }
		for (j = 1; j <= nf; j++) { g = sorted[j]
			if (g == f || !open[g]) continue
			compare(f, g)
			if (undecided != "") clash = add(clash, undecided)
			if (clash != "") print "clash\t" lead(g) "\t" clash }
		if (!listed[f]) print "files\tthis plan has no list of files yet"
		if (status[f] ~ /^Signed off/) print "units\t" path[f]
	}
}' "$T/facts" >"$T/lines" || rc=$?
[ $rc -le 1 ] || die "can't compare the plans"
if [ "$cmd" != overview ]; then
	cat "$T/lines"
	exit $rc
fi
[ $rc = 0 ] || die "can't compare the plans"

# Where the units of the signed-off features stand
while IFS= read -r line; do
	case "$line" in
		units$'\t'*)
			f=${line#*$'\t'}
			[ -n "${there["$f/${f#*/} - Task Breakdown.md"]:-}" ] || continue
			if TATTY_PLANS_REPO=$plans bash "$here/units.sh" "$f" >"$T/states" 2>"$T/err" </dev/null; then sed 's/^/unit	/' "$T/states"
			else printf 'unread\t%s\n' "$(tr -s '\n\t' '  ' <"$T/err" | sed 's/^units\.sh: //; s/ $//')"; fi ;;
		*) printf '%s\n' "$line" ;;
	esac
done <"$T/lines"
