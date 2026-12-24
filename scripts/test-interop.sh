#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
ios=${IOS_REPO:-../cinema-journal-swiftui}
web=${WEB_REPO:-../movie-tracker}
ios_rev=6d2dc9a
web_rev=de86547
work="$PWD/target/interop"
mkdir -p "$work/ios" "$work/web"
EXCHANGE_DIR=$(mktemp -d "$work/exchange.XXXXXX")
export EXCHANGE_DIR
git -C "$ios" archive "$ios_rev" Package.swift Sources Tests | tar -x -C "$work/ios"
git -C "$web" archive "$web_rev" package.json package-lock.json src vitest.config.ts tsconfig.json tsconfig.app.json tsconfig.node.json davProxy.js | tar -x -C "$work/web"
tests="$work/ios/Tests/MovieTrackerCoreTests"
cat scripts/interop/Exchange.swift >> "$tests/RecordTransferTests.swift"
cp scripts/interop/Capture.swift scripts/interop/DeviceTests.swift "$tests/"
cp fixtures/device_exchange/* "$EXCHANGE_DIR/"
python3 scripts/interop/capture.py "$tests" "$work/web"
cp scripts/interop/exchange.test.ts scripts/interop/device.test.ts "$work/web/src/lib/"
if [[ ! -x "$work/web/node_modules/.bin/vitest" ]]; then
  if [[ -x "$web/node_modules/.bin/vitest" ]] && git -C "$web" diff --quiet "$web_rev" -- package-lock.json; then
    cp -cR "$web/node_modules" "$work/web/" || cp -R "$web/node_modules" "$work/web/"
  else
    (cd "$work/web" && npm ci --no-audit --no-fund)
  fi
fi
cargo run --locked -p yingjian-core --example exchange -- write
if [[ "${1:-}" == --devices ]]; then
  (cd "$work/ios" && swift test --filter crossPlatformExchange)
else
  # 让 Vision 的识票和条码用例分开加载本机模型。
  (cd "$work/ios" && swift test --no-parallel)
fi
(cd "$work/web" && NODE_OPTIONS="${NODE_OPTIONS:-} --localstorage-file=../${EXCHANGE_DIR##*/}/web-storage" npm test)
cargo run --locked -p yingjian-core --example exchange -- check
echo "互通样本目录 $EXCHANGE_DIR"
if [[ "${1:-}" == --refresh ]]; then
  python3 scripts/interop/fixtures.py
fi
