#!/usr/bin/env bash
# Run the compatibility probe against two disposable checkouts.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"

export CHROMIUM_PATH="${CHROMIUM_PATH:-$(command -v chromium)}"
test -x "$CHROMIUM_PATH" || { echo 'Set CHROMIUM_PATH to Chromium.' >&2; exit 1; }
export CARGO_PROFILE_DEV_DEBUG=0 APP_URL=https://example.org/demo ASSET_URL=/demo
unset CARGO_TARGET_DIR
mkdir russet-spike-lib
curl -fsSL https://static.crates.io/crates/russet/russet-0.1.0-rc.4.crate -o rc4.crate
echo '81097c130f0c3eb5ec1eb6740839d18a16ed00329ec4b9719e7978fed703a915  rc4.crate' | sha256sum -c -
tar -xzf rc4.crate --strip-components=1 -C russet-spike-lib
git -C russet-spike-lib apply "$here/russet.patch"

git init -q russet-skeleton
git -C russet-skeleton fetch -q --depth=1 https://github.com/laravel/rust.git dba6abd42c380021c57457c77e37c9b1178c62de
git -C russet-skeleton checkout -q --detach FETCH_HEAD
git -C russet-skeleton apply "$here/skeleton.patch"
cp "$here/Cargo.lock" russet-skeleton/
cp "$here/browser.mjs" .
npm install --no-audit --no-fund --ignore-scripts --no-save playwright@1.66.0
cd russet-skeleton
npm ci --no-audit --no-fund
npm run types:check
npm run check
npm run build:ssr
cargo build --locked --quiet
python3 "$here/verify.py" "$work"
