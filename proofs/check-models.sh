#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

# Cargo rejects a missing test target, but accepts an empty or fully ignored one.
cargo test --locked -p russet --test models "$@" |
  awk '
    { print }
    /^test result: ok\. [1-9][0-9]* passed;/ { passed = 1 }
    END {
      if (!passed) {
        print "Expected a successful, nonempty Rust model test suite." > "/dev/stderr"
        exit 1
      }
    }
  '
