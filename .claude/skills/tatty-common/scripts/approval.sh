#!/usr/bin/env bash
# approval.sh: the second approval of a plan. Keeps a project's setting for it.
set -euo pipefail
export LC_ALL=C

usage() {
	cat >&2 <<'EOT'
usage: approval.sh setting "<project folder>"
       approval.sh turn on|off "<project folder>"

The folder is <project>/ in a checkout of the plans repository.

setting  prints on or off, as the setting is on main. A project that has none is
         off. A setting that can't be read is an error, never off.
turn     writes the setting to <project>/Settings.md, with who changed it and
         when, and saves it with save-plan.sh. The checkout has to be on main.
         Turning it on is refused for now, because the skills can't ask for an
         approval yet.

The setting is this line of the file:
"- **Second approval:** on · changed by <login>, <YYYY-MM-DDTHH:MM:SSZ>".

Exit: 0 done, 1 refused, 2 usage or environment error
EOT
	exit 2
}

die() { echo "approval.sh: $*" >&2; exit 2; }
refuse() { echo "approval.sh: $*" >&2; exit 1; }

here=$(cd "$(dirname "$0")" && pwd)
to=
case "${1:-}" in
	setting) [ $# -eq 2 ] || usage ;;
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
case "$rel" in
	.git | .git/* | "" | */*) die "not a <project> folder: ${rel:-the top of the checkout}" ;;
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
