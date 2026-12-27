#!/usr/bin/env bash
# ship-plan.sh: account for every decision of a finished plan, and cut the plan
# of a shipped or dropped feature to a short record.
set -euo pipefail
export LC_ALL=C

usage() {
	cat >&2 <<'EOF'
usage: ship-plan.sh list "<feature folder>"
       ship-plan.sh check "<feature folder>"
       ship-plan.sh cut "<feature folder>" --what "<one sentence>"
                    [--docs "<link>"]... [--name "<new folder name>"]

The folder is <project>/<feature>/ in a checkout of the plans repository. It
holds "<feature> - Tech Plan.md".

list   writes "<feature> - Decisions.md" beside the plan: a row for every
       requirement, approach, exclusion, constraint and decision, in two tables.
       New rows start in the first one, with an empty last cell. Say there where
       the entry lives now, or why it ended, and move a row that needs no
       judgement to the second table. Running it again keeps the rows where they
       are and what their last cells say, but empties the cell of an entry whose
       words have changed. Any other text in the file is not kept.
check  prints a line for every entry that has no row or an empty last cell, and
       one if the list was made from another revision of the plan.
cut    replaces the plan with its record, removes every other file in the
       folder, and pushes that to main with save-plan.sh. The record links to
       the full plan in Git history. --name also gives the folder a new name.
       A plan that is cut already is left alone. Refused unless the folder is
       the same as on GitHub, and
         - a signed-off feature has every unit merged, a clean check, at
           least one --docs, and no change that still waits for its approval;
         - a dropped feature has no open pull request for a unit.
       If the save fails, the folder is put back as it was.

The plans repository is found as units.sh finds it: tatty-plans, owned by the
owner of the repository this script is in, or TATTY_PLANS_REPO=<owner>/<name>.

Exit: 0 written, clean, cut, or cut before
      1 check found something, or the cut is refused; every reason is printed
      2 usage or environment error, including a cut that could not be saved
EOF
	exit 2
}

die() { echo "ship-plan.sh: $*" >&2; exit 2; }
refuse() { echo "ship-plan.sh: $*" >&2; exit 1; }

here=$(cd "$(dirname "$0")" && pwd)
case "${1:-}" in list | check | cut) cmd=$1 ;; *) usage ;; esac
shift
[ $# -ge 1 ] && [ -n "$1" ] || usage
arg=$1
shift
what= newname= docs=()
if [ $cmd = cut ]; then
	while [ $# -gt 0 ]; do
		[ $# -ge 2 ] && [ -n "$2" ] || usage
		case "$2" in *$'\n'*) die "$1 must be one line" ;; esac
		case "$1" in
			--what) what=$2 ;;
			--docs) docs+=("$2") ;;
			--name) newname=$2 ;;
			*) usage ;;
		esac
		shift 2
	done
	[ -n "$what" ] || usage
