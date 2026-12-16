#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

# Every proof file must be part of the audited library.
find Russet -name '*.lean' | sed -e 's/\.lean$//' -e 's|/|.|g' -e 's/^/import /' |
  LC_ALL=C sort | diff -u - <(LC_ALL=C sort Russet.lean)

lake build
lake env lean -DwarningAsError=true Audit.lean
lake env lean -DwarningAsError=true --run Examples.lean |
  diff -u ../tests/integration/models.json -

cd ..
cargo test --locked -p russet --test integration models::
