"""提取 Natural Earth 的无国界陆地、水系和城市中心点。需要 pyshp、shapely。"""
import json
import math
import sys
import urllib.request
from pathlib import Path

import shapefile
from shapely.geometry import shape

root = Path(__file__).resolve().parents[1]
cache = Path(sys.argv[1]) if len(sys.argv) > 1 else root / 'target/natural-earth'
cache.mkdir(exist_ok=True, parents=True)


def source(dataset):
    folder = '10m_cultural' if dataset.startswith('10m') else '50m_physical'
    archive = cache / (dataset + '.zip')
    if not archive.is_file():
        urllib.request.urlretrieve(
            f'https://naturalearth.s3.amazonaws.com/5.1.1/{folder}/ne_{dataset}.zip', archive)
    return shapefile.Reader(str(archive))


def write(file, data):
    file.parent.mkdir(exist_ok=True, parents=True)
    file.write_text(json.dumps(data, separators=(',', ':'), ensure_ascii=False) + '\n')


# 同名城市不根据人口猜测所在地区。无唯一结果时由原生地点服务继续查找。
cities = {}
for row in source('10m_populated_places').iterRecords():
    point = [round(row['LATITUDE'], 5), round(row['LONGITUDE'], 5)]
    for key in ('NAME_ZH', 'NAME_EN', 'NAME', 'NAMEASCII'):
        name = (row[key] or '').lower().replace(' ', '')
        if name and cities.setdefault(name, point) != point:
            cities[name] = None
write(root / 'crates/yingjian-core/data/cities.json', {k: v for k, v in sorted(cities.items()) if v})


def project(lon, lat):
    # Web Mercator，整数单位便于两个客户端直接拼接 Path。
    y = math.asinh(math.tan(math.radians(max(-85.051129, min(85.051129, lat))))) / math.pi
    return round((lon + 180) / 360 * 65536), round((1 - y) * 32768)


def paths(dataset):
    lines = []
    for item in source(dataset).iterShapes():
        if item.shapeType == shapefile.NULL:
            continue
        geom = shape(item.__geo_interface__).simplify(0.019)
        for part in getattr(geom, 'geoms', [geom]):
            if part.geom_type == 'Polygon':
                if part.area < 0.001:
                    continue
                part = part.exterior
            points = [v for x, y in part.coords for v in project(x, y)]
            if len(points) >= 4:
                lines.append(points)
    return lines


write(root / 'assets/maps/earth.json', {
    'land': paths('50m_land'), 'lakes': paths('50m_lakes'),
    'rivers': paths('50m_rivers_lake_centerlines')
})
