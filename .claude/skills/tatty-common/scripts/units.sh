#!/usr/bin/env bash
# units.sh: work out where each unit of a feature stands, from its breakdown in
# the plans repository and the build repository's pull requests.
set -eu

usage() {
	cat >&2 <<'EOF'
usage: units.sh <identifier>
       units.sh "<project>/<feature>"

The identifier is the feature's own, such as ABC-4. <feature> is the name of its
folder, with or without the identifier. If several features have the name, the
one that is not shipped or dropped counts.

Prints one tab-separated line per unit: unit, state, pull request link or "-",
and for a merged unit one more column for each box left unticked under its
"## For you to check" heading.

done         its pull request is merged
out-of-date  its pull request is open, but names an older plan revision than
             the unit needs
building     its pull request is an open draft
in-review    its pull request is open and ready
ready        no pull request, the go-ahead is given, and everything it depends
             on is there
waiting      anything else, also a unit that a waiting change to the plan holds
             back. Its pull request, if it has one, is still linked

A unit's Depends on names units of its own feature, ABC-2 for a whole other
feature and ABC-2/WU3 for one unit of it, separated by commas. A unit is there
once it is done, and a whole feature once all its units are done. Both are there
if the other feature has shipped. If it was dropped, only a unit that was merged
is there, but a wait is over if this feature's plan has an "after" row for the
other one under "## Other Features" and no "needs" row.

Each wait for another feature that isn't over is printed after everything else,
unless the unit that waits is merged. The last part is the other unit's state, how
many of the feature's units are merged, or why it can't get there or be read:
"# WU3 waits for ABC-2/WU1, Big map: building". Only the unit that waits is held.

A plan whose approval is still to come has a line in its header:
"- **Waiting for approval:** [#<n>](<link>) · revision <N> · holds WU3, WU5".
"# waiting for approval: <link>" is then printed first. For a draft it is all
that is printed. Otherwise the units after "holds" are waiting until they are
merged, and the other units carry on.

A shipped feature prints only "# shipped <date>". A dropped one prints
"# dropped <date>", then its units if it still has a breakdown; none is ready.

Other lines starting with "# " report pull requests that need a look: a second one
for the same unit, one for a unit the breakdown doesn't have, and an open one
from a fork, which is not counted. "# <unit> is held, but is not in the
breakdown" means that the plan's waiting line names a unit that doesn't exist.

A pull request names its unit on a line "Tatty-Unit: <identifier> <unit>
r<revision>". For a feature whose folder has no identifier in its name,
"Tatty-Unit: <project>/<folder> <unit> r<revision>" counts as well.

Everything is read from GitHub with gh, never from a local copy. The plans
repository is tatty-plans, owned by the owner of the repository this script is
in. Set TATTY_PLANS_REPO=<owner>/<name> to use another.

With TATTY_UNITS_ALONE=1, no other feature is looked up. A unit that names one is
then waiting until it is merged, and no line says what for. This script runs
itself that way to read another feature, so that two features that wait for each
other don't look each other up forever.

Exit: 0 printed, 2 usage error, no such feature or more than one, or something
could not be read (no states are printed then).
EOF
	exit 2
}

die() { echo "units.sh: $*" >&2; exit 2; }

ID='[A-Z][A-Z][A-Z]?[A-Z]?[A-Z]?-[1-9][0-9]*'
[ $# -eq 1 ] || usage
case "$1" in
	-h | --help) usage ;;
	*/*/* | /* | */) usage ;;
	*/*) ;;
	*) [[ $1 =~ ^$ID$ ]] || usage ;;
esac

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

# raw <path>: the file as it is on main of the plans repository
raw() { gh api -H 'Accept: application/vnd.github.raw' "repos/$plans/contents/$(url_path "$1")?ref=main"; }
# field <name> <plan>: the text of the first line for that field in the plan's
# header. The text below it may quote such a line as an example.
field() {
	F="- **$1:**" awk '
		{ sub(/\r$/, "") }
		/^## / { below = 1 }
		index($0, ENVIRON["F"]) == 1 && !found && !below {
			$0 = substr($0, length(ENVIRON["F"]) + 1); gsub(/^[ \t]+|[ \t]+$/, ""); print; found = 1 }' "$2"
}
# read_plan <project>/<folder>: put its plan in $T/plan
read_plan() {
	raw "$1/${1#*/} - Tech Plan.md" >"$T/plan" 2>"$T/err" ||
		die "can't read \"$1/${1#*/} - Tech Plan.md\" from main of $plans: $(cat "$T/err")"
}
# starting_with <identifier>: the features whose folder starts with it
starting_with() { F="$1 " awk '{ folder = $0; sub(/^[^\/]*\//, "", folder) } index(folder, ENVIRON["F"]) == 1' "$T/features"; }
finished='^(Shipped|Dropped)([^[:alnum:]]|$)'

