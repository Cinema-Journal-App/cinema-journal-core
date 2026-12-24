#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source_dir="${1:-../cinema-journal-swiftui}"
revision=${IOS_REV:-6d2dc9a}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git -C "$source_dir" archive "$revision" YingJian/Design YingJian/Assets.xcassets/{Logos,AppIcon.appiconset} | tar -x -C "$tmp"
python3 - "$tmp/YingJian" <<'PY'
from pathlib import Path
from shutil import copyfile
import json, re, sys

root = Path(sys.argv[1])
design = root / "Design"
theme = (design / "Theme.swift").read_text()

def number(file, pattern):
    return float(re.search(pattern, (design / (file + ".swift")).read_text()).group(1))

colors = re.findall(r"static let (\w+) = Color\(light: 0x(\w+), dark: 0x(\w+)\)", theme)
tokens = {
    "light": {name: "#" + light for name, light, _ in colors},
    "dark": {name: "#" + dark for name, _, dark in colors},
    "amber": "#" + re.search(r"amber = Color\(hex: 0x(\w+)\)", theme).group(1),
    "hairlineOpacity": number("Theme", r"hairline = .*opacity\(([\d.]+)"),
    "typography": {
        name: {"design": style, "weight": weight}
        for name, weight, style in re.findall(r"func (\w+)\(_ size: CGFloat, weight: Font.Weight = \.(\w+)\).*?design: \.(\w+)", theme, re.S)
    },
    "fontSizes": {
        "eyebrow": number("Theme", r"system\(size: ([\d.]+)"),
        "filterChip": number("Badges", r"system\(size: ([\d.]+)"),
        "ticketTitle": number("TicketCard", r"Text\(record.title\)\s*.font\(.system\(size: ([\d.]+)"),
        "ticketField": number("Ticket", r"mono \? Typeface.mono\(([\d.]+)"),
    },
    "radii": {
        "card": number("Badges", r"var radius: CGFloat = ([\d.]+)"),
        "ticket": number("Ticket", r"var cornerRadius: CGFloat = ([\d.]+)"),
        "sideTicket": number("TicketCard", r"var cornerRadius: CGFloat = ([\d.]+)"),
    },
}
tokens["typography"]["eyebrow"] = {
    "weight": re.search(r"system\(size: [\d.]+, weight: \.(\w+)", theme).group(1),
    "tracking": number("Theme", r"tracking\(([\d.]+)"),
}
catalog = root / "Assets.xcassets"
logos = [f for f in (catalog / "Logos").glob("*.imageset/*") if f.suffix in (".png", ".svg")]
for prefix, count in [("chain-", 31), ("format-", 18)]:
    if sum(f.name.startswith(prefix) for f in logos) != count:
        raise SystemExit(f"Expected {count} {prefix} assets")
for folder, files in [("logos", logos), ("icon", (catalog / "AppIcon.appiconset").glob("AppIcon*.png"))]:
    dest = Path("assets") / folder
    dest.mkdir(parents=True, exist_ok=True)
    for path in files:
        copyfile(path, dest / path.name)
Path("assets/tokens.json").write_text(json.dumps(tokens, indent=2, ensure_ascii=False) + "\n")
PY
