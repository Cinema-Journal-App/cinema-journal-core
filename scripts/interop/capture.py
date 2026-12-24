"""将 Swift Testing 和 Vitest 的实际用例输入输出导入临时交换目录。"""
from pathlib import Path
import sys

tests, web = map(Path, sys.argv[1:])


def edit(name, pairs):
    path = tests / (name + "Tests.swift")
    source = path.read_text()
    for old, new in pairs:
        if old not in source:
            raise ValueError(f"{name}: {old}")
        source = source.replace(old, new)
    path.write_text(source)


edit("CinemaLocation", [("CinemaLocation.automatic(", "captureCity(")])
edit("MovieStats", [("MovieStats(records:", "captureStats(records:")])
edit("TicketText", [("TicketText.parse(", "captureTicket(")])
edit("TicketGrounding", [
    ("groundTicket(", "captureGround("),
    ("known: KnownNames(records: history)", "records: history"),
    ("known: KnownNames(records: records)", "records: records"),
])
edit("TicketOCR", [
    ("let draft = TicketText.parse(TicketOCR.fullText(lines), lines: lines)",
     'let draft = TicketText.parse(TicketOCR.fullText(lines), lines: lines)\n    capture("rendered",["lines":lines,"text":TicketOCR.fullText(lines),"expected":draft])'),
    ('#expect(TicketOCR.fullText(lines) ==', 'capture("layout",["lines":lines,"text":TicketOCR.fullText(lines)])\n    #expect(TicketOCR.fullText(lines) =='),
])
edit("TicketReader", [
    ("let draft = try TicketReader.parseDraft(content)", 'let draft = try TicketReader.parseDraft(content)\n    capture("fenced",["text":content,"expected":draft])')
])
edit("Cleanup", [
    ("let suggestions = cinemaMergeSuggestions(records)", 'let suggestions = cinemaMergeSuggestions(records)\n    capture("mergeCinema",["records":records,"expected":suggestions])'),
    ("let report = titleReport(records: records, posters: posters)", 'let report = titleReport(records: records, posters: posters)\n    capture("titles",["records":records,"posters":posters,"expected":report])')
])
edit("FilmInfo", [
    ("let info = try TMDBClient.parseDetails(Data(json.utf8))", 'let info = try TMDBClient.parseDetails(Data(json.utf8))\n    capture("filmInfo",["text":json,"expected":info])'),
    ("let parsed = try OMDbClient.parse(Data(json.utf8))",'let parsed = try OMDbClient.parse(Data(json.utf8))\n    capture("ratings",["text":json,"expected":parsed.ratings as Any])')
])
edit("RecordRules", [
    ("let candidates = try TMDBClient.parseSearch(data, fallbackTitle: \"沙丘\")",
     'let candidates = try TMDBClient.parseSearch(data, fallbackTitle: "沙丘")\n    capture("tmdb",["text":String(decoding:data,as:UTF8.self),"expected":candidates])')
])
edit("RecordFilter", [
    ("let byYear = RecordFilter(year: 2024).apply(to: sample)", '''let byYear = RecordFilter(year: 2024).apply(to: sample)
        let filters = [RecordFilter(year:2024),RecordFilter(region:"北京"),RecordFilter(formatCategory:"IMAX 激光"),
            RecordFilter(cinema:"百老汇电影中心"),RecordFilter(onlyWithPhoto:true),RecordFilter(query:"北京 2024",formatCategory:"IMAX 激光"),
            RecordFilter(sort:.priceAsc),RecordFilter(sort:.priceDesc),RecordFilter(sort:.dateAsc),RecordFilter(sort:.titleAsc),
            RecordFilter(query:"Dune",year:2024,region:"北京")]
        for (i,f) in filters.enumerated(){
            let result = f.apply(to:sample,posterTitle:{$0.id == "1" ? "Dune: Part Two" : nil},photoIDs:["2","4"])
            capture("filter",["filter":f,"ids":result.map{$0.id}],line:i)
        }
        capture("filterSample",["records":sample])''')
])
edit("ViewingCity", [
    ("let cities = ViewingCity.grouped([", "let records = ["),
    ("    ])\n    #expect(cities.map", ']\n    let cities = ViewingCity.grouped(records)\n    capture("viewingCities",["records":records,"expected":cities])\n    #expect(cities.map')
])
edit("NameMatching", [
    ('let titles = ["沙丘3", "排球少年!! 垃圾场决战", "奥德赛"]',
     '''let titles = ["沙丘3", "排球少年!! 垃圾场决战", "奥德赛"]
    capture("matches",["titles":titles,"cinemas":cinemas])''')
])
edit("KeyCheckNetwork", [
    ('#expect(models == ["kimi-k2.5"])',
     'capture("keyCheck",["models":models,"url":StubProtocol.requests.last!.0.url!.absoluteString])\n        #expect(models == ["kimi-k2.5"])')
])
edit("WebDAVClient", [
    ('#expect(uploaded.schema == 5)', '''#expect(uploaded.schema == 5)
        capture("nutstore", [
            "url": config.url, "conditions": writes.compactMap { $0.0.value(forHTTPHeaderField: "If-Match") },
            "newer": try decryptText(newer, passphrase: config.passphrase), "uploaded": json
        ])''')
])
path = web / "src/lib/webdav.test.ts"
path.write_text("import { writeFileSync } from 'node:fs'\n" + path.read_text().replace(
    "const nutstoreUrl =", """let davCase = 0
const nutstoreUrl ="""
).replace(
    "expect(conditions).toEqual(['*', ...tags])",
    """expect(conditions).toEqual(['*', ...tags])
  writeFileSync(process.env.EXCHANGE_DIR + '/davRetry-' + davCase++ + '.json',
    JSON.stringify({url, syncApiKeys, tags, conditions, ids:uploaded?.records.map(r => r.id).sort()}))"""
).replace(
    "for (const [url, etag] of [", "const rejected = ["
).replace(
    "] as const) {\n    const request = vi.fn(async () => ({ status: 200, etag, bodyText }))",
    """] as const
  writeFileSync(process.env.EXCHANGE_DIR + '/davRejected.json', JSON.stringify(rejected))
  for (const [url, etag] of rejected) {
    const request = vi.fn(async () => ({ status: 200, etag, bodyText }))"""
))

