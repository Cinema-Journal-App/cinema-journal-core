#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
studio="${DEVECO_CLI_STUDIO_PATH:-/Applications/DevEco-Studio.app}/Contents"
export OHOS_NDK_HOME="${OHOS_NDK_HOME:-$studio/sdk/default/openharmony}"
export PATH="$root/target/tools/bin:$OHOS_NDK_HOME/toolchains:$studio/tools/ohpm/bin:$studio/tools/node/bin:$PATH"
if ! command -v ohrs >/dev/null; then
  cargo install --locked --root "$root/target/tools" ohrs --version 1.5.0
fi
for target in aarch64-unknown-linux-ohos x86_64-unknown-linux-ohos; do
  rustup target list --installed | grep -Fxq "$target" || rustup target add "$target"
done
out="$root/dist/harmony"
mkdir -p "$out/libs"
ohrs build --release --dist=dist/harmony/libs -a arm64 -a x86_64 -p yingjian-ohos -- --locked
mv "$out/libs/index.d.ts" "$out/index.d.ts"
sed -i '' '1{ /OHOS-RS/d; }' "$out/index.d.ts"
chmod 644 "$out/index.d.ts"
cp demos/harmony/oh-package.json5 "$out/"

project="$root/target/harmony-smoke"
if [[ ! -f "$project/build-profile.json5" ]]; then
  devecocli create --app-name YingjianSmoke --bundle-name app.yingjian.core.smoke \
    --project-path "$project" --api-level 23
fi
entry="$project/entry"
types="$entry/src/main/cpp/types/libyingjian_ohos"
mkdir -p "$entry/libs" "$types"
cp -R "$out/libs/"{arm64-v8a,x86_64} "$entry/libs/"
cp "$out"/{index.d.ts,oh-package.json5} "$types/"
cp demos/harmony/entry-package.json5 "$entry/oh-package.json5"
cp demos/harmony/module.json5 "$entry/src/main/"
cp demos/harmony/{RemoteTransport,Smoke}.ets "$entry/src/main/ets/"
cp demos/harmony/EntryAbility.ets "$entry/src/main/ets/entryability/"
(cd "$project" && ohpm install && devecocli build)
cp "$entry/build/default/outputs/default/entry-default-unsigned.hap" "$out/yingjian-smoke.hap"
if [[ ${1:-} != --build-only ]]; then
  python3 -u scripts/harmony-smoke.py "$out/yingjian-smoke.hap"
fi
