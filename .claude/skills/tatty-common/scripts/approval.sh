#!/usr/bin/env bash
# approval.sh: the second approval of a plan. Keeps a project's setting for it, and
# checks on GitHub whether an approval counts.
set -euo pipefail
export LC_ALL=C

usage() {
	cat >&2 <<'EOT'
usage: approval.sh setting "<project folder>"
       approval.sh turn on|off "<project folder>"
       approval.sh check "<feature folder>"

The folder is <project>/ or <project>/<feature>/ in a checkout of the plans
repository.

setting  prints on or off, as the setting is on main. A project that has none is
         off. A setting that can't be read is an error, never off.
turn     writes the setting to <project>/Settings.md, with who changed it and
         when, and saves it with save-plan.sh. The checkout has to be on main.
         Turning it on is refused for now, because the skills can't ask for an
         approval yet.
check    prints where the version of the plan stands that waits for its approval.
         It only reads.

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
	turn)
		[ $# -eq 3 ] || usage
		case "$2" in on | off) to=$2 ;; *) usage ;; esac ;;
	*) usage ;;
esac
cmd=$1
arg=${!#}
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
	check\ */*/* | check\ */) die "not a <project>/<feature> folder: $rel" ;;
	check\ */*) ;;
	check\ *) die "not a <project>/<feature> folder: ${rel:-the top of the checkout}" ;;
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

# check: print where the waiting version stands, and exit
check() {
	local plan="$rel/${rel#*/} - Tech Plan.md" waits n url
	from_main "$plan" "$T/plan" || die "there is no plan on main: $plan"
	waits=$(field "Waiting for approval" "$T/plan")
	[ -n "$waits" ] || refuse "nothing waits for an approval: $rel"
	[[ $waits =~ ^\[#([1-9][0-9]*)\]\( ]] || die "can't read the plan's line about its approval: $waits"
	n=${BASH_REMATCH[1]}

	plans=${TATTY_PLANS_REPO:-}
	if [ -z "$plans" ]; then
		url=$(git -C "$here" remote get-url origin 2>/dev/null) ||
			die "can't tell who owns this repository; set TATTY_PLANS_REPO=<owner>/<name>"
		url=$(printf '%s\n' "$url" | sed 's#/*$##; s#/[^/]*$##; s#.*[/:]##')
		[ -n "$url" ] || die "can't tell who owns this repository; set TATTY_PLANS_REPO=<owner>/<name>"
		plans="$url/tatty-plans"
	fi

	local state merged_as head target same_repo author
	gh api "repos/$plans/pulls/$n" --jq '
		if (.state | IN("open", "closed")) and (.merged | type) == "boolean" and (.head.sha | type) == "string"
			and (.base.ref | type) == "string" and (.base.repo.id | type) == "number" and (.user.login | type) == "string"
			and ((.merged | not) or (.merge_commit_sha | type) == "string")
		then [(if .merged then "merged" else .state end), (.merge_commit_sha // "-"), .head.sha, .base.ref,
			(.head.repo.id == .base.repo.id), .user.login] | @tsv
		else error("not a pull request") end' >"$T/pull" 2>"$T/err" ||
		die "can't read pull request $n of $plans: $(cat "$T/err")"
	IFS=$'\t' read -r state merged_as head target same_repo author <"$T/pull" || die "can't read pull request $n of $plans"
	if [ "$state" = closed ]; then answer closed; fi

	read_reviews "$n"
	local login type review commit time asks=()
	while IFS=$'\t' read -r login type review commit time; do
		# An app that reviews is not a person who asks for something
		[ "$review" = CHANGES_REQUESTED ] && [ "$type" = User ] || continue
		can_write "$login"
		[ $writes = no ] || asks+=("$login")
	done <"$T/latest"
	[ ${#asks[@]} -eq 0 ] || answer changes "${asks[@]}"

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

settings="$rel/Settings.md"
if [ $cmd = setting ]; then
	if ! from_main "$settings" "$T/settings"; then echo off; exit 0; fi
	line=$(field "Second approval" "$T/settings")
	[[ $line =~ ^(on|off)\ ·\ changed\ by\ $LOGIN,\ $TIME$ ]] ||
		die "can't read the setting in $settings on main: ${line:-it has no line for the second approval}"
	echo "${BASH_REMATCH[1]}"
	exit 0
fi

# turn
[ $to = off ] || refuse "the skills can't ask for an approval yet"
branch=$(g symbolic-ref -q --short HEAD) || branch="no branch"
[ "$branch" = main ] || die "the plans checkout is on $branch; the setting is saved from main"
if [ ! -e "$top/$settings" ] && ! from_main "$settings" "$T/settings"; then
	echo "the second approval is off already for $rel, which never turned it on"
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
