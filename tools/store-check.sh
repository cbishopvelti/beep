#!/usr/bin/env bash
# Checks Beep Test the way the official Bangle.js app store (espruino/BangleApps)
# checks a pull request: its bin/sanitycheck.js over every app, plus its
# ESLint rules (no warnings allowed) over apps/beeptest.
#
#   sh tools/store-check.sh [bangleapps dir]
#
# Uses (or makes) a BangleApps clone, default $BANGLE_DIR/BangleApps-store
# (BANGLE_DIR defaults to /opt/bangle, as for the tests), and copies the
# app's files into its apps/beeptest with tools/app-files.js. Needs git and
# Node 18+; it runs `npm ci` in the clone for ESLint.
set -eu

REPO_DIR=$(cd "$(dirname "$0")/.." && pwd)
DIR=${1:-${BANGLE_DIR:-/opt/bangle}/BangleApps-store}
UPSTREAM=${BANGLEAPPS_URL:-https://github.com/espruino/BangleApps.git}

if [ ! -d "$DIR/.git" ]; then
  git clone -q --depth 1 --filter=blob:none "$UPSTREAM" "$DIR"
  git -C "$DIR" submodule update -q --init --depth 1
fi
cd "$DIR"
[ -d node_modules ] || npm ci --silent --no-audit --no-fund

rm -rf apps/beeptest
node "$REPO_DIR/tools/app-files.js" apps/beeptest "$REPO_DIR"

status=0
out=$(node bin/sanitycheck.js 2>&1) || true
echo "$out" | tail -3
# BangleApps' ChangeLog check reads two-number versions only (/\d+\.\d+:/),
# so it reads "0.0.6:" as 0.6 and says the version and ChangeLog don't agree.
# That one line is known, as upstream's own known errors are, while the
# ChangeLog's last version really is metadata.json's (checked here instead).
V=$(node -p 'require(process.argv[1]).version' "$REPO_DIR/metadata.json")
LAST=$(grep -o '^[0-9.]*:' "$REPO_DIR/ChangeLog" | tail -n 1 | tr -d :)
KNOWN="App beeptest app version ($V) and ChangeLog (${V#*.}) don't agree"
if [ "$LAST" != "$V" ]; then
  echo "ChangeLog's last version is $LAST, metadata.json's is $V"; status=1
fi
# It fails on any error it doesn't know (and on warnings in CI); ours aside,
# so does this. It must also have finished.
echo "$out" | grep -q '^[0-9]* errors, [0-9]* warnings$' || status=1
if echo "$out" | grep '^::error' | grep -qvF "::$KNOWN"; then status=1; fi
if echo "$out" | grep -q '^Running in CI, raising an error from warnings'; then status=1; fi
# Other apps' known problems are upstream's; any line naming Beep Test is ours.
if echo "$out" | grep -i beeptest | grep -vF "::$KNOWN"; then status=1; fi
npx eslint --max-warnings 0 apps/beeptest || status=1

if [ "$status" = 0 ]; then echo "store check passed"; else echo "store check FAILED"; fi
exit $status
