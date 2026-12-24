#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
export CARGO_TARGET_DIR="$root/target"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
if [[ -z "${ANDROID_NDK_HOME:-}" && -d "$ANDROID_HOME/ndk/28.2.13676358" ]]; then
  export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/28.2.13676358"
fi
export PATH="$root/target/tools/bin:$PATH"
if ! command -v cargo-ndk >/dev/null; then
  cargo install --locked --root "$root/target/tools" cargo-ndk --version 4.1.2
fi
for target in aarch64-linux-android x86_64-linux-android; do
  rustup target list --installed | grep -Fxq "$target" || rustup target add "$target"
done
output="$root/dist/android"
mkdir -p "$output/kotlin"
cargo build --locked --release --lib -p yingjian-uniffi
cargo run --locked -p yingjian-uniffi --features bindgen --bin uniffi-bindgen -- \
  generate --language kotlin --no-format --out-dir "$output/kotlin" \
  "$CARGO_TARGET_DIR/release/libyingjian_uniffi.dylib"
sed -i '' '1,3{ /^\/\//d; /^$/d; }' "$output/kotlin/app/yingjian/core/yingjian_uniffi.kt"
cargo ndk -t arm64-v8a -t x86_64 --platform 24 -o "$output/jniLibs" \
  build --locked --release --lib -p yingjian-uniffi
(cd demos/android && ./gradlew --console=plain run :bindings:assembleRelease :device:assembleDebug)
cp demos/android/bindings/build/outputs/aar/bindings-release.aar "$output/yingjian-core.aar"
cp demos/android/device/build/outputs/apk/debug/device-debug.apk "$output/yingjian-smoke.apk"
if [[ ${1:-} == --device ]]; then
  ANDROID_HOME="${ANDROID_EMULATOR_SDK:-$ANDROID_HOME}" python3 -u scripts/android-smoke.py "$output/yingjian-smoke.apk"
fi
