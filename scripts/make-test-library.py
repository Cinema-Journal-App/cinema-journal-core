#!/usr/bin/env python3
"""生成长列表用的确定性快照，输出到标准输出。"""
import argparse
import json
import sys
from datetime import date, timedelta
from pathlib import Path

args = argparse.ArgumentParser()
args.add_argument("count", type=int, choices=(1000, 5000))
n = args.parse_args().count
sample = Path(__file__).resolve().parents[1] / "docs/p1/sample.json"
data = json.loads(sample.read_text())
examples = data["records"]
records = []
for i in range(n):
    value = examples[i % len(examples)].copy()
    day = date(2026, 12, 22) - timedelta(days=(i * 91) % 2849)
    value.update(id=f"bench-{i:04d}", date=day.strftime("%Y.%m.%d"), year=day.year,
                 title=f"{value['title']} {i // len(examples) + 1}", updatedAt=1700000000000 + i)
    records.append(value)
data["records"] = records
json.dump(data, sys.stdout, ensure_ascii=False, separators=(",", ":"))
