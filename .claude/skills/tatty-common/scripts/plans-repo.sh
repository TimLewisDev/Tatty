#!/usr/bin/env bash
# plans-repo.sh: find the plans repository of the product that this thread works
# on, among the repositories that are checked out here.
set -euo pipefail
export LC_ALL=C

usage() {
	cat >&2 <<'EOF'
usage: plans-repo.sh
       plans-repo.sh "<folder>"

Prints one line: <owner>/<name><TAB><path of the checkout>.

Without a folder, it prints the one repository here whose name ends in -plans, in
capitals or not. It looks at the checkout that holds the current folder, the
folders directly in the current folder, those beside the current checkout, and
those beside the checkout that this script is in. The same repository checked out
twice counts once.

With a folder, it prints the repository of the checkout that holds the folder,
whatever its name is.

A repository's name is read from the address of its origin: https://, http://,
ssh:// or git@<host>:. A path on this disk is no address.

TATTY_PLANS_REPO=<owner>/<name> names the plans repository instead. The path is then
that of a checkout of it, or "-". A folder in a checkout of another repository is an
error.

Exit: 0 printed
      1 there is more than one plans repository; all are named
      2 there is none, the folder has none, or a usage error
EOF
	exit 2
}

die() { echo "plans-repo.sh: $*" >&2; exit 2; }

[ $# -le 1 ] || usage
case "${1-.}" in -h | --help | "") usage ;; esac

# repo_of <checkout>: its <owner>/<name>. Fails if its origin has no address
repo_of() {
	local url
	url=$(git -C "$1" remote get-url origin 2>/dev/null) || return 1
	[[ $url =~ ^((https?|ssh)://[^/]+/|git@[^/:]+:)(.*)$ ]] || return 1
	url=${BASH_REMATCH[3]}
	while [ "${url%/}" != "$url" ]; do url=${url%/}; done
	[[ /${url%.git} =~ /([^/]+/[^/]+)$ ]] || return 1
	printf '%s\n' "${BASH_REMATCH[1]}"
}
top_of() { git -C "$1" rev-parse --show-toplevel 2>/dev/null; }

want=${TATTY_PLANS_REPO:-}

if [ $# -eq 1 ]; then
	[ -d "$1" ] || die "no such folder: $1"
	top=$(top_of "$1") || die "not in a Git checkout: $1"
	repo=$(repo_of "$top") || repo=
	if [ -n "$want" ]; then
		[ -z "$repo" ] || [ "${repo,,}" = "${want,,}" ] ||
			die "TATTY_PLANS_REPO says $want, but $top is a checkout of $repo"
		repo=$want
	fi
	[ -n "$repo" ] || die "can't tell which repository $top is a checkout of: its origin is not an address"
	printf '%s\t%s\n' "$repo" "$top"
	exit 0
fi

names=() paths=()
# look_at <checkout>: remember it if it is a plans repository, or the one asked for
look_at() {
	local repo n
	repo=$(repo_of "$1") || return 0
	if [ -n "$want" ]; then [ "${repo,,}" = "${want,,}" ] || return 0
	else [[ ${repo,,} == *-plans ]] || return 0; fi
	for n in ${names[@]+"${names[@]}"}; do [ "${n,,}" != "${repo,,}" ] || return 0; done
	names+=("$repo") paths+=("$1")
}
# look_in <folder>: look at each checkout directly in it
look_in() {
	local d
	for d in "${1%/}"/*/; do [ ! -e "$d.git" ] || look_at "${d%/}"; done
}

if top=$(top_of .); then look_at "$top"; fi
look_in "$PWD"
[ -z "$top" ] || look_in "$(dirname "$top")"
if own=$(top_of "$(dirname "$0")"); then look_in "$(dirname "$own")"; fi

if [ -n "$want" ]; then
	printf '%s\t%s\n' "$want" "${paths[0]:--}"
elif [ ${#names[@]} -eq 1 ]; then
	printf '%s\t%s\n' "${names[0]}" "${paths[0]}"
elif [ ${#names[@]} -eq 0 ]; then
	die "there is no plans repository in this Claude project. Its name has to end in -plans; add it to the project's repositories"
else
	all=$(printf '%s\n' "${names[@]}" | sort | awk '{ printf "%s%s", (NR > 1 ? ", " : ""), $0 }')
	echo "plans-repo.sh: there is more than one plans repository: $all. Keep one in this Claude project" >&2
	exit 1
fi
