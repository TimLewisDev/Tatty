#!/usr/bin/env bash
# save-plan.sh: commit one feature's folder and push it to main of the plans
# repository it is checked out from.
set -eu

usage() {
	cat >&2 <<'EOF'
usage: save-plan.sh "<feature folder>" "<message>"

The folder is <project>/<feature>/ in a checkout of the plans repository that
is on main. It holds "<feature> - Tech Plan.md", whose Status line must start
with Draft or Signed off.

Commits only that folder and pushes the commit to main. Other changed files
stay as they are. If another thread saved first, the commit is moved on top of
theirs and pushed again, up to three times. Never forces a push.

Exit: 0 saved, or nothing to save
      1 the plan's status is wrong, the save conflicts with another one, or
        commits from elsewhere are waiting to be pushed
      2 usage or environment error, including a push that keeps failing
EOF
	exit 2
}

die() { echo "save-plan.sh: $*" >&2; exit 2; }
refuse() { echo "save-plan.sh: $*" >&2; exit 1; }

case "${1:-}" in -h | --help) usage ;; esac
[ $# -eq 2 ] && [ -n "$1" ] && [ -n "$2" ] || usage
[ -d "$1" ] || die "no such folder: $1"
msg=$2

top=$(git -C "$1" rev-parse --show-toplevel 2>/dev/null) || die "not in a Git checkout: $1"
rel=$(git -C "$1" rev-parse --show-prefix)
rel=${rel%/}
case "$rel" in
	*/*/* | .git/*) die "not a <project>/<feature> folder: $rel" ;;
	*/*) ;;
	*) die "not a <project>/<feature> folder: ${rel:-the top of the checkout}" ;;
esac
# Folder names are taken literally, so a * or [ in one matches only itself.
g() { git --literal-pathspecs -C "$top" "$@"; }

branch=$(g symbolic-ref -q --short HEAD) || branch="no branch"
[ "$branch" = main ] || die "the plans checkout is on $branch; plans are saved from main"

plan="$top/$rel/${rel#*/} - Tech Plan.md"
[ -f "$plan" ] || refuse "no plan to save: $plan"
status=$(tr -d '\r' <"$plan" | awk '
	/^- \*\*Status:\*\*/ && !found { sub(/^- \*\*Status:\*\*[ \t]*/, ""); print; found = 1 }')
printf '%s\n' "$status" | grep -qE '^(Draft|Signed off)([^[:alnum:]]|$)' ||
	refuse "the plan's Status must start with Draft or Signed off, but is: ${status:-missing}"

fetch() { g fetch -q origin '+refs/heads/main:refs/remotes/origin/main'; }
g rev-parse -q --verify origin/main >/dev/null || fetch || die "can't read main from origin"

# A save that never reached GitHub is still a commit here. Send it along, but
# never send anyone else's commits.
stray=$(g -c core.quotePath=false log --format= --name-only origin/main..HEAD |
	REL="$rel/" awk 'NF && index($0, ENVIRON["REL"]) != 1' | sort -u)
[ -z "$stray" ] || refuse "main has commits that are not on GitHub and change files outside $rel. Save or remove those first:
$stray"

g add -A -- "$rel" || die "can't stage $rel"
if ! g diff --cached --quiet HEAD -- "$rel"; then
	g commit -q -m "$msg" -- "$rel" || die "the commit failed"
elif [ -z "$(g rev-list origin/main..HEAD)" ]; then
	echo "nothing to save: $rel has not changed"
	exit 0
fi

# The commit is moved in a temporary worktree, because a rebase in the checkout
# would refuse to run, or disturb, other changed files there.
T=$(mktemp -d)
cleanup() {
	g worktree remove --force "$T/w" >/dev/null 2>&1 || true
	rm -rf "$T"
}
trap cleanup EXIT
w() { git -C "$T/w" "$@"; }
new=$(g rev-parse HEAD)
retries=0
until g push -q origin "$new:refs/heads/main" 2>"$T/err"; do
	if [ $retries -eq 3 ]; then
		cat "$T/err" >&2
		die "the push failed $((retries + 1)) times. The plan is committed here but is not on GitHub; run the same command again"
	fi
	retries=$((retries + 1))
	fetch || die "can't reach origin. The plan is committed here but is not on GitHub; run the same command again"
	[ -d "$T/w" ] || g worktree add -q --detach "$T/w" "$new" || die "can't create a temporary worktree"
	if ! w rebase -q origin/main >"$T/rebase" 2>&1; then
		files=$(w -c core.quotePath=false diff --name-only --diff-filter=U)
		w rebase --abort >/dev/null 2>&1 || true
		[ -n "$files" ] || { cat "$T/rebase" >&2; die "can't move the commit on top of origin/main"; }
		refuse "another save changed the same lines. The plan is committed here but is not on GitHub.
Run git rebase origin/main, settle these files, and save again:
$files"
	fi
	new=$(w rev-parse HEAD)
done

# Bring the checkout to what was pushed, without touching changed files.
if [ "$new" != "$(g rev-parse HEAD)" ] && ! g reset -q --keep "$new" 2>/dev/null; then
	echo "note: this checkout is behind GitHub, because the other save changed files that also have changes here"
fi
echo "saved $rel to main as $(g rev-parse --short "$new")"
