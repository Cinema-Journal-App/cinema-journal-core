import Foundation
import MovieTrackerCore

let sample = URL(fileURLWithPath: CommandLine.arguments[1])
let today = "2026.12.22"
let day = RecordDate.date(today)!
let library = Library(payload: try parseSyncPayload(Data(contentsOf: sample)))
let result: [String: Any] = [
    "baseline": CommandLine.arguments[2],
    "today": today,
    "counts": [library.records.count, library.cinemaCount, library.regionCount],
    "heroes": (0...3).map { seed in library.heroItems(on: day, seed: UInt64(seed)).map(\.id) },
    "years": library.sections.map { [$0.year, $0.records.count, Int($0.spend.rounded())] },
    "items": library.records.map { record in
        [
            "id": record.id,
            "shortDate": RecordDate.short(record.date),
            "fullDate": RecordDate.full(record.date),
            "shortFormat": record.shortFormat,
            "ticketNumber": String(format: "%08d", ticketNumber(for: record.id)),
            "placeLine": record.placeLine,
            "upcoming": record.isUpcoming,
            "yearOrdinal": library.yearOrdinal(of: record.id)!,
            "ordinal": library.ordinal(of: record.id)!
        ] as [String: Any]
    }
]
let output = try JSONSerialization.data(withJSONObject: result, options: [.sortedKeys])
print(String(decoding: output, as: UTF8.self))
