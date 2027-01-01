#!/usr/bin/env bash
# save-plan.sh: commit one feature's folder, or a project's ideas list, settings or
# one design document, and push it to main of the plans repository it is checked out from.
set -euo pipefail
export LC_ALL=C

usage() {
	cat >&2 <<'EOF'
usage: save-plan.sh "<feature folder>" "<message>"
       save-plan.sh "<project>/Ideas.md" "<message>"
       save-plan.sh "<project>/Settings.md" "<message>"
       save-plan.sh "<project>/Design/<name>.md" "<message>"
       save-plan.sh --rename "<feature folder>" "<new folder name>" "<message>"
       save-plan.sh --next-id "<project folder>" [<abbreviation>]

The folder is <project>/<feature>/ in a checkout of the plans repository that
is on main. It holds "<feature> - Tech Plan.md", whose Status line must start
with Draft, Signed off, Shipped or Dropped.

A feature has an identifier such as ABC-4: two to five capital letters that
belong to its project, and a number. It is on the plan's line "- **ID:** ABC-4"
and starts the folder's name: "ABC-4 Big map". A new folder must have one that
is free. A folder that is on main without one can still be saved.

A plan also names its owner, by GitHub login, on the line "- **Owner:** <login>"
under the ID line. Anything after the login is left alone. A new folder must have
the line. A folder that is on main without one can still be saved and renamed.

If the project's Settings.md on main turns the second approval on, a plan can only
become Signed off with a line "- **Approved by:** ..." in its header, which
approval.sh writes. A plan that is signed off on main already is saved without it.

A plan that becomes Signed off is checked first with plan-check.sh, and refused with
the list of what it found. An approved version isn't: its thread runs the check before
it asks for the approval, because a correction afterwards would need a new one.

Commits only that folder, and the project's Ideas.md if it changed, and pushes
the commit to main. Settings.md and a design document are only saved by themselves.
A design document is a Markdown file directly in the project's Design folder, and
can be new. Other changed files stay as they are. If another thread saved first, the
commit is moved on top of theirs and pushed again, up to three times. Ideas that both
added or removed are settled line by line. Never forces a push.

--rename   moves the folder to a new name in the same project, with the files
           and links that carry the old name, and saves it. To change the
           identifier, change the plan's ID line first.
--next-id  prints the project's next free identifier. A project that has none
           yet needs the abbreviation.

A save is refused if plans-repo.sh finds no plans repository here or more than one,
or if the folder is not in a checkout of the one it finds. With
TATTY_PLANS_REPO=<owner>/<name> set, that isn't checked.

Exit: 0 saved, or nothing to save
      1 the plan's status, identifier or owner is missing or wrong, the
        identifier is taken, a second approval is missing, plan-check.sh found a
        problem at the sign-off, the save conflicts with another one, commits
        from elsewhere are waiting to be pushed, or it isn't clear which plans
        repository is meant
      2 usage or environment error, including a push that keeps failing
EOF
	exit 2
}

die() { echo "save-plan.sh: $*" >&2; exit 2; }
refuse() { echo "save-plan.sh: $*" >&2; exit 1; }

