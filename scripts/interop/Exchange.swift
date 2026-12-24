
extension RecordTransferTests {
    @Test func crossPlatformExchange() throws {
        let dir = URL(fileURLWithPath: try #require(ProcessInfo.processInfo.environment["EXCHANGE_DIR"]))
        func read(_ name: String) throws -> Data { try Data(contentsOf: dir.appendingPathComponent("rust." + name)) }
        func write(_ name: String, _ bytes: Data) throws { try bytes.write(to: dir.appendingPathComponent("ios." + name)) }
        let pass = "口令-test 🎬"
        let clear = try decryptText(String(decoding: read("snapshot.json.enc"), as: UTF8.self), passphrase: pass)
        let expected = try read("json")
        #expect(Data(clear.utf8) == expected)
        let payload = try parseSyncPayload(Data(clear.utf8))
        #expect(payload.schema == 5)
        #expect(payload.apiKeys?.tmdb?.value == "sync-only")
        #expect(payload.apiKeys?.omdb?.value == "")
        let incoming = try RecordTransfer.parseJSON(read("backup.json"))
        #expect(incoming.isFullBackup && incoming.dropped == 0)
        #expect(incoming.records == payload.records)
        #expect(incoming.tombstones == payload.tombstones)
        #expect(incoming.cinemaCorrections == payload.cinemaCorrections)
        #expect(incoming.posters == payload.posters)
        let exportedSettings = try JSONDecoder().decode(AppBackupSettings.self, from: read("settings.json"))
        #expect(incoming.settings == exportedSettings)
        #expect(incoming.settings?.tmdbKey == "tmdb-backup-key")
        #expect(incoming.settings?.omdbKey == "omdb-backup-key")
        #expect(incoming.settings?.ticketAliases?.cinemas["百老匯"] == "百老汇")
        #expect(try RecordTransfer.parseCSV(read("csv")).records.first?.note == payload.records.first?.note)

        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        let places = try JSONDecoder().decode([SyncPayload].self, from: read("coordinates.json"))
        #expect(places.map { $0.cinemaCorrections.count } == [4, 3])
        #expect(places.allSatisfy { $0.schema == 4 })
        try write("coordinates.json", encoder.encode(places))
        var aliases = TicketAliases()
        aliases.cinemas["万达cbd"] = "万达影城（CBD店）"
        let settings = AppBackupSettings(appearance: "dark", homeLayout: "tickets", visionMode: "local",
            visionProvider: "openai", visionCustomBaseURL: "https://example.com/v1",
            visionModels: ["openai": "gpt-4.1-mini"], ignoredCinemaMerges: ["a|b"], ignoredTitleFixes: ["c|d"],
            ignoredMatchReviews: ["e|f"], ticketAliases: aliases, tmdbKey: "tmdb-backup-key", omdbKey: "omdb-backup-key")
        let p = SyncPayload(records: sample, tombstones: [Tombstone(id: "gone", deletedAt: 35)],
            posters: ["沙丘2|2024": PosterEntry(match: PosterMatch(id: 693134, poster: "/dune2.jpg", title: "沙丘2", year: 2024), updatedAt: 1234),
                      "花样年华|2025": PosterEntry(match: nil, updatedAt: 0)],
            cinemaCorrections: ["北京\n中国电影资料馆（艺术影院）": CinemaCorrection(location:
                CinemaLocation(name: "中国电影资料馆", address: "北京", latitude: 39.9, longitude: 116.4), updatedAt: 42)],
            apiKeys: SyncedAPIKeys(tmdb: SyncedAPIKey(value: "tmdb-secret", updatedAt: 123),
                                   omdb: SyncedAPIKey(value: "", updatedAt: 456)))
        let data = try encoder.encode(p)
        try write("json", data)
        try write("snapshot.json.enc", Data(encryptText(String(decoding: data, as: UTF8.self), passphrase: pass).utf8))
        try write("backup.json", RecordTransfer.exportFullBackup(payload: p, settings: settings, exportedAt: "2026-12-19T01:00:00Z"))
        try checkMobileBackups(in: dir)
        try write("csv", RecordTransfer.exportCSV(sample))
        try write("records.json", RecordTransfer.exportJSON(sample))

        let local = LocalStore(directory: dir)
        try local.save(p)
        let hit = PosterEntry(match: PosterMatch(id: 1, poster: "/a.jpg", title: "A", year: 2026), updatedAt: 0)
        let cases: [(SyncPayload, SyncPayload)] = [
            (.empty, SyncPayload(records: sample)),
            (SyncPayload(records: sample), SyncPayload(tombstones: [Tombstone(id: "id-1", deletedAt: 100), Tombstone(id: "id-2", deletedAt: 199)])),
            (SyncPayload(posters: ["A|2026": PosterEntry(match: nil, updatedAt: 0)]), SyncPayload(posters: ["A|2026": hit])),
            (SyncPayload(cinemaCorrections: p.cinemaCorrections), SyncPayload(cinemaCorrections: ["北京\n中国电影资料馆（艺术影院）": CinemaCorrection(location: nil, updatedAt: 50)])),
            (p, SyncPayload(apiKeys: SyncedAPIKeys(tmdb: SyncedAPIKey(value: "", updatedAt: 500),omdb: SyncedAPIKey(value: "new", updatedAt: 456)))),
            (SyncPayload(apiKeys: SyncedAPIKeys(tmdb: SyncedAPIKey(value: "tmdb-remote", updatedAt: 0))),
             SyncPayload(apiKeys: SyncedAPIKeys(tmdb: SyncedAPIKey(value: "tmdb-local", updatedAt: 0), omdb: SyncedAPIKey(value: "omdb-local", updatedAt: 0))))
        ]
        struct MergeCase: Encodable {
            let a, b, merged: SyncPayload
            let key: String
            var current: SyncPayload?
            var reconciled: SyncPayload?
        }
        var result = cases.map { a, b -> MergeCase in
            var merged = mergeSyncPayloads(a, b)
            merged.records.sort { $0.id < $1.id }
            merged.tombstones.sort { $0.id < $1.id }
            return MergeCase(a: a, b: b, merged: merged, key: syncPayloadKey(merged))
        }

        // 与 MovieStore.syncNow 相同，网络返回后再合入请求期间产生的本地编辑。
        let started = SyncPayload(records: sample)
        var remote = p
        remote.records.append(MovieRecord(id: "id-3", title: "重庆森林", date: "2025.08.01", updatedAt: 250))
        var edited = sample[0]
        edited.note = "同步期间修改"
        let changes = stampChanges(prev: Snapshot(records: sample), next: [edited], now: 300)
        let current = SyncPayload(records: changes.records, tombstones: changes.tombstones)
        var merged = mergeSyncPayloads(remote, started)
        merged.records.sort { $0.id < $1.id }
        var reconciled = mergeSyncPayloads(merged, current)
        reconciled.records.sort { $0.id < $1.id }
        reconciled.tombstones.sort { $0.id < $1.id }
        #expect(reconciled.records.map(\.id) == ["id-1", "id-3"])
        #expect(reconciled.records.first?.note == edited.note)
        result.append(MergeCase(a: remote, b: started, merged: merged, key: syncPayloadKey(merged),
                                current: current, reconciled: reconciled))
        try write("merge.json", encoder.encode(result))
    }
}
