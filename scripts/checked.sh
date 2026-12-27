#!/bin/bash
# Which state of the code has passed its checks? Nothing is published, packaged or installed without this (scripts/hooks/pre-push,
# and the scripts that build and install). A state is the tree of a commit, so a single changed letter makes it another one;
# only what is not part of the checked programs may differ: documentation, and for Windows and macOS also the GTK and Qt versions
# and the scripts that check them.
#   tree=$(scripts/checked.sh begin)               before the checks: the state that is there now, with nothing left to commit
#   scripts/checked.sh record <what> <tree>        after they have passed: linux, windows or mac
#   scripts/checked.sh need <what>... [-- commit]  fails when one of them is missing (HEAD)
#   scripts/checked.sh same <what> <tree> <tree>   the programs for that system are the same in both
set -u -o pipefail
cd "$(dirname "$0")/.." || exit 1
D=$(git rev-parse --git-common-dir)/checked
same() { # what, two trees
    local out=(':(exclude,glob)**/*.md')
    case $1 in windows | mac)
        out+=(':(exclude)crates/shellship-app' ':(exclude)crates/shellship-qt' ':(exclude)scripts/reference' ':(exclude)scripts/security/reviewed.txt')
        for f in check checked security-check test-integration press-everything password-question reference; do out+=(":(exclude)scripts/$f.sh"); done ;;
    esac
    # What only the other one of the two compiles.
    local own=crates/shellship-desktop/src/system
    [ "$1" != windows ] || out+=(':(exclude)crates/shellship-desktop/examples/on-the-mac.rs' ":(exclude)$own/macos.rs" ":(exclude)$own/mac_window.rs" ":(exclude)$own/mac_drag.rs")
    [ "$1" != mac ] || out+=(":(exclude)$own/windows.rs" ":(exclude)$own/windows_drag.rs")
    git diff --quiet "$2" "$3" -- . "${out[@]}"
}
case ${1:-} in
same) same "$2" "$3" "$4" ;;
begin)
    [ -z "$(git status --porcelain)" ] || { echo "there are changes that are not in a commit" >&2; exit 1; }
    git rev-parse 'HEAD^{tree}' ;;
record)
    case $2 in linux | windows | mac) ;; *) echo "linux, windows or mac?" >&2; exit 1 ;; esac
    git cat-file -e "$3^{tree}" || exit 1
    mkdir -p "$D" && echo "$2 $(date -u +%FT%TZ)" >> "$D/$3" && echo "checked: $2, ${3:0:12}" ;;
need)
    shift; what=(); commit=HEAD
    while [ $# -gt 0 ]; do if [ "$1" = -- ]; then commit=$2; break; fi; what+=("$1"); shift; done
    now=$(git rev-parse "$commit^{tree}") || exit 1; failed=0
    for w in "${what[@]}"; do
        found=
        for f in "$D"/*; do
            [ -e "$f" ] && grep -q "^$w " "$f" || continue
            t=${f##*/}
            if git cat-file -e "$t" 2> /dev/null && same "$w" "$t" "$now"; then found=1; break; fi
        done
        [ -n "$found" ] || { echo "$commit has not passed the checks for $w" >&2; failed=1; }
    done
    exit $failed ;;
*) sed -n '2,10p' "$0"; exit 1 ;;
esac