mode=save newname=
case "${1:-}" in
	-h | --help) usage ;;
	--next-id)
		mode=next; shift
		{ [ $# -eq 1 ] || [ $# -eq 2 ]; } && [ -n "$1" ] || usage ;;
	--rename)
		mode=rename; shift
		[ $# -eq 3 ] && [ -n "$1" ] && [ -n "$2" ] && [ -n "$3" ] || usage
		newname=$2 msg=$3 ;;
	*)
		[ $# -eq 2 ] && [ -n "$1" ] && [ -n "$2" ] || usage
		msg=$2
		[ ! -f "$1" ] || mode=file ;;
esac

# Where the path is in the checkout. A project folder may not exist yet, and a file
# is saved by itself, so those are found from the folder they are in.
dir=$1 last=
if [ $mode = file ] || { [ $mode = next ] && [ ! -d "$1" ]; }; then
	dir=$(dirname "$1") last=$(basename "$1")
fi
[ -d "$dir" ] || die "no such folder: $dir"
top=$(git -C "$dir" rev-parse --show-toplevel 2>/dev/null) || die "not in a Git checkout: $1"
rel=$(git -C "$dir" rev-parse --show-prefix)
rel=$rel$last
rel=${rel%/}
files="only <project>/Ideas.md, <project>/Settings.md and <project>/Design/<name>.md can be saved by themselves"
case "$mode $rel" in
	*" .git" | *" .git/"*) die "not a folder for plans: $rel" ;;
	next\ */* | "next ") die "not a <project> folder: ${rel:-the top of the checkout}" ;;
	next\ *) ;;
	file\ *)
		case "$rel" in
			*/*/*/* | */Design/.*) die "$files, not $rel" ;;
			# This would be a feature's plan, saved without its checks
			"${rel%%/*}/Design/Design - Tech Plan.md") die "a design document can't be called ${rel##*/}" ;;
			*/Design/*.md) ;;
			*/*/*) die "$files, not $rel" ;;
			*/Ideas.md | */Settings.md) ;;
			*) die "$files, not $rel" ;;
		esac ;;
	save\ */Design/*) die "a project's Design folder has no folders in it: $rel. Of files, $files" ;;
	*/*/*) die "not a <project>/<feature> folder: $rel" ;;
	*" "*/*) ;;
	*) die "not a <project>/<feature> folder: ${rel:-the top of the checkout}" ;;
esac
project=${rel%%/*}
ideas="$project/Ideas.md"
# Folder names are taken literally, so a * or [ in one matches only itself.
g() { git --literal-pathspecs -C "$top" "$@"; }

T=$(mktemp -d)
cleanup() {
	[ ! -d "$T/w" ] || g worktree remove --force "$T/w" >/dev/null 2>&1 || true
	rm -rf "$T"
}
trap cleanup EXIT

fetch() { g fetch -q origin '+refs/heads/main:refs/remotes/origin/main'; }
# has_path <commit> <path>: the path exists in the commit
has_path() { g cat-file -e "$1:$2" 2>/dev/null; }

ID='[A-Z]{2,5}-[1-9][0-9]*'
# read_ids: list the identifiers on main in $T/ids, one line for each plan:
# project<TAB>feature folder<TAB>identifier
read_ids() {
	local rc=0
	git -C "$top" grep -z --no-color --no-line-number --no-column -e '^- \*\*ID:\*\*' origin/main \
		-- ':(glob)*/*/* - Tech Plan.md' >"$T/grep" || rc=$?
	[ $rc -le 1 ] || die "can't read the identifiers on main"
	tr '\0' '\t' <"$T/grep" | tr -d '\r' | awk -F '\t' '
		seen[$1]++ { next }
		{
			path = substr($1, length("origin/main:") + 1); split(path, p, "/")
			if (p[3] != p[2] " - Tech Plan.md") next
			id = $2; sub(/^- \*\*ID:\*\*[ ]*/, "", id); sub(/[ ]+$/, "", id)
			print p[1] "\t" p[2] "\t" id
		}' | grep -E "	$ID\$" >"$T/ids" || true
}
# next_id [<abbreviation>]: the project's next identifier. A project without
# identifiers gets <abbreviation>-1. Prints nothing if there is no answer.
next_id() {
	P=$project A=${1:-} awk -F '\t' '
		{ a = $3; sub(/-.*/, "", a); n = $3; sub(/.*-/, "", n); n += 0 }
		$1 == ENVIRON["P"] { if (n > max) { max = n; abbr = a } next }
		a == ENVIRON["A"] { used = 1 }
		END {
			if (max) printf "%s-%.0f\n", abbr, max + 1
			else if (ENVIRON["A"] != "" && !used) print ENVIRON["A"] "-1"
		}' "$T/ids"
}
# abbreviation_clash <abbreviation> [<folder>...]: say why this project can't
# use the abbreviation, leaving out the named folders of the project
abbreviation_clash() {
	P=$project A=$1 X=${2:-} Y=${3:-} awk -F '\t' '
		{ a = $3; sub(/-.*/, "", a) }
		$1 != ENVIRON["P"] && a == ENVIRON["A"] { print "the project " $1 " already uses the abbreviation " a; exit }
		$1 == ENVIRON["P"] && a != ENVIRON["A"] && $1 "/" $2 != ENVIRON["X"] && $1 "/" $2 != ENVIRON["Y"] {
			print "the project " $1 " uses the abbreviation " a ", not " ENVIRON["A"]; exit }' "$T/ids"
}

