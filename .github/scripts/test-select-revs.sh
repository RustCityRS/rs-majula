#!/usr/bin/env bash
# Checks select-revs.sh against sample changed-file lists.
set -euo pipefail
cd "$(dirname "$0")"

ALL=225,244,245.2,254,274,289,291,530,592,647,742
fail=0

check() { # name, event, expected, files...
  local name=$1 event=$2 want=$3 got
  shift 3
  got=$(printf '%s\n' "$@" | ./select-revs.sh "$event" "$ALL")
  if [ "$got" = "$want" ]; then
    echo "ok   $name"
  else
    echo "FAIL $name"
    echo "  want $want"
    echo "  got  $got"
    fail=1
  fi
}

PR=pull_request
BASE='["530","647","742"]'

check "engine change only" $PR "$BASE" crates/rs-engine/src/player.rs Cargo.lock
check "592 client adds 592" $PR '["530","592","647","742"]' public/592/client.js
check "647 content" $PR "$BASE" content/647/scripts/foo.rs2
check "289 content adds 289" $PR '["289","530","647","742"]' content/289/scripts/foo.rs2
check "291 content adds 291" $PR '["291","530","647","742"]' content/291/pack/obj.pack
check "two revs plus engine" $PR '["225","289","530","647","742"]' content/225/a.txt content/289/b.txt crates/rs-engine/src/x.rs
check "245.2 content" $PR '["245.2","530","647","742"]' content/245.2/config/obj.pack
check "245.2 public client" $PR '["245.2","530","647","742"]' public/245.2/client.js
check "rev in file name" $PR '["274","530","647","742"]' crates/rs-pack/tests/thing_274.rs
check "rev as test fixture dir" $PR '["254","530","647","742"]' crates/rs-pack/tests/fixtures/254/0.dat
check "no false match on 1254" $PR "$BASE" crates/rs-engine/src/id_1254.rs
check "no false match on 2890" $PR "$BASE" crates/rs-engine/src/v2890.rs
check "no false match on 245.25" $PR "$BASE" docs/245.25.md
check "workflow change only" $PR "$BASE" .github/workflows/ci.yml
check "empty list runs all" $PR '["225","244","245.2","254","274","289","291","530","592","647","742"]'
check "push runs all" push '["225","244","245.2","254","274","289","291","530","592","647","742"]' content/647/a.txt
check "dispatch runs all" workflow_dispatch '["225","244","245.2","254","274","289","291","530","592","647","742"]' content/647/a.txt

exit $fail
