#!/usr/bin/env bash
# approval.sh: the second approval of a plan. Keeps a project's setting for it,
# checks on GitHub whether an approval counts, and puts an approved version into
# effect.
set -euo pipefail
export LC_ALL=C

usage() {
	cat >&2 <<'EOT'
usage: approval.sh setting "<project folder>"
       approval.sh turn on|off "<project folder>"
       approval.sh check "<feature folder>"
       approval.sh apply "<feature folder>" "<message>"

The folder is <project>/ or <project>/<feature>/ in a checkout of the plans
repository.

setting  prints on or off, as the setting is on main. A project that has none is
         off. A setting that can't be read is an error, never off.
turn     writes the setting to <project>/Settings.md, with who changed it and
         when, and saves it with save-plan.sh. The checkout has to be on main. If
         the setting on main says so already, it prints that and saves nothing.
check    prints where the version of the plan stands that waits for its approval.
         It only reads.
apply    puts that version into effect on main, if it is approved. The checkout has
         to be on main, with nothing unsaved in the folder or the ideas list.

The setting is this line of the file:
"- **Second approval:** on · changed by <login>, <YYYY-MM-DDTHH:MM:SSZ>".

A plan that waits has this line in its header on main:
"- **Waiting for approval:** [#<n>](<link>) · revision <N> · holds WU3, WU5".
The finished version is in that pull request of the plans repository. check prints
one tab-separated line, the first of these that is true:

closed                              closed without a merge
changes   <login>...                these people ask for changes, and have not
                                    approved or been dismissed since
outdated  <file>...                 main has other edits of these files, which the
                                    version changes too
approved  <login> <commit> <time>   an approval counts, also after a merge by hand
merged    <commit>                  merged by hand, and no approval counts
waiting   <reason>...               anything else, and why no approval counts

An approval counts when it is the latest review of a person with write access who
isn't the owner, and was given for the last commit of the pull request. The pull
request has to go to main from a branch of the same repository, change only the
feature's folder, and be opened by the owner. The version and main have to name
the same owner. A remark is no review.

apply also goes ahead without an approval, if the setting is off, the owner signed
the version off after the setting was last changed, and the version is waiting or
changes. It doesn't if someone merged it by hand. Otherwise it refuses, and prints
the state. It takes the files that the version changes and leaves the others alone.
In the plan's header it removes the waiting line, makes a draft signed off, and says
under "Signed off by" who approved:
"- **Approved by:** <login>, <time>, revision <N>, [#<n>](<link>) at `<commit>`".
Then it carries out .tt/<feature> - Plan/ideas.md on the project's Ideas.md, saves
with <message>, and closes the pull request. That file has one change on each line,
"add: - <idea>" or "remove: - <idea>", and is deleted. If the save fails, everything
is put back. If only the closing failed, the same command finishes it.

The plans repository on GitHub is found as units.sh finds it: tatty-plans, owned
by the owner of the repository this script is in, or
TATTY_PLANS_REPO=<owner>/<name>.

Exit: 0 done, or approved
      1 refused, not approved, or nothing waits
      2 usage or environment error, including an answer from GitHub that can't be
        read
EOT
	exit 2
}

die() { echo "approval.sh: $*" >&2; exit 2; }
refuse() { echo "approval.sh: $*" >&2; exit 1; }

here=$(cd "$(dirname "$0")" && pwd)
to=
case "${1:-}" in
	setting | check) [ $# -eq 2 ] || usage ;;
	apply) [ $# -eq 3 ] && [ -n "$3" ] || usage ;;
	turn)
		[ $# -eq 3 ] || usage
		case "$2" in on | off) to=$2 ;; *) usage ;; esac ;;
	*) usage ;;