if [ $mode = next ]; then
	abbr=${2:-}
	[ -z "$abbr" ] || [[ $abbr =~ ^[A-Z]{2,5}$ ]] || die "an abbreviation is two to five capital letters, not: $abbr"
	fetch || die "can't read main from origin"
	read_ids
	if [ -n "$abbr" ]; then
		clash=$(abbreviation_clash "$abbr")
		[ -z "$clash" ] || refuse "$clash"
	fi
	next=$(next_id "$abbr")
	[ -n "$next" ] || die "$project has no identifiers yet, so give its abbreviation too"
	echo "$next"
	exit 0
fi

# Nothing is saved unless it is clear which plans repository is meant
if [ -z "${TATTY_PLANS_REPO:-}" ]; then
	here=$(cd "$(dirname "$0")" && pwd)
	found=$(cd "$top" && bash "$here/plans-repo.sh" 2>&1) || refuse "${found#plans-repo.sh: }. Nothing was saved"
	# The checkout itself is looked at first, so it is the one found if it counts
	[ "${found#*$'\t'}" = "$top" ] ||
		refuse "$top is not a checkout of the plans repository, which is ${found%%$'\t'*}. Nothing was saved"
fi

branch=$(g symbolic-ref -q --short HEAD) || branch="no branch"
[ "$branch" = main ] || die "the plans checkout is on $branch; plans are saved from main"

# field <name> <file>: the text of the first line for that field in the file's
# header. The text below the first "## " heading may quote such a line.
field() {
	F="- **$1:**" awk '
		{ sub(/\r$/, "") }
		/^## / { below = 1 }
		index($0, ENVIRON["F"]) == 1 && !found && !below {
			$0 = substr($0, length(ENVIRON["F"]) + 1); gsub(/^[ \t]+|[ \t]+$/, ""); print; found = 1 }' "$2"
}
id= owner=
if [ $mode != file ]; then
	plan="$top/$rel/${rel#*/} - Tech Plan.md"
	[ -f "$plan" ] || refuse "no plan to save: $plan"
	status=$(field Status "$plan")
	printf '%s\n' "$status" | grep -qE '^(Draft|Signed off|Shipped|Dropped)([^[:alnum:]]|$)' ||
		refuse "the plan's Status must start with Draft, Signed off, Shipped or Dropped, but is: ${status:-missing}"
	id=$(field ID "$plan")
	[ -z "$id" ] || [[ $id =~ ^$ID$ ]] || refuse "the plan's ID must look like ABC-4, but is: $id"
	approved=$(field "Approved by" "$plan")
	owner=$(field Owner "$plan")
	[ -z "$owner" ] || [[ ${owner%%[[:space:]]*} =~ ^[A-Za-z0-9][A-Za-z0-9_-]*$ ]] ||
		refuse "the plan's Owner must be a GitHub login, but is: $owner"
fi

fetch || die "can't read main from origin"

# The last commit here that is on GitHub. After a save that could not bring this
# checkout up to date, that is a commit whose copy was pushed; see the end.
saved=refs/tatty/saved
if g merge-base --is-ancestor $saved HEAD 2>/dev/null && ! g merge-base --is-ancestor $saved origin/main; then
	base=$(g rev-parse $saved)