fi
[ $# -eq 0 ] || usage

T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT

# field <name> <plan>: the text of the first line for that field in the plan's
# header. The text below it may quote such a line as an example.
field() {
	F="- **$1:**" awk '
		{ sub(/\r$/, "") }
		/^## / { below = 1 }
		index($0, ENVIRON["F"]) == 1 && !found && !below {
			$0 = substr($0, length(ENVIRON["F"]) + 1); gsub(/^[ \t]+|[ \t]+$/, ""); print; found = 1 }' "$2"
}
revision() { field Status "$1" | sed -n 's/.*\*\*Revision:\*\* *\([0-9][0-9]*\).*/\1/p'; }

# open_folder: find the plan and its list in the folder
open_folder() {
	[ -d "$arg" ] || die "no such folder: $arg"
	dir=$(cd "$arg" && pwd)
	name=$(basename "$dir")
	plan="$dir/$name - Tech Plan.md" list="$dir/$name - Decisions.md"
	[ -f "$plan" ] || die "no plan in the folder: $plan"
}

# What the awk programs share. A bar inside a cell is written "\|".
CELLS='
function trim(s) { gsub(/^[ \t]+|[ \t]+$/, "", s); return s }
# cells(line, c): split a table row; what follows a third bar stays in cell 3
# when max is 3
function cells(l, c, max,   n, i) {
	gsub(/\\\|/, "\001", l); sub(/^[ \t]*\|/, "", l); sub(/\|[ \t]*$/, "", l)
	n = split(l, c, "|")
	for (i = max + 1; max && i <= n; i++) c[max] = c[max] "\001" c[i]
	if (max && n > max) n = max
	for (i = 1; i <= n; i++) { gsub(/\001/, "\\|", c[i]); c[i] = trim(c[i]) }
	return n
}'

# entries: every entry of the plan in $T/entries, as ID<TAB>its whole statement
entries() {
	local rc=0
	bash "$here/ids.sh" defined "$plan" >"$T/defined" || rc=$?
	[ $rc -le 1 ] || die "can't read the entries of $plan"
	awk -F '\t' '$1 ~ /^(R|A|S|C|CD|NB)[0-9]/ { print $1 "\t" $2 }' "$T/defined" >"$T/lines"
	awk "$CELLS"'
		function bar(s) { gsub(/\\\|/, "\001", s); gsub(/\|/, "\001", s); gsub(/\001/, "\\|", s); return s }
		function indent(l) { match(l, /^[ \t]*/); return RLENGTH }
		function anchor(l) { sub(/[ \t]+\^[A-Za-z0-9-]+[ \t]*$/, "", l); return trim(l) }
		# gone(s): the text is only struck-through words and the mark of removal
		function gone(s,   n) {
			n = gsub(/\(removed [^)]*\)/, "", s)
			n = n && gsub(/~~[^~]*~~/, "", s)
			gsub(/[ \t.;:,*]/, "", s)
			return n && s == ""
		}
		# item(id, i): the statement that starts on line i, or "" if removed
		function item(id, i,   l, c, n, k, s, in_, head, blank, own, rest) {
			l = T[i]
			if (l ~ /^\|/) {
				n = cells(l, c, 0)
				if (gone(c[2]) || (c[2] ~ /^~~[^~]*~~$/ && l ~ /\(removed /)) return ""
				# what was decided, and what the decision is
				return c[2] (n > 2 && c[3] != "" ? ": " c[3] : "")
			}
			head = l ~ /^#/; in_ = indent(l)
			if (head) { s = l; sub(/^#+[ \t]+[A-Z]+[0-9]+[a-z]?[.: \t]*/, "", s) }
			else {
				s = substr(l, index(l, "**" id) + length(id) + 2)
				if (s ~ /^ \(removed/) return ""
				sub(/^ \([^)]*\)/, "", s); sub(/^(:\*\*|\*\*[:,]?)/, "", s)
			}
			s = anchor(s); own = 1
			for (k = i + 1; k <= N; k++) {
				l = T[k]
				if (l ~ /^[ \t]*$/) { blank = 1; continue }
				if (l ~ /^#/) break
				if (!head && indent(l) <= in_ && (blank || l ~ /^[ \t]*(([-*+]|[0-9]+\.)[ \t]|\||```|~~~)/)) break
				if (l ~ /^[ \t]*(```|~~~)/) continue
				if (own && l ~ /^[ \t]*([-*+]|[0-9]+\.)[ \t]/) { if (gone(s)) return ""; own = 0 }
				rest = anchor(l)
				if (sub(/^([-*+]|[0-9]+\.)[ \t]+/, "", rest)) rest = "· " rest
				s = s " " rest; blank = 0
			}
			if (own && gone(s)) return ""
			return s
		}
		FNR == NR { split($0, d, "\t"); id[++n] = d[1]; at[n] = d[2]; next }
		{ sub(/\r$/, ""); gsub(/\t/, " "); T[++N] = $0 }
		END {
			# a row in a table gives way to a fuller definition elsewhere
			for (i = 1; i <= n; i++) if (!(id[i] in best) || (T[best[id[i]]] ~ /^\|/ && T[at[i]] !~ /^\|/)) best[id[i]] = at[i]
			for (i = 1; i <= n; i++) if (best[id[i]] == at[i]) {
				s = item(id[i], at[i]); if (s != "") print id[i] "\t" bar(trim(s))
			}
		}' "$T/lines" "$plan" >"$T/entries"
}

# rows: the rows of the list in $T/rows, as ID, table (1 or 2), statement, place
rows() {
	: >"$T/rows"
	[ -f "$list" ] || return 0
	awk "$CELLS"'
		{ sub(/\r$/, ""); gsub(/\t/, " ") }
		/^## / { table = /^## For you to judge/ ? 1 : 2; next }
		table && /^[ \t]*\|/ {
			n = cells($0, c, 3); id = c[1]; gsub(/[`*]/, "", id)
			if (id !~ /^(R|A|S|C|CD|NB)[0-9]+[a-z]?$/) next
			if (n < 3) c[3] = ""
			if (n < 2) c[2] = ""
			# a row that was copied instead of moved: the filled one counts
			if (id in place) { if (place[id] != "" || c[3] == "") next } else order[++m] = id
			tab[id] = table; words[id] = c[2]; place[id] = c[3]
		}
		END { for (i = 1; i <= m; i++) { id = order[i]; print id "\t" tab[id] "\t" words[id] "\t" place[id] } }' "$list" >"$T/rows"
}

write_list() {
	local rev
	rev=$(revision "$plan")
	[ -n "$rev" ] || refuse "the plan's Status has no revision. Only a signed-off plan needs a list"
	entries
	[ -s "$T/entries" ] || refuse "the plan has no entries to list: $plan"
	rows
	NAME=$name REV=$rev awk -F '\t' '
		function table(t, title,   i, id) {
			print "\n## " title "\n\n| Entry | What was decided | Where it lives now, or why it ended |\n|---|---|---|"
			for (i = 1; i <= n; i++) { id = order[i]; if (tab[id] == t) print "| " id " | " words[id] " | " (place[id] == "" ? "" : place[id] " ") "|" }
		}
		FILENAME ~ /rows$/ { oldtab[$1] = $2; old[$1] = $3; oldplace[$1] = $4; next }
		{
			order[++n] = $1; words[$1] = $2
			tab[$1] = ($1 in oldtab) ? oldtab[$1] : 1
			if (($1 in old) && old[$1] == $2) place[$1] = oldplace[$1]
		}
		END {
			print "# " ENVIRON["NAME"] ": Decisions\n\n- **Plan:** revision " ENVIRON["REV"]
			table(1, "For you to judge")
			table(2, "Shown by the code, or ended with the plan")
		}' "$T/rows" "$T/entries" >"$T/list"
	cat "$T/list" >"$list"
	echo "wrote $list: $(wc -l <"$T/entries" | tr -d ' ') entries"
}

# check_list: print what the list still lacks; fails if that is anything
check_list() {
	local rev made
	if [ ! -f "$list" ]; then echo "there is no list: $list"; return 1; fi
	entries; rows
	if [ ! -s "$T/entries" ]; then echo "the plan has no entries: $plan"; return 1; fi
	rev=$(revision "$plan") made=$(field Plan "$list")
	{
		if [ -z "$rev" ] || [ "$made" != "revision $rev" ]; then
			echo "the list was made from ${made:-no revision}, but the plan is at revision ${rev:-(none)}: run list again"
		fi
		awk -F '\t' '
			FILENAME ~ /rows$/ { place[$1] = $4; next }
			!($1 in place) { print $1 " has no row: " $2; next }
			place[$1] == "" { print $1 " has no place yet: " $2 }' "$T/rows" "$T/entries"
	} >"$T/missing"
	cat "$T/missing"
	[ ! -s "$T/missing" ]
}

case $cmd in
	list) open_folder; write_list; exit 0 ;;
	check) open_folder; check_list || exit 1; echo "every entry has a place"; exit 0 ;;
esac

# From here on: cut

plans=${TATTY_PLANS_REPO:-}
if [ -z "$plans" ]; then
	url=$(git -C "$here" remote get-url origin 2>/dev/null) ||
		die "can't tell who owns this repository; set TATTY_PLANS_REPO=<owner>/<name>"
	owner=$(printf '%s\n' "$url" | sed 's#/*$##; s#/[^/]*$##; s#.*[/:]##')
	[ -n "$owner" ] || die "can't tell who owns this repository; set TATTY_PLANS_REPO=<owner>/<name>"
	plans="$owner/tatty-plans"
fi

# url_path <path>: percent-encoded, slashes kept
url_path() {
	local s=$1 i c
	for ((i = 0; i < ${#s}; i++)); do
		c=${s:i:1}
		case "$c" in
			[a-zA-Z0-9._~/-]) printf '%s' "$c" ;;
			*) printf '%%%02X' "$(($(printf '%d' "'$c") & 255))" ;;
		esac
	done
}

# The folder is gone once it was cut under a new name, so find it from its parent
if [ -d "$arg" ]; then dir=$arg last=; else dir=$(dirname "$arg") last=$(basename "$arg"); fi
[ -d "$dir" ] || die "no such folder: $dir"
top=$(git -C "$dir" rev-parse --show-toplevel 2>/dev/null) || die "not in a Git checkout: $arg"
rel=$(git -C "$dir" rev-parse --show-prefix)$last
rel=${rel%/}
case "$rel" in
	.git | .git/* | */*/* | /*) die "not a <project>/<feature> folder: $rel" ;;
	*/*) ;;
	*) die "not a <project>/<feature> folder: ${rel:-the top of the checkout}" ;;
esac
case "$newname" in */* | . | .. | .git) die "not a folder name: $newname" ;; esac
project=${rel%%/*} name=${rel#*/}
[ "$newname" != "$name" ] || newname=
new="$project/${newname:-$name}"
# Folder names are taken literally, so a * or [ in one matches only itself.
g() { git --literal-pathspecs -C "$top" "$@"; }

g fetch -q origin '+refs/heads/main:refs/remotes/origin/main' || die "can't read main from origin"
commit=$(g rev-parse origin/main)
# main_plan <project>/<folder>: put its plan, as it is on main, in $T/plan
main_plan() { g show "$commit:$1/${1#*/} - Tech Plan.md" >"$T/plan" 2>/dev/null; }

for f in "$new" "$rel"; do
	main_plan "$f" || continue
	status=$(field Status "$T/plan")
	case "$status" in
		Shipped | Shipped[!a-zA-Z0-9]*) ;;
		Dropped | Dropped[!a-zA-Z0-9]*)
			[ "$(g ls-tree -r --name-only "$commit" -- "$f" | wc -l)" -eq 1 ] && [ -n "$(field "Full plan" "$T/plan")" ] || continue ;;
		*) continue ;;
	esac
	echo "$f is cut already: $status"
	exit 0
done
main_plan "$rel" || refuse "there is no plan for $rel on GitHub"
[ -d "$top/$rel" ] || refuse "$rel is on GitHub but not in this checkout. Bring the checkout up to date first"

: >"$T/reasons"
reason() { printf -- '- %s\n' "$1" >>"$T/reasons"; }
# more <file>: the lines that belong to the last reason
more() { sed 's/^/    /' "$1" >>"$T/reasons"; }

# Compare the files themselves with GitHub, in an index of their own. The commit
# that is checked out may be behind, and ignored files would be lost as well.
export GIT_INDEX_FILE="$T/index"
g read-tree "$commit" && g add -A -f -- "$rel" || die "can't compare $rel with GitHub"
g -c core.quotePath=false diff --cached --no-renames --name-only "$commit" -- "$rel" >"$T/changed" || die "can't compare $rel with GitHub"
unset GIT_INDEX_FILE
if [ -s "$T/changed" ]; then
	reason "these files are not the same as on GitHub. Save them, or bring the checkout up to date:"
	more "$T/changed"
fi

id=
if [ -n "$newname" ]; then
	if [ -e "$top/$new" ] || g cat-file -e "$commit:$new" 2>/dev/null; then reason "$new already exists"; fi
	id=${newname%% *}
	{ [[ $id =~ ^[A-Z]{2,5}-[1-9][0-9]*$ ]] && [ "$id" != "$newname" ]; } ||
		reason "the new name must start with an identifier such as ABC-4 and a space: $newname"
else
	id=$(field ID "$T/plan")
	[ -n "$id" ] || reason "the plan has no identifier. Give the folder a name that starts with one, with --name"
fi

# units_in <state>...: the units that units.sh gives one of these states
units_in() { S=" $* " awk -F '\t' '/^#/ { next } index(ENVIRON["S"], " " $2 " ") { print $1 " is " $2 ($3 == "-" ? "" : ": " $3) }' "$T/units"; }
: >"$T/units"
case "$status" in
	"Signed off"*)
		form=shipped
		if ! bash "$here/units.sh" "$rel" >"$T/units" 2>"$T/err"; then
			reason "the units can't be read:"; more "$T/err"
		elif ! grep -qv '^#' "$T/units"; then
			reason "the feature has no units"
		else
			units_in waiting ready building in-review out-of-date >"$T/open"
			if [ -s "$T/open" ]; then reason "not every unit is merged:"; more "$T/open"; fi
		fi
		plan="$top/$rel/$name - Tech Plan.md" list="$top/$rel/$name - Decisions.md"
		if [ -f "$plan" ] && ! check_list >"$T/check"; then reason "the list of decisions is not finished:"; more "$T/check"; fi
		[ ${#docs[@]} -gt 0 ] || reason "nothing says where the feature is documented: give at least one --docs"
		waits=$(field "Waiting for approval" "$T/plan")
		[ -z "$waits" ] || reason "a change to the plan still waits for its approval: $(printf '%s\n' "$waits" | sed 's/^[^]]*](\([^)]*\)).*/\1/')" ;;
	Dropped*)
		form=dropped
		if ! bash "$here/units.sh" "$rel" >"$T/units" 2>"$T/err"; then
			reason "the units can't be read:"; more "$T/err"
		else
			units_in building in-review out-of-date >"$T/open"
			if [ -s "$T/open" ]; then reason "a unit still has an open pull request:"; more "$T/open"; fi
		fi ;;
	*) reason "only a signed-off or dropped plan can be cut, but its Status is: ${status:-missing}" ;;
esac
[ ! -s "$T/reasons" ] || refuse "$rel can't be cut:
$(cat "$T/reasons")"

# joined <separator>: the lines read, on one line, or "none"
joined() { SEP=$1 awk '!seen[$0]++ { out = out (n++ ? ENVIRON["SEP"] : "") $0 } END { print n ? out : "none" }'; }
prs=$(awk -F '\t' '!/^#/ && $3 != "-" { n = $3; sub(/.*\//, "", n); print "[#" n "](" $3 ")" }' "$T/units" | joined ", ")
unticked=$(awk -F '\t' '!/^#/ { for (i = 4; i <= NF; i++) print $i }' "$T/units" | joined "; ")
documented=$(printf '%s\n' ${docs[@]+"${docs[@]}"} | sed '/^$/d' | joined ", ")
full="https://github.com/$plans/tree/$commit/$(url_path "$rel")"
[ $form = dropped ] || status="Shipped $(date +%F)"
title=${newname:-$name}
if [[ $title =~ ^[A-Z]{2,5}-[1-9][0-9]*\ (.+)$ ]]; then title=${BASH_REMATCH[1]}; fi

# The record, from its template: the first form is the shipped one, the second
# the dropped one
FORM=$form TITLE=$title STATUS=$status ID=$id WHAT=$what DOCS=$documented PRS=$prs LEFT=$unticked FULL=$full awk '
	BEGIN {
		v["Status"] = ENVIRON["STATUS"]; v["ID"] = ENVIRON["ID"]; v["What shipped"] = v["What was merged"] = ENVIRON["WHAT"]
		v["Documented in"] = ENVIRON["DOCS"]; v["Pull requests"] = ENVIRON["PRS"]; v["Left unticked"] = ENVIRON["LEFT"]
		v["Full plan"] = ENVIRON["FULL"]; want = ENVIRON["FORM"] == "shipped" ? 1 : 2
	}
	{ sub(/\r$/, "") }
	/^```markdown$/ { inside = ++form == want; next }
	/^```$/ { inside = 0; next }
	!inside { next }
	/^# / { print "# " ENVIRON["TITLE"]; next }
	match($0, /^- \*\*[^*]*:\*\*/) {
		f = substr($0, 5, RLENGTH - 7)
		if (!(f in v)) { print "ship-plan.sh: the record has a line that is not known here: " f | "cat >&2"; bad = 1; exit }
		print "- **" f ":** " v[f]; n++; next
	}
	{ print }
	END { exit bad || n != 7 }' "$here/../templates/record.md" >"$T/record" || die "can't fill in templates/record.md"

before=$(g rev-parse HEAD)
# put_back: undo a cut that was not saved. What is removed here is on GitHub, in
# the commit that the folder was compared with.
put_back() {
	g reset -q --soft "$before" || return 1
	if [ -n "$newname" ]; then
		g rm -r -q --cached --ignore-unmatch -- "$new" && rm -rf -- "${top:?}/$new" || return 1
	fi
	rm -rf -- "${top:?}/$rel"
	g checkout -q "$commit" -- "$rel" || return 1
	# save-plan.sh commits the ideas list with the folder; it stays as a change
	g reset -q -- "$project/Ideas.md" 2>/dev/null || true
}
(
	shopt -s dotglob nullglob
	for f in "$top/$rel"/*; do
		[ "${f##*/}" = "$name - Tech Plan.md" ] || rm -rf -- "$f"
	done
	cat "$T/record" >"$top/$rel/$name - Tech Plan.md"
) || { put_back || true; die "can't write the record in $rel"; }

msg="$id $title: $form, plan cut to its record"
rc=0
if [ -n "$newname" ]; then
	bash "$here/save-plan.sh" --rename "$top/$rel" "$newname" "$msg" >"$T/save" 2>&1 || rc=$?
else
	bash "$here/save-plan.sh" "$top/$rel" "$msg" >"$T/save" 2>&1 || rc=$?
fi
if [ $rc -ne 0 ]; then
	cat "$T/save" >&2
	put_back || die "the cut was not saved, and $rel could not be put back. The full plan is safe on GitHub. To get it back here:
git checkout $commit -- '$rel'"
	echo "ship-plan.sh: the cut was not saved. Nothing has reached GitHub, and $rel is here as it was. Settle what is said above, then run the same cut again" >&2
	exit $rc
fi

cat "$T/save"
grep '^# .* also named by ' "$T/units" || true
echo "record: https://github.com/$plans/blob/main/$(url_path "$new/${new#*/} - Tech Plan.md")"
echo "full plan: $full"
