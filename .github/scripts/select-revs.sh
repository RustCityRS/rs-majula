#!/usr/bin/env bash
# Picks the revisions the CI build-test matrix runs, as a JSON array on stdout.
#
#   select-revs.sh <event> <revs>      changed file paths, one per line, on stdin
#
#   <event>  GitHub event name. Only "pull_request" is trimmed; every other event
#            (push to main, workflow_dispatch) runs all revisions.
#   <revs>   the supported revisions from rs-ver, comma separated, e.g. 225,244,245.2
#
# On a pull request the matrix is the always-on revisions below plus every revision
# whose own files the PR touches. A file belongs to a revision when the revision
# appears in its path as its own token (content/289/..., public/245.2/...,
# crates/rs-pack/tests/config_sections_647.rs, tests/fixtures/647/...). The rule errs on the
# side of running more: an empty or missing file list runs everything, and main runs
# every revision after the merge, so nothing is left untested.
set -euo pipefail

event=${1:?usage: select-revs.sh <event> <revs>}
revs_csv=${2:?usage: select-revs.sh <event> <revs>}

ALWAYS=(647 742 530)

IFS=',' read -r -a all <<<"$revs_csv"
files=$(cat)

json() {
  local out="" r
  for r in "$@"; do out+="${out:+,}\"$r\""; done
  printf '[%s]\n' "$out"
}

if [ "$event" != pull_request ] || [ -z "$files" ]; then
  json "${all[@]}"
  exit 0
fi

selected=()
for rev in "${all[@]}"; do
  keep=0
  for a in "${ALWAYS[@]}"; do [ "$rev" = "$a" ] && keep=1; done
  if [ "$keep" = 0 ]; then
    # 245.2 may also be written 245_2 or 245-2 in a file name.
    pat=${rev//./[._-]}
    if grep -Eq "(^|[^0-9.])${pat}([^0-9]|\$)" <<<"$files"; then keep=1; fi
  fi
  [ "$keep" = 1 ] && selected+=("$rev")
done

json "${selected[@]}"
