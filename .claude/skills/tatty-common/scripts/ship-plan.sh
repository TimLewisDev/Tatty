#!/usr/bin/env bash
# ship-plan.sh: account for every decision of a finished plan.
set -euo pipefail
export LC_ALL=C

usage() {
	cat >&2 <<'EOF'
usage: ship-plan.sh list "<feature folder>"
       ship-plan.sh check "<feature folder>"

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

Exit: 0 written, or clean
      1 check found something, or the plan needs no list
      2 usage or environment error
EOF
	exit 2
}

die() { echo "ship-plan.sh: $*" >&2; exit 2; }
refuse() { echo "ship-plan.sh: $*" >&2; exit 1; }

here=$(cd "$(dirname "$0")" && pwd)
case "${1:-}" in list | check) cmd=$1 ;; *) usage ;; esac
shift
[ $# -ge 1 ] && [ -n "$1" ] || usage
arg=$1
shift
[ $# -eq 0 ] || usage

T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT

# field <name> <plan>: the text of the plan's first line for that field
field() {
	F="- **$1:**" awk '
		{ sub(/\r$/, "") }
		index($0, ENVIRON["F"]) == 1 && !found {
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
