use serde_json::{Value, json};
use std::fs;
use yingjian_core::{Error, models::*, storage::*};

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../fixtures/backup_transfer_cases.json")).unwrap()
}

#[test]
fn local_disk_matches_swift_metadata_and_distinguishes_missing_keys() {
    let dir = tempfile::tempdir().unwrap();
    let store = LocalStore::new(dir.path()).unwrap();
    let first = store.load(true, "tmdb-secret", "").unwrap();
    assert_eq!(first.api_keys.unwrap().tmdb.unwrap().updated_at, 0);
    let golden = fixture();
    let mut p = parse_sync_payload(&golden["localSnapshot"].to_string()).unwrap();
    p.api_keys = Some(
        serde_json::from_value(json!({"tmdb":{"value":"tmdb-secret","updatedAt":123},
          "omdb":{"value":"","updatedAt":456}}))
        .unwrap(),
    );
    store.save(&p).unwrap();
    let path = dir.path().join("snapshot.json");
    let raw = fs::read_to_string(&path).unwrap();
    assert!(!raw.contains("tmdb-secret") && !raw.contains("apiKeys"));
    let disk: Value = serde_json::from_str(&raw).unwrap();
    for name in ["localTMDB", "localOMDb", "schema"] {
        assert_eq!(disk[name], golden["localSnapshot"][name]);
    }
    assert_eq!(store.load(true, "tmdb-secret", "").unwrap(), p);
    let lost = store.load(true, "", "").unwrap().api_keys.unwrap();
    assert_eq!(lost.tmdb, None);
    assert_eq!(lost.omdb, p.api_keys.as_ref().unwrap().omdb);
    let fresh = store.load(true, "", "new-key").unwrap().api_keys.unwrap();
    assert_eq!(fresh.omdb.unwrap().updated_at, 0);
    let disabled = store.load(false, "tmdb-secret", "omdb-secret").unwrap();
    assert!(disabled.api_keys.is_none());
    store.save(&disabled).unwrap();
    let keys = store
        .load(true, "other", "other2")
        .unwrap()
        .api_keys
        .unwrap();
    assert_eq!(keys.tmdb.unwrap().updated_at, 0);
    assert_eq!(keys.omdb.unwrap().updated_at, 0);
    fs::write(&path, serde_json::to_string(&p).unwrap()).unwrap();
    assert!(store.load(true, "", "").unwrap().api_keys.is_none());
    for text in ["{", "{}", r#"{"schema":99,"records":[]}"#] {
        fs::write(&path, text).unwrap();
        assert!(store.load(false, "", "").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }
    dir.close().unwrap();
    assert!(store.save(&p).is_err());
}

#[test]
fn full_backup_interop_and_field_whitelist() {
    let samples = fixture();
    for origin in ["ios", "web"] {
        let raw = &samples[origin];
        let parsed = parse_import(&raw.to_string(), "").unwrap();
        assert!(parsed.is_full_backup);
        assert_eq!(parsed.dropped, 0);
        let mut p = parse_sync_payload(&raw.to_string()).unwrap();
        p.seed_api_keys("sync-only", "remote-only");
        let mut settings = raw["settings"].clone();
        settings["visionAPIKey"] = json!("private");
        settings["password"] = json!("private");
        settings["passphrase"] = json!("private");
        let json = export_full_backup(
            &p,
            Some(serde_json::from_value(settings).unwrap()),
            Some(raw["exportedAt"].as_str().unwrap().to_owned()),
        )
        .unwrap();
        assert!(!json.contains("private") && !json.contains("-only"));
        let out: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(out["schema"], 4);
        assert!(out.get("apiKeys").is_none());
        assert_eq!(out["settings"], raw["settings"]);
        assert_eq!(parse_json(&json).unwrap(), parsed);
        let no_keys = export_full_backup(&p, None, None).unwrap();
        assert!(!no_keys.contains("settings") && !no_keys.contains("-only"));
        let imported = apply_import(SyncPayload::default(), parsed.clone(), false, 222);
        assert_eq!(imported.payload.posters, parsed.posters);
        assert_eq!(
            imported.payload.cinema_corrections,
            parsed.cinema_corrections
        );
        assert_eq!(imported.payload.tombstones, parsed.tombstones);
        assert_eq!(imported.settings, parsed.settings);
    }
    assert!(matches!(
        parse_json(r#"{"schema":6,"records":[]}"#),
        Err(Error::SchemaTooNew(6))
    ));
    assert!(parse_json(r#"{"_type":"yingjian-backup","version":2,"records":[]}"#).is_err());
}

#[test]
fn swift_csv_bytes_and_multiline_aliases() {
    let samples = fixture();
    let rows: Vec<MovieRecord> = serde_json::from_value(samples["records"].clone()).unwrap();
    assert_eq!(
        parse_import(&export_json(&rows).unwrap(), "json")
            .unwrap()
            .records,
        rows
    );
    let csv = export_csv(&rows).unwrap();
    assert_eq!(csv, samples["csv"]);
    let parsed = parse_import(&csv, "").unwrap();
    assert_eq!(parsed.dropped, 0);
    for (mut row, expected) in parsed.records.into_iter().zip(rows) {
        row.id = expected.id.clone();
        row.updated_at = expected.updated_at;
        assert_eq!(row, expected);
    }
    let csv = "  TITLE ,城市,date,制式,特效,price,currency\r\nA,东莞,2024.7.？,2D,IMAX GT,42,hkd\r\n,,no,,,,\r\n,,,,,,\r\n";
    let p = parse_import(csv, "CSV").unwrap();
    assert_eq!((p.records.len(), p.dropped), (1, 1));
    let r = &p.records[0];
    assert_eq!(
        (&*r.title, &*r.region, &*r.date, &*r.currency),
        ("A", "东莞", "2024.07.?", "HKD")
    );
    assert_eq!(r.special.as_deref(), Some("IMAX GT"));
    assert!(parse_csv("date,影院\n2026.01.01,影院").is_err());
}

#[test]
fn legacy_sanitization_and_merge_replace() {
    let dirty = r#"[{"id":12,"title":" 重庆森林 ","price":"55","date":"2024.7.4","currency":"abc","seat":3},
      {"title":" "},{"id":"dup","title":"A","date":"2024.2.?"},{"id":"dup","title":"B","date":"2024.2.1"}]"#;
    let rows = parse_json(dirty).unwrap();
    assert_eq!(rows.dropped, 1);
    assert_eq!(rows.records[0].id, "12");
    assert_eq!(rows.records[0].seat, "3");
    assert_eq!(rows.records[0].price, Some(55.));
    assert_eq!(rows.records[0].currency, "CNY");
    assert_ne!(rows.records[1].id, rows.records[2].id);
    let a = MovieRecord {
        cinema: "万达".into(),
        region: "北京".into(),
        seat: "1  座".into(),
        ..MovieRecord::new("沙丘2", "2024.03.08")
    };
    let mut b = a.clone();
    b.date = "2024.3.8".into();
    b.region.clear();
    b.seat = "1　座".into();
    let mut c = b.clone();
    c.seat = "2座".into();
    let mut d = b.clone();
    d.seat.clear();
    let result = merge_into(vec![a.clone()], vec![b, c.clone(), d], 99);
    assert_eq!((result.added, result.skipped), (1, 2));
    assert_eq!(result.records[1].region, "北京");
    assert_ne!(result.records[1].id, a.id);
    let mut prev = parse_sync_payload(&fixture()["ios"].to_string()).unwrap();
    prev.seed_api_keys("key", "");
    let mut incoming = vec![c, a.clone()];
    incoming[0].id = "new".into();
    let mut next = replace_payload(prev.clone(), incoming, 999);
    assert_eq!(next.records[0].region, "北京");
    assert_eq!(next.tombstones.len(), 3);
    assert_eq!(next.api_keys, prev.api_keys);
    assert_eq!(next.posters, prev.posters);
    assert_eq!(next.cinema_corrections, prev.cinema_corrections);
    restore_tombstones(
        &mut next,
        vec![
            Tombstone {
                id: a.id,
                deleted_at: 1000,
            },
            Tombstone {
                id: "gone".into(),
                deleted_at: 50,
            },
        ],
    );
    assert_eq!(next.tombstones.len(), 3);
    assert_eq!(next.tombstones[0].deleted_at, 50);
}

#[test]
fn release_backups_after_offline_edits_and_conditional_writes() {
    use yingjian_core::sync::{decrypt_text, merge_sync_payloads};

    let open = |envelope: &str| {
        let clear = decrypt_text(envelope, "journal-test").unwrap();
        parse_sync_payload(&clear).unwrap()
    };
    let created = open(include_str!(
        "../../../fixtures/device_exchange/android.create.enc"
    ));
    let combined = open(include_str!(
        "../../../fixtures/device_exchange/harmony.merge.enc"
    ));
    let original = fixture();
    let mut expected = parse_sync_payload(&original["ios"].to_string()).unwrap();
    let mut other = parse_sync_payload(&original["web"].to_string()).unwrap();
    expected
        .records
        .iter_mut()
        .find(|r| r.id == "id-2")
        .unwrap()
        .price = Some(65.);
    other.records[0].date = "2026.01.?".into();
    for row in &mut expected.records {
        let current = created.records.iter().find(|r| r.id == row.id).unwrap();
        assert!(current.updated_at > row.updated_at);
        row.updated_at = current.updated_at;
    }
    assert_eq!(created, expected);
    let changed = combined.records.iter().find(|r| r.id == "r1").unwrap();
    assert!(changed.updated_at > other.records[0].updated_at);
    other.records[0].updated_at = changed.updated_at;
    assert_eq!(combined, merge_sync_payloads(&created, &other));
    assert!(combined.api_keys.is_none());

    for (raw, source) in [
        (
            include_str!("../../../fixtures/device_exchange/android.release.json"),
            "ios",
        ),
        (
            include_str!("../../../fixtures/device_exchange/harmony.release.json"),
            "web",
        ),
    ] {
        let file = parse_json(raw).unwrap();
        assert!(file.is_full_backup && file.dropped == 0);
        assert_eq!(parse_sync_payload(raw).unwrap(), combined);
        let backup: Value = serde_json::from_str(raw).unwrap();
        assert_eq!(backup["schema"], 4);
        assert!(backup.get("apiKeys").is_none());
        let mut settings = original[source]["settings"].clone();
        if settings["visionCustomBaseURL"] == "" {
            settings
                .as_object_mut()
                .unwrap()
                .remove("visionCustomBaseURL");
        }
        assert_eq!(backup["settings"], settings);
    }
}