# Every file on main, and the features: the folders that hold their own plan
gh api "repos/$plans/git/trees/main?recursive=1" --jq '
	if .truncated then "truncated" else "complete", (.tree[] | select(.type == "blob") | .path) end' >"$T/files" 2>"$T/err" ||
	die "can't read the list of files on main of $plans: $(cat "$T/err")"
[ "$(head -n 1 "$T/files")" = complete ] || die "the list of files on main of $plans is too long to read in full"
sed 1d "$T/files" | awk -F/ 'NF == 3 && $3 == $2 " - Tech Plan.md" { print $1 "/" $2 }' >"$T/features"

# The features that the argument can mean
case "$1" in
	*/*)
		F=$1 awk '$0 == ENVIRON["F"]' "$T/features" >"$T/found"
		[ -s "$T/found" ] || F=$1 awk -v ID="^$ID " '
			{ p = index($0, "/"); folder = substr($0, p + 1) }
			sub(ID, "", folder) && substr($0, 1, p) folder == ENVIRON["F"]' "$T/features" >"$T/found" ;;
	*)
		starting_with "$1" >"$T/found"
		if [ ! -s "$T/found" ]; then
			while IFS= read -r f; do
				[[ ! ${f#*/} =~ ^$ID\  ]] || continue
				read_plan "$f"
				[ "$(field ID "$T/plan")" != "$1" ] || printf '%s\n' "$f"
			done <"$T/features" >"$T/found"
		fi ;;
esac
[ -s "$T/found" ] || die "no feature $1 on main of $plans"
if [ "$(wc -l <"$T/found")" -gt 1 ]; then
	while IFS= read -r f; do
		read_plan "$f"
		[[ $(field Status "$T/plan") =~ $finished ]] || printf '%s\n' "$f"
	done <"$T/found" >"$T/unfinished"
	[ "$(wc -l <"$T/unfinished")" -eq 1 ] || die "$1 can mean more than one feature:
$(cat "$T/found")"
	mv "$T/unfinished" "$T/found"
fi
feature=$(cat "$T/found")
name=${feature#*/}

read_plan "$feature"
status=$(field Status "$T/plan")
# The feature's identifier, and the other name that its labels may use
label=$feature
if [[ $name =~ ^($ID)\  ]]; then id=${BASH_REMATCH[1]} label=; else id=$(field ID "$T/plan"); fi
doc="$feature/$name - Task Breakdown.md"
note= dropped=0
if [[ $status =~ $finished ]]; then
	note="# $(printf '%s' "${BASH_REMATCH[1]}" | tr SD sd)"
	[[ ! $status =~ ^[A-Za-z]+\ +([0-9]{4}-[0-9]{2}-[0-9]{2}) ]] || note="$note ${BASH_REMATCH[1]}"
	[ "${status#Dropped}" = "$status" ] || dropped=1
	if [ $dropped = 0 ] || ! F=$doc awk '$0 == ENVIRON["F"] { found = 1 } END { exit !found }' "$T/files"; then
		echo "$note"
		exit 0
	fi
fi

# A plan or a change that waits for its approval, and the units it holds back
waits= held=
[[ $status =~ $finished ]] || waits=$(field "Waiting for approval" "$T/plan")
if [ -n "$waits" ]; then
	note="# waiting for approval: $(printf '%s\n' "$waits" | sed 's/^[^]]*](\([^)]*\)).*/\1/')"
	held=$(printf '%s\n' "$waits" | sed -n 's/.* holds //p')
	if [[ $status == Draft* ]]; then
		echo "$note"
		exit 0
	fi
fi

raw "$doc" >"$T/doc" 2>"$T/err" || die "can't read \"$doc\" from main of $plans: $(cat "$T/err")"

# The breakdown as rows: repo, goahead, then per unit "unit <id> <needs> <deps>",
# and "other <name>" for each other feature, or unit of one, that a unit waits for
tr -d '\r' <"$T/doc" | awk -v OTHER="^$ID(/[A-Za-z0-9]+)?\$" '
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
			if (!(x in known) && x ~ OTHER) { if (!(x in other)) print "other\t" x; other[x] = 1 }
			else if (!(x in known)) bad("says " u[i] " depends on " x ", which is not one of its units")
			out = out (out == "" ? "" : ",") x
		}
		print "unit\t" u[i] "\t" needs[u[i]] "\t" out
	}
	close("cat >&2")
	exit failed ? 2 : 0
}' >"$T/units" || exit 2
repo=$(awk -F'\t' '$1 == "repo" { print $2 }' "$T/units")