path = web / "src/lib/stats.test.ts"
path.write_text("import { writeFileSync } from 'node:fs'\n" + path.read_text().replace(
    "const yoy = yoyCompare(list, 2026)",
    """const yoy = yoyCompare(list, 2026)
    writeFileSync(process.env.EXCHANGE_DIR + '/web.stats.json', JSON.stringify({
       records:list, yoy, spending:spendByCurrency(list), overview:overallStats(list),
       days:Object.fromEntries(dayCounts(list,2026))
    }))"""))

path = web / "src/lib/ocr.test.ts"
path.write_text("import { writeFileSync } from 'node:fs'\n" + path.read_text().replace(
    "import { parseTicketText } from '@/lib/ocr'",
    """import { parseTicketText as parseWebTicket } from '@/lib/ocr'
let seq = 0
function parseTicketText(text: string, input: OcrLine[]) {
  const expected = parseWebTicket(text, input)
  const lines = input.map(({text, bbox: b}) => ({
    text, x: b.x0, y: b.y0, width: b.x1 - b.x0, height: b.y1 - b.y0
  }))
  writeFileSync(process.env.EXCHANGE_DIR + '/webTicket-' + seq++ + '.json',
    JSON.stringify({text, lines, expected}))
  return expected
}"""))

path = web / "src/lib/stats.test.ts"
path.write_text(path.read_text().replace(
    "const cities = viewingCities(records)",
    """const cities = viewingCities(records)
    writeFileSync(process.env.EXCHANGE_DIR + '/web.cities.json', JSON.stringify({records, expected:cities}))"""
).replace(
    "import { featured } from './featured'",
    """import { featured as originalFeatured } from './featured'
function featured(records: MovieRecord[], today: string) {
  const expected = originalFeatured(records, today)
  writeFileSync(process.env.EXCHANGE_DIR + '/featured-' + Number(today.replaceAll('.', '')) + '.json',
    JSON.stringify({records, today, expected:expected.map(s => [s.record.id, s.label])}))
  return expected
}"""))


path = web / "src/lib/tmdb.test.ts"
path.write_text("import { writeFileSync } from 'node:fs'\n" + path.read_text().replace(
    "expect(t.getPosterCache()).toEqual({ '甲|2020': match(1), '乙|2021': null })",
    """writeFileSync(process.env.EXCHANGE_DIR + '/web.posterCache.json',
      JSON.stringify({v1:JSON.parse(v1),entries:t.getPosterEntries()}))
    expect(t.getPosterCache()).toEqual({ '甲|2020': match(1), '乙|2021': null })"""
).replace(
    """t.setPosterMatches({ '甲|2020': match(9), '乙|2020': match(2) }, false)""",
    """const before = t.getPosterEntries()
    const patch = { '甲|2020': match(9), '乙|2020': match(2) }
    t.setPosterMatches(patch, false)
    const automatic = t.getPosterEntries()"""
).replace(
    """t.setPosterMatches({ '甲|2020': null }, true)""",
    """const manual = { '甲|2020': null }
    const now = vi.spyOn(Date, 'now').mockReturnValue(1780000000000)
    t.setPosterMatches(manual, true)
    now.mockRestore()
    writeFileSync(process.env.EXCHANGE_DIR + '/web.posterPatch.json',
      JSON.stringify({before,patch,automatic,manual,expected:t.getPosterEntries()}))"""
))

