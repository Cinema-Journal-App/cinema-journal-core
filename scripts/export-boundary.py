"""从 Natural Earth 的 CHN 地块提取坐标转换范围。需要 pyshp、shapely。"""
import json
from pathlib import Path
import sys

import shapefile
from shapely import box, union_all
from shapely.geometry import shape

# https://naturalearth.s3.amazonaws.com/5.1.1/10m_cultural/ne_10m_admin_0_countries.zip
region = box(73, 15, 135, 54)
neighbors = []
for item in shapefile.Reader(sys.argv[1]).iterShapeRecords():
    if not region.intersects(box(*item.shape.bbox)):
        continue
    land = shape(item.shape.__geo_interface__).intersection(region)
    if item.record["ADM0_A3"] == "CHN":
        mainland = land
    else:
        neighbors.append(land)

# 1:10m 海岸线在沿海城区有简化。给海侧留出一次 GCJ 偏移，保留陆界并剔除港澳台。
area = mainland.buffer(0.008).difference(union_all(neighbors)).simplify(0.0001)
rings = []
for polygon in area.geoms:
    for ring in [polygon.exterior, *polygon.interiors]:
        points = [[round(x, 5), round(y, 5)] for x, y in ring.coords]
        rings.append(json.dumps(points, separators=(",", ":")))
out = Path(__file__).resolve().parents[1] / "crates/yingjian-core/data/mainland.json"
out.write_text("[\n" + ",\n".join(rings) + "\n]\n")