# read_pulls <repository> <file>: put every pull request in the file as one P row,
# followed by its description as B rows. If that fails, $T/why says why
read_pulls() {
	local page=1
	: >"$2"
	while :; do
		gh api "repos/$1/pulls?state=all&per_page=100&page=$page" --jq '
			if type != "array" then error("not a list of pull requests") else .[] end
			| (["P", .number, (if .merged_at then "merged" else .state end), .draft, .html_url,
				(.head.repo.id != .base.repo.id)] | @tsv),
			  ((.body // "") | split("\n")[] | "B\t" + .)' >"$T/page" 2>"$T/err" || {
			echo "can't read page $page of the pull requests of $1: $(cat "$T/err")" >"$T/why"
			return 1
		}
		[ -s "$T/page" ] || break
		cat "$T/page" >>"$2"
		page=$((page + 1))
	done
}

# states <units> <pulls> <identifier> <label> <dropped> <held>: the state of each
# unit, then the notes
states() {
	tr -d '\r' <"$2" | ID=$3 LABEL=$4 DROPPED=$5 HELD=$6 awk -F'\t' '
function trim(s) { sub(/^[ \t]+/, "", s); sub(/[ \t]+$/, "", s); return s }
function note(s) { notes = notes "# " s "\n" }
# ours <name>: whether a label with this name means the feature
function ours(s) { return s != "" && (s == ENVIRON["ID"] || s == ENVIRON["LABEL"]) }
FILENAME != "-" {
	if ($1 == "goahead") go = $2 && ENVIRON["DROPPED"] == 0
	if ($1 == "unit") { u[++nu] = $2; needs[$2] = $3; deps[$2] = $4 }
	if ($1 == "over") over[$2] = 1
	if ($1 == "wait") stands[$2] = $3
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
	if (ours(l) && !((pr, id) in rev)) { rev[pr, id] = r; claims[pr] = claims[pr] " " id }
}
# better <a> <b>: whether a stands for the unit rather than b
function better(a, b) {
	if ((state[a] == "merged") != (state[b] == "merged")) return state[a] == "merged"
	return a + 0 < b + 0
}
END {
	n = split(ENVIRON["HELD"], c, ",")
	for (i = 1; i <= n; i++) {
		id = trim(c[i]); if (id == "") continue
		held[id] = 1
		if (!(id in needs)) note(id " is held, but is not in the breakdown")
	}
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
			for (j = 1; j <= n; j++) if (!(d[j] in over) && (!(d[j] in by) || state[by[d[j]]] != "merged")) s = "waiting"
		}
		if (id in held && s != "done") s = "waiting"
		print id "\t" s "\t" link extra
		if (s == "done") continue
		n = split(deps[id], d, ",")
		for (j = 1; j <= n; j++) if (d[j] in stands) waits = waits "# " id " waits for " d[j] stands[d[j]] "\n"
	}
	printf "%s%s", notes, waits
}' "$1" -
}

