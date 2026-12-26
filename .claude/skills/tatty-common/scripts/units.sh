#!/usr/bin/env bash
# units.sh: work out where each unit of a feature stands, from its breakdown in
# the plans repository and the build repository's pull requests.
set -eu

usage() {
	cat >&2 <<'EOF'
usage: units.sh "<project>/<feature>"

Prints one tab-separated line per unit: unit, state, pull request link or "-",
and for a merged unit one more column for each box left unticked under its
"## For you to check" heading.

done         its pull request is merged
out-of-date  its pull request is open, but names an older plan revision than
             the unit needs
building     its pull request is an open draft
in-review    its pull request is open and ready
ready        no pull request, the go-ahead is given, and every unit it depends
             on is done
waiting      anything else

Lines starting with "# " report pull requests that need a look: a second one
for the same unit, one for a unit the breakdown doesn't have, and an open one
from a fork, which is not counted.

Everything is read from GitHub with gh, never from a local copy. The plans
repository is tatty-plans, owned by the owner of the repository this script is
in. Set TATTY_PLANS_REPO=<owner>/<name> to use another.

Exit: 0 printed, 2 usage error, or something could not be read (no states are
printed then).
EOF
	exit 2
}

die() { echo "units.sh: $*" >&2; exit 2; }

[ $# -eq 1 ] || usage
case "$1" in
	-h | --help) usage ;;
	*/*/* | /* | */) usage ;;
	*/*) ;;
	*) usage ;;
esac
feature=$1
name=${feature#*/}

plans=${TATTY_PLANS_REPO:-}
if [ -z "$plans" ]; then
	url=$(git -C "$(dirname "$0")" remote get-url origin 2>/dev/null) ||
		die "can't tell who owns this repository; set TATTY_PLANS_REPO=<owner>/<name>"
	owner=$(printf '%s\n' "$url" | sed 's#/*$##; s#/[^/]*$##; s#.*[/:]##')
	[ -n "$owner" ] || die "can't tell who owns this repository; set TATTY_PLANS_REPO=<owner>/<name>"
	plans="$owner/tatty-plans"
fi