else
	base=$(g merge-base HEAD origin/main) || die "main here and on GitHub have nothing in common"
fi

# The folder's name on GitHub, if it is being renamed or was renamed by a save
# that never got there.
old=
if [ $mode = rename ]; then
	case "$newname" in */* | . | .. | .git | Ideas.md | Settings.md) die "not a folder name: $newname" ;; esac
	old=$rel rel="$project/$newname"
	if [ -e "$top/$rel" ] || has_path origin/main "$rel"; then refuse "$rel already exists"; fi
elif [ $mode = save ]; then
	old=$(g -c core.quotePath=false log --no-renames --name-status --format=tformat:commit "$base..HEAD" |
		P="$project/" NEW="$rel/${rel#*/} - Tech Plan.md" awk -F '\t' '
			function done() { if (added && gone != "" && !found) { print gone; found = 1 } added = 0; gone = "" }
			$0 == "commit" { done(); next }
			$1 == "A" && $2 == ENVIRON["NEW"] { added = 1 }
			$1 == "D" && index($2, ENVIRON["P"]) == 1 && split($2, p, "/") == 3 && p[3] == p[2] " - Tech Plan.md" {
				gone = p[1] "/" p[2] }
			END { done() }') || die "can't read the unsent commits"
fi

# A save that never reached GitHub is still a commit here. Send it along, but
# never send anyone else's commits. A folder is saved with the ideas list, and a
# file is saved alone.
also=$ideas
[ $mode != file ] || also=$rel
stray=$(g -c core.quotePath=false log --no-renames --format= --name-only "$base..HEAD" |
	REL="$rel/" OLD="${old:+$old/}" ALSO=$also awk '
		NF && $0 != ENVIRON["ALSO"] && index($0, ENVIRON["REL"]) != 1 &&
			(ENVIRON["OLD"] == "" || index($0, ENVIRON["OLD"]) != 1)' | sort -u) || die "can't read the unsent commits"
[ -z "$stray" ] || refuse "main has commits that are not on GitHub and change files outside $rel. Save or remove those first:
$stray"

# If the old name never reached GitHub, a folder there with that name is another
# feature.
[ -z "$old" ] || has_path "$base" "$old" || unsent=$old
[ -z "${unsent:-}" ] || old=

# refuse_id <reason>: refuse, and name the identifier to use instead
refuse_id() {
	local next
	next=$(next_id "${id%-*}")
	if [ -n "$next" ]; then
		refuse "$1. The next free identifier is $next: put it on the plan's ID line, and at the start of the folder's name with --rename"
	fi
	refuse "$1. Choose another abbreviation, for the plan's ID line and the start of the folder's name"
}
# signed_before: the plan is signed off on main already
signed_before() {
	local f
	for f in "$rel" "$old"; do
		[ -n "$f" ] && has_path origin/main "$f/${f#*/} - Tech Plan.md" || continue
		g show "origin/main:$f/${f#*/} - Tech Plan.md" >"$T/before" || die "can't read the plan on main"
		case "$(field Status "$T/before")" in "Signed off"*) return 0 ;; esac
	done
	return 1
}
# check_approval: refuse a plan that would become signed off without the second
# approval that the project asks for
check_approval() {
	local setting settings="$project/Settings.md"
	case "$status" in "Signed off"*) ;; *) return 0 ;; esac
	[ -z "$approved" ] || return 0
	has_path origin/main "$settings" || return 0
	! signed_before || return 0
	g show "origin/main:$settings" >"$T/settings" || die "can't read $settings on main"
	setting=$(field "Second approval" "$T/settings")
	case "$setting" in
		"on · changed by "*) refuse "this project needs a second approval before a plan counts as signed off" ;;
		"off · changed by "*) ;;
		*) die "can't read the setting in $settings on main: ${setting:-it has no line for the second approval}" ;;
	esac
}
# check_plan: refuse a plan that would become signed off with faults in it
check_plan() {
	local rc=0 folder=$rel
	[ $mode != file ] || return 0
	[ $mode = save ] || folder=${old:-$unsent}
	case "$status" in "Signed off"*) ;; *) return 0 ;; esac
	[ -z "$approved" ] && ! signed_before || return 0
	bash "$(dirname "$0")/plan-check.sh" "$top/$folder" >"$T/check" || rc=$?
	[ $rc -ne 1 ] || refuse "the plan can't be signed off yet. Nothing was saved:
