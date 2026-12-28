#!/usr/bin/env bash
# upload.sh: puts pictures on GitHub, and prints the Markdown that shows them in a pull
# request. Everybody can see them, so only use made-up plans.
#
#   bash app/screens/upload.sh <picture.png>...
#
# It also pushes the branch. Run it in the place of the last push, with everything
# committed. The pictures get a commit of their own, which is taken off the branch
# again at once, so that they never get into main. GitHub still shows them.
set -euo pipefail

die() { echo "$1" >&2; exit 1; }

[ $# -gt 0 ] || die "Usage: bash app/screens/upload.sh <picture.png>..."
branch=$(git symbolic-ref --short HEAD)
[ "$branch" != main ] || die "This is main. The pictures belong to a pull request's branch."
[ -z "$(git status --porcelain)" ] || die "Commit your changes first."
repository=$(git remote get-url origin | sed -E 's#(\.git)?/?$##; s#.*[/:]([^/]+/[^/]+)$#\1#')

files=$(for picture in "$@"; do
	printf '100644 blob %s\t%s\n' "$(git hash-object -w --no-filters -- "$picture")" "$(basename "$picture")"
done)
tree=$(git mktree <<<"$files")
pictures=$(git commit-tree "$tree" -p HEAD -m "Pictures for the pull request [skip ci]")

# Refused if the branch on GitHub has commits that are missing here.
git push --quiet origin "$pictures:refs/heads/$branch"
git push --quiet --force-with-lease="$branch:$pictures" origin "HEAD:refs/heads/$branch" ||
	die "The branch on GitHub still has the commit with the pictures, $pictures. Take it off before the merge."

for picture in "$@"; do
	name=$(basename "$picture")
	width=600
	case $name in phone-*) width=300 ;; esac
	echo "<img src=\"https://raw.githubusercontent.com/$repository/$pictures/$name\" alt=\"${name%.png}\" width=\"$width\">"
done