esac
cmd=$1
arg=${!#}
[ $cmd != apply ] || arg=$2
[ -n "$arg" ] || usage

# Where the folder is in the checkout. A project may be on GitHub only, so its
# folder is found from the one it is in.
dir=$arg last=
if [ ! -d "$arg" ]; then dir=$(dirname "$arg") last=$(basename "$arg"); fi
[ -d "$dir" ] || die "no such folder: $dir"
top=$(git -C "$dir" rev-parse --show-toplevel 2>/dev/null) || die "not in a Git checkout: $arg"
rel=$(git -C "$dir" rev-parse --show-prefix)$last
rel=${rel%/}
case "$cmd $rel" in
	*" .git" | *" .git/"*) die "not a folder for plans: $rel" ;;
	check\ */*/* | check\ */ | apply\ */*/* | apply\ */) die "not a <project>/<feature> folder: $rel" ;;
	check\ */* | apply\ */*) ;;
	check\ * | apply\ *) die "not a <project>/<feature> folder: ${rel:-the top of the checkout}" ;;
	*/* | *" ") die "not a <project> folder: ${rel:-the top of the checkout}" ;;
esac
# Folder names are taken literally, so a * or [ in one matches only itself.
g() { git --literal-pathspecs -C "$top" "$@"; }

T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT

# field <name> <plan or setting>: the text of the first line for that field in
# the file's header. The text below it may quote such a line as an example.
field() {
	F="- **$1:**" awk '
		{ sub(/\r$/, "") }
		/^## / { below = 1 }
		index($0, ENVIRON["F"]) == 1 && !found && !below {
			$0 = substr($0, length(ENVIRON["F"]) + 1); gsub(/^[ \t]+|[ \t]+$/, ""); print; found = 1 }' "$2"
}
# from_main <path> <file>: write the file as it is on main, as last fetched. Fails
# only if main doesn't have it.
from_main() {
	local entry
	entry=$(g ls-tree origin/main -- "$1") || die "can't read main"
	[ -n "$entry" ] || return 1
	g show "origin/main:$1" >"$2" || die "can't read $1 on main"
}

LOGIN='[A-Za-z0-9][A-Za-z0-9_-]*'
TIME='[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z'

g fetch -q origin '+refs/heads/main:refs/remotes/origin/main' || die "can't read main from origin"

# read_waiting: set plan to the plan's path, and n to the pull request that it waits
# for. Fails if it waits for none.
read_waiting() {
	local waits
	plan="$rel/${rel#*/} - Tech Plan.md"
	from_main "$plan" "$T/plan" || die "there is no plan on main: $plan"
	waits=$(field "Waiting for approval" "$T/plan")
	[ -n "$waits" ] || return 1
	[[ $waits =~ ^\[#([1-9][0-9]*)\]\( ]] || die "can't read the plan's line about its approval: $waits"
	n=${BASH_REMATCH[1]}
}
# find_plans: set plans to the plans repository on GitHub
find_plans() {
	local url
	plans=${TATTY_PLANS_REPO:-}
	if [ -z "$plans" ]; then
		url=$(git -C "$here" remote get-url origin 2>/dev/null) ||
			die "can't tell who owns this repository; set TATTY_PLANS_REPO=<owner>/<name>"
		url=$(printf '%s\n' "$url" | sed 's#/*$##; s#/[^/]*$##; s#.*[/:]##')
		[ -n "$url" ] || die "can't tell who owns this repository; set TATTY_PLANS_REPO=<owner>/<name>"
		plans="$url/tatty-plans"
	fi
}
# read_pull <n>: set state, merged_as, head, target, same_repo and author to what the
# pull request says
read_pull() {
	gh api "repos/$plans/pulls/$1" --jq '
		if (.state | IN("open", "closed")) and (.merged | type) == "boolean" and (.head.sha | type) == "string"
			and (.base.ref | type) == "string" and (.base.repo.id | type) == "number" and (.user.login | type) == "string"
			and ((.merged | not) or (.merge_commit_sha | type) == "string")
		then [(if .merged then "merged" else .state end), (.merge_commit_sha // "-"), .head.sha, .base.ref,
			(.head.repo.id == .base.repo.id), .user.login] | @tsv
		else error("not a pull request") end' >"$T/pull" 2>"$T/err" ||
		die "can't read pull request $1 of $plans: $(cat "$T/err")"
	IFS=$'\t' read -r state merged_as head target same_repo author <"$T/pull" || die "can't read pull request $1 of $plans"
}

# check [anyway]: print where the waiting version stands, and exit. With anyway,
# as if nobody asked for changes.
check() {
	read_waiting || refuse "nothing waits for an approval: $rel"
	find_plans
	read_pull "$n"
	if [ "$state" = closed ]; then answer closed; fi

	read_reviews "$n"
	local login type review commit time asks=()
	while IFS=$'\t' read -r login type review commit time; do
		# An app that reviews is not a person who asks for something
		[ "$review" = CHANGES_REQUESTED ] && [ "$type" = User ] || continue
		can_write "$login"
		[ $writes = no ] || asks+=("$login")
	done <"$T/latest"
	[ ${#asks[@]} -eq 0 ] || [ -n "${1:-}" ] || answer changes "${asks[@]}"

	# The version's files are those that differ between the head of the pull
	# request and the point where it left main
	local other=origin/main start f outside=() edited=()
	g fetch -q origin "refs/pull/$n/head" || die "can't fetch pull request $n"
	g cat-file -e "$head^{commit}" 2>/dev/null || die "pull request $n changed while it was read. Run this again"
	if [ "$state" = merged ] && [ "$target" = main ]; then
		other="$merged_as^1"
		g cat-file -e "$other^{commit}" 2>/dev/null || die "pull request $n was merged while it was read. Run this again"
	fi
	start=$(g merge-base "$other" "$head") || die "pull request $n and main have nothing in common"
	g diff --no-renames --name-only -z "$start" "$head" >"$T/files" || die "can't compare pull request $n with main"
	while IFS= read -r -d '' f; do
		case "$f" in "$rel"/*) ;; *) outside+=("$f") ;; esac
		up_to_date "$f" || edited+=("$f")
	done <"$T/files"
	[ ${#edited[@]} -eq 0 ] || answer outdated "${edited[@]}"

	# What keeps every approval from counting, and then what is wrong with each
	local owner new_owner why=() reason
	owner=$(field Owner "$T/plan"); owner=${owner%%[[:space:]]*}
	[ "$target" = main ] || why+=("the pull request goes to $target, not to main")
	[ "$same_repo" = true ] || why+=("the pull request comes from another repository")
	[ ${#outside[@]} -eq 0 ] || why+=("the pull request changes files outside the feature's folder: $(printf '%s\n' "${outside[@]}" | paste -sd, - | sed 's/,/, /g')")
	if ! same "$author" "$owner"; then why+=("$author opened the pull request, but the owner on main is ${owner:-missing}"); fi
	: >"$T/version"
	if [ -n "$(entry "$head" "$plan")" ]; then g show "$head:$plan" >"$T/version" || die "can't read the plan in pull request $n"; fi
	new_owner=$(field Owner "$T/version"); new_owner=${new_owner%%[[:space:]]*}
	if ! same "$new_owner" "$owner"; then why+=("the owner in the pull request is ${new_owner:-missing}, but on main it is ${owner:-missing}"); fi
	local general=${#why[@]}
	while IFS=$'\t' read -r login type review commit time; do
		[ "$review" = APPROVED ] || continue
		reason=
		if [ "$commit" != "$head" ]; then reason="approved an older version"
		elif [ "$type" != User ]; then reason="is not a person"
		elif same "$login" "$owner"; then reason="is the owner"
		else
			can_write "$login"
			[ $writes = yes ] || reason="has no write access to $plans"
		fi
		if [ -n "$reason" ]; then why+=("$login $reason")
		elif [ "$general" -eq 0 ]; then answer approved "$login" "$commit" "$time"; fi
	done <"$T/latest"
	[ "$state" != merged ] || answer merged "$merged_as"
	[ ${#why[@]} -gt 0 ] || why=("nobody has approved it yet")
	answer waiting "${why[@]}"
}
# answer <state> [<detail>...]: print them as one line, and exit
answer() {
	local d line=$1
	for d in "${@:2}"; do line+=$'\t'${d//[$'\t\n']/ }; done
	printf '%s\n' "$line"
	[ "$1" = approved ] || exit 1
	exit 0
}
# same <login> <login>: both are there, and are one account
same() { [ -n "$1" ] && [ "$(printf '%s' "$1" | tr A-Z a-z)" = "$(printf '%s' "$2" | tr A-Z a-z)" ]; }
# read_reviews <n>: the latest review of each person in $T/latest, as
# login<TAB>type<TAB>state<TAB>commit<TAB>time. Remarks don't replace a review.
read_reviews() {
	local page=1
	: >"$T/reviews"
	while :; do
		gh api "repos/$plans/pulls/$1/reviews?per_page=100&page=$page" --jq '
			if type != "array" then error("not a list of reviews") else .[] end
			| if (.state | type) != "string" then error("a review without a state") else . end
			# GitHub gives no user for an account that was deleted
			| [(.user.login // "ghost"), (.user.type // "-"), .state, (.commit_id // "-"),
				(.submitted_at // "-")] | @tsv' >"$T/page" 2>"$T/err" ||
			die "can't read page $page of the reviews of pull request $1 of $plans: $(cat "$T/err")"
		[ -s "$T/page" ] || break
		cat "$T/page" >>"$T/reviews"
		page=$((page + 1))
	done
	awk -F '\t' '$3 != "APPROVED" && $3 != "CHANGES_REQUESTED" && $3 != "DISMISSED" { next }
		{ k = tolower($1); if (!(k in last)) order[++n] = k; last[k] = $0 }
		END { for (i = 1; i <= n; i++) print last[order[i]] }' "$T/reviews" >"$T/latest"
}
# can_write <login>: set writes to yes or no
can_write() {
	local access
	[[ $1 =~ ^$LOGIN$ ]] || die "can't read who gave a review: $1"
	access=$(gh api "repos/$plans/collaborators/$1/permission" --jq .permission 2>"$T/err") ||
		die "can't read what access $1 has to $plans: $(cat "$T/err")"
	case "$access" in
		admin | write) writes=yes ;;
		read | none) writes=no ;;
		*) die "can't read what access $1 has to $plans: $access" ;;
	esac
}
# entry <commit> <path>: the kind and content of the file, as Git names them.
# Prints nothing if it isn't there.
entry() { g ls-tree "$1" -- "$2" | cut -f 1; }
# up_to_date <path>: main has the file as it was where the pull request left it, or
# as the pull request has it. For the plan, the line about the approval may differ.
up_to_date() {
	local now c
	now=$(entry origin/main "$1") || die "can't read $1"
	for c in "$start" "$head"; do
		[ "$(entry "$c" "$1")" != "$now" ] || return 0
	done
	[ "$1" = "$plan" ] && [ -n "$now" ] || return 1
	without_line origin/main "$1" >"$T/now"
	for c in "$start" "$head"; do
		[ -n "$(entry "$c" "$1")" ] || continue
		without_line "$c" "$1" >"$T/then"
		! cmp -s "$T/now" "$T/then" || return 0
	done
	return 1
}
# without_line <commit> <plan>: the plan without the line in its header that says
# what it waits for. The text below the header may quote such a line.
without_line() {
	g show "$1:$2" | awk '
		/^## / { below = 1 }
		!below && !found && index($0, "- **Waiting for approval:**") == 1 { found = 1; next }
		{ print }' || die "can't read $2"
}
if [ $cmd = check ]; then check; fi

project=${rel%%/*}
settings="$project/Settings.md"
# read_setting: set setting to on or off, and changed to when that was last
# changed, which is empty for a project that never had the setting
read_setting() {
	local line
	setting=off changed=
	from_main "$settings" "$T/settings" || return 0
	line=$(field "Second approval" "$T/settings")
	[[ $line =~ ^(on|off)\ ·\ changed\ by\ $LOGIN,\ ($TIME)$ ]] ||
		die "can't read the setting in $settings on main: ${line:-it has no line for the second approval}"
	setting=${BASH_REMATCH[1]} changed=${BASH_REMATCH[2]}
}
if [ $cmd = setting ]; then
	read_setting
	echo "$setting"
	exit 0
fi

# on_main <what is saved>: stop unless the checkout is on main
on_main() {
	local branch
	branch=$(g symbolic-ref -q --short HEAD) || branch="no branch"
	[ "$branch" = main ] || die "the plans checkout is on $branch; $1 saved from main"
}

# apply <message>: put the waiting version into effect, and exit
apply() {
	local rc f by= login time signed signer owner new_owner revision link has_plan=
	on_main "plans are"
	# Start from GitHub if this checkout is only behind
	g merge -q --ff-only origin/main >/dev/null 2>&1 || true
	read_waiting || finish

	find_plans
	run_check
	case "$(cut -f 1 "$T/state")" in
		approved)
			IFS=$'\t' read -r _ login _ time <"$T/state"
			[[ $time =~ ^$TIME$ ]] || die "can't read when $login approved: $time"
			by="$login, $time" ;;
		waiting | changes)
			read_setting
			[ $setting = off ] || not_yet "it is not approved"
			[ -n "$changed" ] || not_yet "it is not approved, and $project never turned the second approval off"
			# A request for changes doesn't stop it, but may hide what does
			if grep -q '^changes' "$T/state"; then run_check anyway; fi
			grep -qE '^(waiting|approved)' "$T/state" || not_yet "it is not approved" ;;
		*) not_yet "it is not approved" ;;
	esac
	IFS=$'\t' read -r state _ head _ <"$T/pull"

	touched=()
	while IFS= read -r -d '' f; do
		case "$f" in "$rel"/*) touched+=("$f") ;; *) not_yet "it changes a file outside the feature's folder: $f" ;; esac
		[ "$f" != "$plan" ] || has_plan=1
	done <"$T/files"
	[ -n "$has_plan" ] || cp "$T/plan" "$T/version"
	signed=$(field "Signed off by" "$T/version")
	[[ $signed =~ ^($LOGIN),\ ($TIME)$ ]] || die "can't read who signed off the version: ${signed:-it has no line for it}"
	signer=${BASH_REMATCH[1]} signed=${BASH_REMATCH[2]}
	if [ -z "$by" ]; then
		[ "$state" != merged ] || not_yet "it was merged by hand and is not approved"
		[[ $signed > $changed ]] || not_yet "it is not approved, and was signed off before the second approval was turned off"
		owner=$(field Owner "$T/plan") new_owner=$(field Owner "$T/version")
		same "$signer" "${owner%%[[:space:]]*}" && same "$signer" "${new_owner%%[[:space:]]*}" ||
			not_yet "it is not approved, and $signer, who signed it off, is not its owner"
		by="nobody, because the second approval was turned off"
	fi
	f=$(field "Waiting for approval" "$T/version")
	[[ $f =~ ^\[#$n\]\(([^()]+)\)\ ·\ revision\ ([1-9][0-9]*)(\ |$) ]] ||
		die "can't read the version's line about its approval: ${f:-it has none}"
	link=${BASH_REMATCH[1]} revision=${BASH_REMATCH[2]}

	main=$(g rev-parse origin/main) before=$(g rev-parse HEAD)
	ideas="$project/Ideas.md" notes="$rel/.tt/${rel#*/} - Plan/ideas.md"
	g ls-files --others -- "$rel" "$ideas" >"$T/loose" || die "can't read what has changed in $rel"
	g diff --name-only "$main" -- "$rel" "$ideas" >>"$T/loose" || die "can't compare $rel with main"
	[ ! -s "$T/loose" ] || refuse "this checkout has changes that are not on GitHub. Save or remove them first:
$(cat "$T/loose")"

	touched+=("$plan" "$notes" "$ideas")
	by="$by, revision $revision, [#$n]($link) at \`$(g rev-parse --short "$head")\`"
	if ! take_version || ! mark_plan "$by" "${signed%%T*}" || ! carry_ideas; then
		put_back || die "the version could not be written, and $rel could not be put back. main on GitHub is as it was"
		die "the version could not be written. Nothing was saved, and $rel is as it was"
	fi
	rc=0
	bash "$here/save-plan.sh" "$top/$rel" "$1" >"$T/save" 2>&1 || rc=$?
	if [ $rc -ne 0 ]; then
		cat "$T/save" >&2
		put_back || die "the version was not saved, and $rel could not be put back. main on GitHub is as it was"
		echo "approval.sh: the version was not saved, and $rel is as it was. Settle what is said above, then run the same command again" >&2
		exit $rc
	fi
	cat "$T/save"
	close_pull
	echo "the version in pull request $n is in effect"
	exit 0
}
# run_check [anyway]: run check, with what it prints in $T/state. An error ends the
# script. The other files that check writes to $T stay for apply.
run_check() {
	local rc
	set +e
	(set -e; check "$@") >"$T/state"
	rc=$?
	set -e
	[ $rc -le 1 ] && [ -s "$T/state" ] || exit $rc
}
# not_yet <why>: print the state, and refuse
not_yet() {
	cat "$T/state"
	refuse "the version is not put into effect: $1"
}
# finish: nothing waits. If the plan names the pull request it came from, an earlier
# run put it into effect, and may not have closed that one.
finish() {
	local approved
	approved=$(field "Approved by" "$T/plan")
	[[ $approved =~ ,\ \[#([1-9][0-9]*)\]\( ]] || refuse "nothing waits for an approval: $rel"
	n=${BASH_REMATCH[1]}
	find_plans
	read_pull "$n"
	close_pull
	echo "the version in pull request $n is in effect already"
	exit 0
}
close_pull() {
	[ "$state" = open ] || return 0
	gh api -X PATCH "repos/$plans/pulls/$n" -f state=closed --jq .state >"$T/closed" 2>"$T/err" && [ "$(cat "$T/closed")" = closed ] ||
		die "the version is in effect, but pull request $n could not be closed: $(cat "$T/err")
Run the same command again to close it"
}
# take_version: put the version's files in the checkout. What it removes goes first,
# because a file may have become a folder.
take_version() {
	local f kind
	while IFS= read -r -d '' f; do
		kind=$(entry "$head" "$f") || return 1
		[ -n "$kind" ] || g rm -q -f --ignore-unmatch -- "$f" || return 1
	done <"$T/files"
	while IFS= read -r -d '' f; do
		kind=$(entry "$head" "$f") || return 1
		[ -z "$kind" ] || g checkout -q "$head" -- "$f" || return 1
	done <"$T/files"
}
# mark_plan <who approved> <date of the sign-off>: change the plan's header. The text
# below it may quote the same lines.
mark_plan() {
	BY=$1 DAY=$2 awk '
		function is(name) { return index($0, "- **" name ":**") == 1 }
		/^## / { below = 1 }
		below { print; next }
		is("Waiting for approval") || is("Approved by") { next }
		{ cr = /\r$/ ? "\r" : "" }
		/^- \*\*Status:\*\*[ \t]*Draft/ {
			print "- **Status:** Signed off " ENVIRON["DAY"] " · **Revision:** 1 (see Change Log)" cr; next }
		{ print }
		is("Signed off by") && !done { print "- **Approved by:** " ENVIRON["BY"] cr; done = 1 }' "$top/$plan" >"$T/marked" &&
		cat "$T/marked" >"$top/$plan"
}
# carry_ideas: carry out the version's changes to the ideas list, and delete them
carry_ideas() {
	local list="$T/no-ideas"
	[ -f "$top/$notes" ] || return 0
	: >"$list"
	[ ! -f "$top/$ideas" ] || list="$top/$ideas"
	awk '
		{ line = $0; sub(/[ \t\r]+$/, "", line) }
		pass == 1 && line == "" { next }
		pass == 1 && line ~ /^add: - ./ { add[++n] = substr(line, 6); next }
		pass == 1 && line ~ /^remove: - ./ { gone[substr(line, 9)] = 1; next }
		pass == 1 {
			print "approval.sh: a change to the ideas list must start with \"add: - \" or \"remove: - \", but is: " line | "cat >&2"
			bad = 1; exit
		}
		line in gone { next }
		{ print; there[line] = 1 }
		END {
			if (bad) exit 1
			for (i = 1; i <= n; i++) if (!(add[i] in there)) { print add[i]; there[add[i]] = 1 }
		}' pass=1 "$top/$notes" pass=2 "$list" >"$T/list" || return 1
	if [ -f "$top/$ideas" ]; then
		cat "$T/list" >"$top/$ideas" || return 1
	elif [ -s "$T/list" ]; then
		{ printf '# %s: Ideas\n\nWishes for later, not facts about the code.\n\n' "$project"; cat "$T/list"; } >"$top/$ideas" || return 1
		# Git then knows the new list, so that put_back can remove it
		g add -- "$ideas" || return 1
	fi
	g rm -q -f --ignore-unmatch -- "$notes"
}
# put_back: undo what was written here, file by file, so that all others stay as
# they are. The folder and the ideas list were as on main.
put_back() {
	local f kind
	g reset -q --soft "$before" || return 1
	for f in "${touched[@]}"; do
		kind=$(entry "$main" "$f") || return 1
		[ -n "$kind" ] || g rm -q -f --ignore-unmatch -- "$f" || return 1
	done
	for f in "${touched[@]}"; do
		kind=$(entry "$main" "$f") || return 1
		[ -z "$kind" ] || g checkout -q "$main" -- "$f" || return 1
		g reset -q "$before" -- "$f" || return 1
	done
}
if [ $cmd = apply ]; then apply "$3"; fi

# turn
on_main "the setting is"
# Saving the same setting again would give it a new time, and an owner's sign-off
# from before that time would no longer count. A setting that can't be read is
# written anew, and one that was committed here but never sent is not left behind.
now=$(read_setting 2>/dev/null; echo "$setting $changed") || now=
if [ "${now%% *}" = $to ] && { g diff --quiet origin/main...HEAD -- "$settings" ||
	g diff --quiet origin/main HEAD -- "$settings"; } 2>/dev/null; then
	why=
	[ "$now" != "off " ] || why=", which never turned it on"
	echo "the second approval is $to already for $rel$why. Nothing was saved"
	exit 0
fi
login=$(gh api user --jq .login 2>"$T/err") || die "can't tell who is asking: $(cat "$T/err")"
[[ $login =~ ^$LOGIN$ ]] || die "can't tell who is asking: GitHub gave no login"
# Start from the setting on GitHub if this checkout is only behind. If it can't be
# brought up to date, save-plan.sh reports what is in the way.
g merge -q --ff-only origin/main >/dev/null 2>&1 || true
mkdir -p "$top/$rel"
printf '# %s: Settings\n\n- **Second approval:** %s · changed by %s, %s\n' \
	"$rel" $to "$login" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >"$top/$settings"
bash "$here/save-plan.sh" "$top/$settings" "$rel: second approval $to"
