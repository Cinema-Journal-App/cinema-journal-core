from pathlib import Path
import json, os, re

root = Path(os.environ["EXCHANGE_DIR"])

def read(name):
    return json.loads((root / name).read_text())

def write(name, value):
    (Path("fixtures") / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")

sources = ["ios", "web"]
write("library_coordinates.json", {
    "web": read("web.coordinates.json")[0]["cinemaCorrections"],
    "ios": read("ios.coordinates.json")[1]["cinemaCorrections"],
})
write("crypto_envelopes.json", [
    dict(source=s, passphrase="口令-test 🎬", plaintext=(root / (s + ".json")).read_text(),
         envelope=read(s + ".snapshot.json.enc"))
    for s in sources
])
write("backup_transfer_cases.json", {
    "ios": read("ios.backup.json"), "web": read("web.backup.json"),
    "records": read("ios.records.json"), "csv": (root / "ios.csv").read_text(),
    "localSnapshot": read("snapshot.json"), "preferences": read("web.preferences.json"),
})
write("sync_merge_cases.json", [
    dict(source=s, **case) for s in sources for case in read(s + ".merge.json")
])

tests = root.parent / "ios/Tests/MovieTrackerCoreTests"


def group(name):
    paths = sorted(root.glob(name + "-*.json"), key=lambda p: int(p.stem.split("-")[-1]))
    entries = []
    for path in paths:
        item = read(path.name)
        for i, row in enumerate(item.get("records", [])):
            if re.fullmatch("[A-F0-9-]{36}", row["id"]):
                row["id"] = str(i + 1)
        entries.append(item)
    return entries


def one(name):
    result, = group(name)
    return result


def cases(test, pattern):
    source = (tests / (test + "Tests.swift")).read_text()
    return re.findall(pattern, source)


nutstore = one("nutstore")
for field in ["newer", "uploaded"]:
    nutstore[field] = json.loads(nutstore[field], object_pairs_hook=lambda pairs: dict(sorted(pairs)))
write("webdav_cases.json", {
    "ios": nutstore, "web": group("davRetry"), "readOnly": read("davRejected.json")
})

rules = {name: group(name) for name in ["film","hall","chain","logos","stats","filter"]}
rules.update({name: one(name) for name in ["titles","mergeCinema","viewingCities","matches"]})
rules["sample"] = one("filterSample")["records"]
rules["web"] = read("web.stats.json")
rules["map"] = read("web.cities.json")
rules["featured"] = group("featured")
rules["dates"] = cases("RecordRules", r'normalizeDate\("([^"]*)"\) == "([^"]*)"')
rules["categories"] = cases("Format", r'formatCategory\(format: "([^"]*)", special: (?:"([^"]*)"|nil)\) == "([^"]+)"')
rules["tickets"] = {s: int(n.replace("_","")) for s,n in cases("Format", r'ticketNumber\(for: "([^"]+)"\) == ([\d_]+)')}
rules["brandDates"] = cases("Brands",r'formatLogoName\(\.(\w+), on: (?:"([^"]*)"|nil)\) == "([^"]+)"')
write("rules_brands_stats.json", rules)
write("cinema_matching.json",group("city"))
write("place_search.json", read("web.places.json"))
vision = {name: one(name) for name in ["layout","rendered","prompts","fenced","keyCheck"]}
vision["tickets"] = group("ticket")
vision["ground"] = group("ground")
vision["webTickets"] = group("webTicket")
vision["models"] = read("web.models.json")
providers = group("provider")
for p in providers:
    p["body"] = json.loads(p["body"])
    parts = p["body"]["messages"][0]["content"]
    assert parts[1]["text"] == vision["prompts"]["hinted"]
    parts[1]["text"] = "$hinted"
vision["providers"] = providers
write("ticket_ocr_grounding.json",vision)
film = {name: one(name) for name in ["tmdb","filmInfo","ratings"]}
film["reviews"] = read("web.reviews.json")
film["posterCache"] = read("web.posterCache.json")
film["posterPatch"] = read("web.posterPatch.json")
write("film_info.json", film)