# url_path <path>: percent-encoded, slashes kept
url_path() {
	local LC_ALL=C s=$1 i c
	for ((i = 0; i < ${#s}; i++)); do
		c=${s:i:1}
		case "$c" in
			[a-zA-Z0-9._~/-]) printf '%s' "$c" ;;
			*) printf '%%%02X' "$(($(printf '%d' "'$c") & 255))" ;;
		esac
	done
}

T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT

doc="$feature/$name - Task Breakdown.md"
gh api -H 'Accept: application/vnd.github.raw' "repos/$plans/contents/$(url_path "$doc")?ref=main" >"$T/doc" 2>"$T/err" ||
	die "can't read \"$doc\" from main of $plans: $(cat "$T/err")"

# The breakdown as rows: repo, goahead, then per unit "unit <id> <needs> <deps>"
tr -d '\r' <"$T/doc" | awk '
function trim(s) { sub(/^[ \t]+/, "", s); sub(/[ \t]+$/, "", s); return s }
function plain(s) { gsub(/[`*]/, "", s); return trim(s) }
function split_row(l, arr,   n, i) {
	gsub(/\\\|/, "\001", l); sub(/^[ \t]*\|/, "", l); sub(/\|[ \t]*$/, "", l)
	n = split(l, arr, "|"); for (i = 1; i <= n; i++) arr[i] = plain(arr[i])
	return n
}
function bad(s) { print "units.sh: the breakdown " s | "cat >&2"; failed = 1 }
/^[ \t]*(```|~~~)/ { fence = !fence; next }
fence { next }
/^## / { sec = trim(substr($0, 4)); hdr = 1; unit = sec; sub(/[ \t].*$/, "", unit); next }
sec == "" && /^- \*\*Repo:\*\*/ && match($0, /[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+/) { repo = substr($0, RSTART, RLENGTH) }
sec == "" && /^- \*\*Go-ahead:\*\*[ \t]*[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]/ { go = 1 }
sec == "Work Units" && /^[ \t]*\|/ {
	n = split_row($0, c)
	if (hdr == 1) { for (i = 1; i <= n; i++) { if (tolower(c[i]) == "id") ci = i; if (tolower(c[i]) == "depends on") cd = i }; hdr = 2; next }
	if (hdr == 2) { hdr = 3; next }
	if (ci && cd && c[ci] != "") { u[++nu] = c[ci]; known[c[ci]] = 1; dep[nu] = c[cd] }
}
/^[ \t]*\|/ { split_row($0, c); if (c[1] == "Needs revision" && !(unit in needs) && c[2] ~ /^[0-9]+$/) needs[unit] = c[2] }
END {
	if (repo == "") bad("has no Repo line with <owner>/<name>")
	if (!nu) bad("has no Work Units table with ID and Depends on")
	print "repo\t" repo; print "goahead\t" go + 0
	for (i = 1; i <= nu; i++) {
		if (!(u[i] in needs)) bad("has no Needs revision for " u[i])
		n = split(dep[i], d, ","); out = ""
		for (j = 1; j <= n; j++) {
			x = trim(d[j]); if (x == "" || x == "—" || x == "-") continue
			if (!(x in known)) bad("says " u[i] " depends on " x ", which is not one of its units")
			out = out (out == "" ? "" : ",") x
		}
		print "unit\t" u[i] "\t" needs[u[i]] "\t" out
	}
	close("cat >&2")
	exit failed ? 2 : 0
}' >"$T/units" || exit 2
repo=$(awk -F'\t' '$1 == "repo" { print $2 }' "$T/units")

# Every pull request as one P row, followed by its description as B rows
: >"$T/pulls"
page=1
while :; do
	gh api "repos/$repo/pulls?state=all&per_page=100&page=$page" --jq '
		if type != "array" then error("not a list of pull requests") else .[] end
		| (["P", .number, (if .merged_at then "merged" else .state end), .draft, .html_url,
			(.head.repo.id != .base.repo.id)] | @tsv),
		  ((.body // "") | split("\n")[] | "B\t" + .)' >"$T/page" 2>"$T/err" ||
		die "can't read page $page of the pull requests of $repo: $(cat "$T/err")"
	[ -s "$T/page" ] || break
	cat "$T/page" >>"$T/pulls"
	page=$((page + 1))
done

tr -d '\r' <"$T/pulls" | FEATURE=$feature awk -F'\t' '
function trim(s) { sub(/^[ \t]+/, "", s); sub(/[ \t]+$/, "", s); return s }
function note(s) { notes = notes "# " s "\n" }
BEGIN { feature = ENVIRON["FEATURE"] }
FILENAME != "-" {
	if ($1 == "goahead") go = $2
	if ($1 == "unit") { u[++nu] = $2; needs[$2] = $3; deps[$2] = $4 }
	next
}
$1 == "P" {
	pr = $2; if (pr in state) { pr = ""; next }   # moved to the next page while reading
	state[pr] = $3; draft[pr] = $4; url[pr] = $5; fork[pr] = $6; order[++np] = pr; checks = 0; next
}
pr == "" { next }
{
	line = trim(substr($0, 3))
	if (line ~ /^##? /) checks = (line ~ /^## For you to check[ \t#]*$/)
	else if (checks && line ~ /^- \[ \]/) { t = trim(substr(line, 6)); gsub(/\t/, " ", t); left[pr] = left[pr] "\t" t }
	if (index(line, "Tatty-Unit: ") != 1) next
	# A feature name may hold spaces: the unit and revision are the last two words
	l = substr(line, 13)
	if (!match(l, / r[0-9]+$/)) next
	r = substr(l, RSTART + 2); l = substr(l, 1, RSTART - 1)
	if (!match(l, / [^ ]+$/)) next
	id = substr(l, RSTART + 1); l = trim(substr(l, 1, RSTART - 1))
	if (l == feature && !((pr, id) in rev)) { rev[pr, id] = r; claims[pr] = claims[pr] " " id }
}
# better <a> <b>: whether a stands for the unit rather than b
function better(a, b) {
	if ((state[a] == "merged") != (state[b] == "merged")) return state[a] == "merged"
	return a + 0 < b + 0
}
END {
	for (i = 1; i <= np; i++) {
		p = order[i]; if (state[p] == "closed") continue
		n = split(claims[p], c, " ")
		for (j = 1; j <= n; j++) {
			id = c[j]
			if (!(id in needs)) { note(id " is not in the breakdown: " url[p]); continue }
			if (state[p] == "open" && fork[p] == "true") { note(id " is also named by a pull request from a fork, not counted: " url[p]); continue }
			if (!(id in by)) by[id] = p
			else if (better(p, by[id])) { note(id " is also named by " url[by[id]]); by[id] = p }
			else note(id " is also named by " url[p])
		}
	}
	for (i = 1; i <= nu; i++) {
		id = u[i]; link = "-"; extra = ""
		if (id in by) {
			p = by[id]; link = url[p]
			if (state[p] == "merged") { s = "done"; extra = left[p] }
			else if (rev[p, id] + 0 < needs[id] + 0) s = "out-of-date"
			else s = (draft[p] == "true" ? "building" : "in-review")
		} else {
			s = (go ? "ready" : "waiting")
			n = split(deps[id], d, ",")
			for (j = 1; j <= n; j++) if (!(d[j] in by) || state[by[d[j]]] != "merged") s = "waiting"
		}
		print id "\t" s "\t" link extra
	}
	printf "%s", notes
}' "$T/units" -
