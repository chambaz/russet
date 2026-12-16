#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

if [[ $# -gt 1 || ( $# -eq 1 && $1 != --lean-only ) ]]; then
  echo "Usage: bash proofs/check.sh [--lean-only]" >&2
  exit 2
fi

# Every proof file must be part of the audited library.
find Russet -name '*.lean' | sed -e 's/\.lean$//' -e 's|/|.|g' -e 's/^/import /' |
  LC_ALL=C sort | diff -u - <(LC_ALL=C sort Russet.lean)

lake build
lake env lean -DwarningAsError=true Audit.lean
lake env lean -DwarningAsError=true --run Examples.lean |
  diff -u ../tests/fixtures/models.json -

if [[ $# -eq 0 ]]; then
  bash check-models.sh
fi
