#!/usr/bin/env bash
# Check the actual checkout, including when HEAD is an annotated release tag.
set -euo pipefail

sha=$(git rev-parse HEAD)
run=$(gh run list --workflow macos.yml --commit "$sha" --status success \
    --limit 1 --json url --jq '.[0].url // empty')
if [[ -z "$run" ]]; then
    echo "No successful macOS run for $sha." >&2
    echo "Run gh workflow run macos.yml --ref <branch-or-tag> at that commit, then check again." >&2
    exit 1
fi
echo "macOS passed for $sha: $run"