# only_clash <identifier>: whether this feature waits for the other one only
# because both change the same files
only_clash() {
	tr -d '\r' <"$T/plan" | F=$1 awk -F'|' '
		/^## / { here = ($0 ~ /^## Other Features[ \t]*$/) }
		here && /^[ \t]*\|/ {
			gsub(/[`* \t]/, "", $2); gsub(/[`* \t]/, "", $3)
			if ($2 == ENVIRON["F"]) link[$3] = 1
		}
		END { exit !(("after" in link) && !("needs" in link)) }'
}
# look_up <identifier>: where another feature stands, in files that start with
# $T/other-<identifier>. "is" holds missing, over, dropped, unsplit, split or
# unreadable, "name" its name, "units" its units' states, and "why" what went wrong
look_up() {
	local o="$T/other-$1" folder now build
	: >"$o.name"; : >"$o.units"; : >"$o.why"
	starting_with "$1" >"$o"
	if [ ! -s "$o" ]; then echo missing >"$o.is"; return; fi
	echo unreadable >"$o.is"
	if [ "$(wc -l <"$o")" -gt 1 ]; then echo "$1 can mean more than one feature" >"$o.why"; return; fi
	folder=$(cat "$o")
	printf ', %s' "${folder#*/"$1 "}" >"$o.name"
	raw "$folder/${folder#*/} - Tech Plan.md" >"$o.plan" 2>"$o.why" || return 0
	now=$(field Status "$o.plan")
	if [[ $now =~ $finished ]]; then
		if [ "${BASH_REMATCH[1]}" = Shipped ] || only_clash "$1"; then echo over >"$o.is"; return; fi
		echo dropped >"$o.is"
		# Its units matter only if one of them is waited for
		F="$1/" awk -F'\t' '$1 == "other" && index($2, ENVIRON["F"]) == 1 {
			print "unit\t" substr($2, length(ENVIRON["F"]) + 1) "\t0\t" }' "$T/units" >"$o.asked"
		[ -s "$o.asked" ] || return 0
	fi
	if F="$folder/${folder#*/} - Task Breakdown.md" awk '$0 == ENVIRON["F"] { found = 1 } END { exit !found }' "$T/files"; then
		TATTY_UNITS_ALONE=1 TATTY_PLANS_REPO=$plans bash "$0" "$1" >"$o.units" 2>"$o.why" || return 0
		# A draft whose approval is still to come has no units that count yet
		if [ "$(cat "$o.is")" = unreadable ]; then
			if grep -qv '^#' "$o.units"; then echo split >"$o.is"; else echo unsplit >"$o.is"; fi
		fi
	elif [ "$(cat "$o.is")" = dropped ]; then
		# Only its record is left, which links its pull requests
		build=$(field "Pull requests" "$o.plan")
		[[ $build =~ github\.com/([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+)/pull/ ]] || return 0
		if read_pulls "${BASH_REMATCH[1]}" "$o.pulls"; then states "$o.asked" "$o.pulls" "$1" "" 1 "" >"$o.units"
		else cp "$T/why" "$o.why"; fi
	else
		echo unsplit >"$o.is"
	fi
}
# settle <name>: a row for a wait: "over <name>", or "wait <name> <where it stands>"
settle() {
	local o="$T/other-${1%%/*}" unit= is state= text
	[ "${1#*/}" = "$1" ] || unit=${1#*/}
	[ -e "$o.is" ] || look_up "${1%%/*}"
	is=$(cat "$o.is")
	[ -z "$unit" ] || state=$(U=$unit awk -F'\t' '$1 == ENVIRON["U"] { print $2 }' "$o.units")
	case "$is" in
		missing) text="there is no such feature" ;;
		unsplit) text="it isn't split into units yet" ;;
		dropped) text="it was dropped" ;;
		split)
			if [ -n "$unit" ]; then text=${state:-there is no such unit}
			else
				text=$(awk -F'\t' '/^#/ { next } { n++ } $2 == "done" { d++ }
					END { if (d == n) print "done"; else print d + 0 " of " n " units are merged" }' "$o.units")
				state=$text
			fi ;;
	esac
	if [ "$is" = over ] || [ "$state" = done ]; then printf 'over\t%s\n' "$1"; return; fi
	if [ "$is" = unreadable ] || { [ -n "$unit" ] && [ -s "$o.why" ]; }; then
		text="its units can't be read: $(tr -s '\n\t' '  ' <"$o.why" | sed 's/^units\.sh: //; s/ $//')"
	fi
	printf 'wait\t%s\t%s: %s\n' "$1" "$(cat "$o.name")" "$text"
}

read_pulls "$repo" "$T/pulls" || die "$(cat "$T/why")"
if [ "${TATTY_UNITS_ALONE:-}" != 1 ]; then
	awk -F'\t' '$1 == "other" { print $2 }' "$T/units" >"$T/others"
	while IFS= read -r other; do settle "$other"; done <"$T/others" >"$T/settled"
	cat "$T/settled" >>"$T/units"
fi
states "$T/units" "$T/pulls" "$id" "$label" "$dropped" "$held" >"$T/states"
[ -z "$note" ] || echo "$note"
cat "$T/states"
