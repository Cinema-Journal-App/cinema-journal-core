#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
ios=${IOS_REPO:-../cinema-journal-swiftui}
rev=8f732e6
work="$PWD/target/library-reference"
mkdir -p "$work/src"
git -C "$ios" archive "$rev" Sources YingJian/Store/{Library,CleanupReport}.swift \
  YingJian/Design/RecordFormatting.swift | tar -xf - -C "$work"
cp "$work"/YingJian/Store/*.swift "$work/src/"
# 固定本地日历日，去掉依赖应用主题的颜色属性。
sed -e '/var brandColor: Color/d' -e 's/calendar.startOfDay(for: .now)/calendar.startOfDay(for: day)/' \
  "$work/YingJian/Design/RecordFormatting.swift" > "$work/src/RecordFormatting.swift"
cp scripts/interop/LibraryFixture.swift "$work/src/main.swift"
cat > "$work/Package.swift" <<'PACKAGE'
// swift-tools-version:5.9
import PackageDescription

let package = Package(name: "Reference", platforms: [.macOS(.v14)], targets: [
    .target(name: "MovieTrackerCore"),
    .executableTarget(name: "Reference", dependencies: ["MovieTrackerCore"], path: "src")
])
PACKAGE
TZ=Asia/Shanghai swift run --package-path "$work" Reference "$PWD/docs/p1/sample.json" "$rev" > "$work/library.json"
python3 - "$work/library.json" <<'PY'
import json, sys
from pathlib import Path

data = json.loads(Path(sys.argv[1]).read_text())
Path("fixtures/library_ios.json").write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n")
PY
