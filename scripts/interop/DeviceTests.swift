import Foundation
import Testing
@testable import MovieTrackerCore

func checkMobileBackups(in dir: URL) throws {
    let passphrase = "journal-test"
    func read(_ name: String) throws -> Data { try Data(contentsOf: dir.appendingPathComponent(name)) }
    func payload(_ platform: String) throws -> SyncPayload {
        let text = String(decoding: try read("\(platform).snapshot.json.enc"), as: UTF8.self)
        let clear = try decryptText(text, passphrase: passphrase)
        return try parseSyncPayload(Data(clear.utf8))
    }
    func venueSnapshot(_ name: String) throws -> SyncPayload {
        let cipher = String(decoding: try read(name + ".enc"), as: UTF8.self)
        let clear = try decryptText(cipher, passphrase: passphrase)
        return try parseSyncPayload(Data(clear.utf8))
    }
    let created = try venueSnapshot("android.create")
    let combined = try venueSnapshot("harmony.merge")
    #expect(created.records.count == 2)
    #expect(combined.records.count == 3 && combined.schema == 4)
    #expect(combined.records.first { $0.id == "id-2" }?.price == 65)
    #expect(combined.records.first { $0.id == "r1" }?.date == "2026.01.?")
    for platform in ["android", "harmony"] {
        let backup = try RecordTransfer.parseJSON(read("\(platform).release.json"))
        #expect(backup.isFullBackup && backup.dropped == 0)
        #expect(backup.records == combined.records)
        #expect(backup.tombstones == combined.tombstones)
        #expect(backup.cinemaCorrections == combined.cinemaCorrections)
        #expect(backup.posters == combined.posters)
        #expect(backup.settings?.tmdbKey == "tmdb-backup-key")
        #expect(backup.settings?.omdbKey == "omdb-backup-key")
    }
    let pins = try venueSnapshot("android.venues")
    let reset = try venueSnapshot("harmony.reset")
    let controls = try JSONDecoder().decode([SyncPayload].self, from: read("rust.coordinates.json"))
    let expected = try #require(controls.first).cinemaCorrections.mapValues(\.location)
    #expect(pins.cinemaCorrections.mapValues(\.location) == expected)
    for name in ["android", "harmony"] {
        let copy = try RecordTransfer.parseJSON(read("\(name).venues.json"))
        #expect(copy.isFullBackup && copy.dropped == 0)
        #expect(copy.records == pins.records)
        #expect(copy.cinemaCorrections.mapValues(\.location) == expected)
    }
    let restored = mergeSyncPayloads(pins, reset)
    let beijing = "北京\n中国电影资料馆艺术影院"
    #expect(restored.cinemaCorrections == reset.cinemaCorrections)
    for (key, entry) in pins.cinemaCorrections {
        let after = try #require(restored.cinemaCorrections[key])
        if key == beijing {
            #expect(after.location == nil && after.updatedAt > entry.updatedAt)
        } else {
            #expect(after == entry)
        }
    }
    let original = try RecordTransfer.parseJSON(read("ios.backup.json"))
    let android = try payload("android")
    var latest = try payload("harmony")
    for platform in ["android", "harmony"] {
        let copy = try RecordTransfer.parseJSON(read("\(platform).backup.json"))
        #expect(copy.isFullBackup && copy.dropped == 0)
        #expect(copy.settings == original.settings)
        #expect(copy.cinemaCorrections == original.cinemaCorrections)
        #expect(copy.tombstones == original.tombstones)
        #expect(copy.posters == original.posters)
        // 合并导入为新增的场次写入本机时间。
        #expect(copy.records.count == original.records.count)
        for var row in copy.records {
            let expected = try #require(original.records.first { $0.id == row.id })
            #expect(row.updatedAt > expected.updatedAt)
            row.updatedAt = expected.updatedAt
            #expect(row == expected)
        }
        if platform == "android" {
            #expect(copy.records == android.records)
        }
    }
    for remote in [android, latest] {
        #expect(remote.schema == 5)
        #expect(remote.apiKeys?.tmdb?.value == original.settings?.tmdbKey)
        #expect(remote.apiKeys?.omdb?.value == original.settings?.omdbKey)
        #expect(remote.posters == original.posters)
        #expect(remote.cinemaCorrections == original.cinemaCorrections)
        #expect(remote.tombstones == original.tombstones)
    }
    let index = try #require(latest.records.firstIndex { $0.id == "id-1" })
    let previous = try #require(android.records.first { $0.id == "id-1" })
    #expect(latest.records[index].updatedAt > previous.updatedAt)
    #expect(previous.date == "2024.03.08")
    #expect(latest.records[index].date == "2024.03.?")
    latest.records[index].note = "iOS 写入"
    latest.records[index].updatedAt += 1
    let clear = String(decoding: try JSONEncoder().encode(latest), as: UTF8.self)
    let sealed = try encryptText(clear, passphrase: passphrase)
    try Data(sealed.utf8).write(to: dir.appendingPathComponent("ios.edit.json.enc"))
}