$(sed -n 's/^problem	/- /p' "$T/check")"
	[ $rc -eq 0 ] || die "the plan couldn't be checked, so nothing was saved"
}
# check_main: refuse if main, as last fetched, has no place for this feature
check_main() {
	local f name=${rel#*/} name_id= clash
	[ $mode != file ] || return 0
	for f in "$rel" "$old"; do
		if [ -n "$f" ] && has_path "$base" "$f" && ! has_path origin/main "$f"; then
			refuse "$f was renamed or removed on GitHub since this checkout was updated. Nothing was sent"
		fi
	done
	read_ids
	if has_path origin/main "$rel" && ! has_path "$base" "$rel"; then
		refuse_id "another feature was saved as $rel first"
	fi
	if [[ $name =~ ^($ID)\  ]]; then name_id=${BASH_REMATCH[1]}; fi
	# The project's Design folder is on main without being a feature
	if [ -z "$name_id" ] && ! has_path origin/main "$rel/$name - Tech Plan.md"; then
		refuse_id "a new folder's name must start with the feature's identifier and a space, but is: $name"
	fi
	if [ -n "$name_id" ] && [ "$name_id" != "$id" ]; then
		refuse_id "the folder's name says $name_id, but the plan's ID line says ${id:-nothing}"
	fi
	# A renamed folder isn't new
	if [ -z "$owner" ] && ! has_path origin/main "$rel" && { [ -z "$old" ] || ! has_path origin/main "$old"; }; then
		refuse "a new plan needs an owner. Add this line under the ID line: - **Owner:** <GitHub login>"
	fi
	check_approval
	[ -n "$id" ] || return 0
	clash=$(ID=$id X=$rel Y=$old awk -F '\t' '
		$3 == ENVIRON["ID"] && $1 "/" $2 != ENVIRON["X"] && $1 "/" $2 != ENVIRON["Y"] {
			print $3 " already belongs to " $1 "/" $2; exit }' "$T/ids")
	[ -n "$clash" ] || clash=$(abbreviation_clash "${id%-*}" "$rel" "$old")
	[ -z "$clash" ] || refuse_id "$clash"
}
check_main
check_plan

# rename_links <old name> <new name> <file>: in the links of a Markdown file,
# change file and folder names that start with "<old name> - "
rename_links() {
	OLD="$1 - " NEW="$2 - " awk '
		# swap(s): change the name where a part of the path starts with it
		function swap(s,    out, i, k, hit) {
			if (index(s, "://")) return s
			out = ""; hit = 1
			for (i = 1; i <= length(s); ) {
				for (k = 1; hit && k <= 2; k++)
					if (substr(s, i, length(from[k])) == from[k]) { out = out to[k]; i += length(from[k]); break }
				hit = substr(s, i, 1) == "/"
				out = out substr(s, i, 1); i++
			}
			return out
		}
		# ending(s): how long the target is that s starts with, up to its ")"
		function ending(s,    i, c, depth) {
			if (substr(s, 1, 1) == "<") return index(s, ">") - 1
			for (i = 1; i <= length(s); i++) {
				c = substr(s, i, 1)
				if (c == "(") depth++
				if (c == ")" && depth-- == 0) return i - 1
			}
			return -1
		}
		function link(s,    n, new, lead) {
			lead = substr(s, 1, 1) == "<" ? "<" : ""
			new = lead swap(substr(s, length(lead) + 1))
			changed = new != s
			return new
		}
		# label(s): s ends with the text of a link; change a name it starts with
		function label(s,    i) {
			for (i = length(s); i > 0 && substr(s, i, 1) != "["; i--);
			return i && substr(s, i + 1, length(from[1])) == from[1] ? substr(s, 1, i) to[1] substr(s, i + 1 + length(from[1])) : s
		}
		BEGIN {
			from[1] = from[2] = ENVIRON["OLD"]; to[1] = to[2] = ENVIRON["NEW"]
			gsub(/ /, "%20", from[2]); gsub(/ /, "%20", to[2])
		}
		{
			rest = $0; out = ""
			if (match(rest, /^ *\[[^]]+\]:[ \t]*/)) {
				out = substr(rest, 1, RLENGTH); rest = link(substr(rest, RLENGTH + 1))
			}
			while (match(rest, /\]\(|\[\[/)) {
				pre = substr(rest, 1, RSTART - 1); mark = substr(rest, RSTART, 2); rest = substr(rest, RSTART + 2)
				n = mark == "[[" ? index(rest, "]]") - 1 : ending(rest)
				if (n < 0) { out = out pre mark; continue }
				target = substr(rest, 1, n); rest = substr(rest, n + 1)
				if (mark == "[[" && (i = index(target, "|"))) {
					new = link(substr(target, 1, i - 1)); text = "[" substr(target, i + 1)
					target = new "|" substr(changed ? label(text) : text, 2)
				} else {
					target = link(target)
					if (changed && mark == "](") pre = label(pre)
				}
				out = out pre mark target
			}
			print out rest
		}' "$3" >"$T/links"
	# awk ends the last line, also where the file did not
	if [ -n "$(tail -c 1 "$3")" ]; then printf '%s' "$(cat "$T/links")" >"$T/links.x"; mv "$T/links.x" "$T/links"; fi
	cmp -s "$T/links" "$3" || cat "$T/links" >"$3"
}

if [ $mode = rename ]; then
	from=${old:-$unsent}; from=${from#*/}
	mv -- "$top/$project/$from" "$top/$rel" || die "can't move $project/$from"
	if [ -d "$top/$rel/.tt" ]; then
		for f in "$top/$rel/.tt/$from - "*/; do
			[ -d "$f" ] || continue
			f=${f%/}; mv -- "$f" "$top/$rel/.tt/$newname - ${f#"$top/$rel/.tt/$from - "}"
		done
	fi
	find "$top/$rel" -type f -print0 >"$T/files"
	while IFS= read -r -d '' f; do
		name=${f##*/}
		case "$name" in
			"$from - "*) mv -- "$f" "${f%/*}/$newname - ${name#"$from - "}"; f="${f%/*}/$newname - ${name#"$from - "}" ;;
		esac
		case "$f" in *.md) rename_links "$from" "$newname" "$f" ;; esac
	done <"$T/files"
	# Commits that never reached GitHub hold only this feature. They become one
	# commit with the new name, so that the old name is never sent.
	g reset -q --soft "$base" || die "can't undo the unsent commits"
	g rm -r -q --cached --ignore-unmatch -- "$project/$from" || die "can't stage $project/$from"
fi

paths=("$rel")
if [ $mode = rename ] && [ -n "$old" ]; then paths+=("$old"); fi
g add -A -- "$rel" || die "can't stage $rel"
if [ $mode != file ] && [ -f "$top/$ideas" ]; then
	g add -- "$ideas" || die "can't stage $ideas"
	paths+=("$ideas")
fi
if ! g diff --cached --quiet HEAD -- "${paths[@]}"; then
	g commit -q -m "$msg" -- "${paths[@]}" || die "the commit failed"
elif [ -z "$(g rev-list "$base..HEAD")" ]; then
	echo "nothing to save: $rel has not changed"
	exit 0
fi

# The commit is moved in a temporary worktree, because a rebase in the checkout
# would refuse to run, or disturb, other changed files there.
w() { git --literal-pathspecs -C "$T/w" "$@"; }
# settle_ideas: end a conflict in the ideas list. Main's list stays, without the
# lines that this save removed and with the ones that it added at the end.
settle_ideas() {
	local n
	for n in 1 2 3; do w show ":$n:$ideas" >"$T/ideas.$n" 2>/dev/null || : >"$T/ideas.$n"; done
	awk '
		FNR == 1 { file = FILENAME; sub(/.*\./, "", file) }
		{ line = $0; sub(/[ \t\r]+$/, "", line) }
		file == 1 { before[line] = 1; edited = 1; next }
		file == 3 { mine[line] = 1; text[++n] = $0; key[n] = line; next }
		{ main[++m] = $0; mkey[m] = line }
		END {
			for (i = 1; i <= m; i++) {
				if (mkey[i] != "" && (mkey[i] in before) && !(mkey[i] in mine)) continue
				print main[i]; there[mkey[i]] = 1
			}
			for (i = 1; i <= n; i++) {
				# Where both started a list, the heading on main stands. Where
				# main has no list any more, this one keeps its heading.
				if (key[i] ~ /^- /) { if ((key[i] in before) || (key[i] in there)) continue }
				else if (m && (!edited || key[i] == "" || (key[i] in before) || (key[i] in there))) continue
				print text[i]; there[key[i]] = 1
			}
		}' "$T/ideas.1" "$T/ideas.3" "$T/ideas.2" >"$T/ideas"
	mkdir -p "$T/w/$project" && cat "$T/ideas" >"$T/w/$ideas" && w add -- "$ideas"
}

again="run the same command again"
[ $mode != rename ] || again="save $rel to try again"
new=$(g rev-parse HEAD)
retries=0
until g push -q origin "$new:refs/heads/main" 2>"$T/err"; do
	if [ $retries -eq 3 ]; then
		cat "$T/err" >&2
		die "the push failed $((retries + 1)) times. The save is committed here but is not on GitHub; $again"
	fi
	retries=$((retries + 1))
	fetch || die "can't reach origin. The save is committed here but is not on GitHub; $again"
	# The push may have arrived although it was reported as failed.
	if g merge-base --is-ancestor "$new" origin/main; then break; fi
	check_main
	[ -d "$T/w" ] || g worktree add -q --detach "$T/w" "$new" || die "can't create a temporary worktree"
	rc=0
	w rebase -q --onto origin/main "$base" >"$T/rebase" 2>&1 || rc=$?
	while [ $rc -ne 0 ]; do
		files=$(w -c core.quotePath=false diff --name-only --diff-filter=U)
		if [ "$files" = "$ideas" ] && settle_ideas; then
			rc=0
			GIT_EDITOR=true w rebase --continue >"$T/rebase" 2>&1 || rc=$?
			continue
		fi
		w rebase --abort >/dev/null 2>&1 || true
		[ -n "$files" ] || { cat "$T/rebase" >&2; die "can't move the commit on top of origin/main"; }
		refuse "another save changed the same lines. The save is committed here but is not on GitHub.
Run git rebase origin/main, settle these files, and save again:
$files"
	done
	new=$(w rev-parse HEAD)
	base=$(g rev-parse origin/main)
done

# Bring the checkout to what was pushed, without touching changed files. If that
# can't be done, remember that everything up to here is on GitHub.
if [ "$new" != "$(g rev-parse HEAD)" ] && ! g reset -q --keep "$new" 2>/dev/null; then
	g update-ref $saved HEAD
	echo "note: this checkout is behind GitHub, because the other save changed files that also have changes here"
fi
echo "saved $rel to main as $(g rev-parse --short "$new")"
