use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use yingjian_core::{Error, models::*, sync::*};

#[test]
fn decrypt_foreign_envelopes_and_authenticate_every_byte() {
    let fixtures: Value =
        serde_json::from_str(include_str!("../../../fixtures/crypto_envelopes.json")).unwrap();
    for v in fixtures.as_array().unwrap() {
        let pass = v["passphrase"].as_str().unwrap();
        let data = v["envelope"].to_string();
        let text = decrypt_text(&data, pass).unwrap();
        assert_eq!(text, v["plaintext"]);
        assert_eq!(parse_sync_payload(&text).unwrap().required_schema(), 5);
        assert!(matches!(
            decrypt_text(&data, "wrong"),
            Err(Error::DecryptFailed)
        ));
        let mut corrupt = v["envelope"].clone();
        let mut bytes = STANDARD.decode(corrupt["data"].as_str().unwrap()).unwrap();
        bytes[0] ^= 1;
        corrupt["data"] = STANDARD.encode(bytes).into();
        assert!(matches!(
            decrypt_text(&corrupt.to_string(), pass),
            Err(Error::DecryptFailed)
        ));
    }
    for s in [
        "",
        "{",
        r#"{"v":1}"#,
        r#"{"v":1,"iter":1,"salt":"","data":"x","iv":"x"}"#,
    ] {
        assert!(matches!(decrypt_text(s, "x"), Err(Error::DecryptFailed)));
    }
}

#[test]
fn envelope_shape_and_fresh_randomness() {
    let clear = "流浪地球 2 🎬";
    let encrypt = || serde_json::from_str::<Value>(&encrypt_text(clear, "abc").unwrap()).unwrap();
    let a = encrypt();
    let b = encrypt();
    assert_eq!(a["v"], 1);
    assert_eq!(a["iter"], 210000);
    for (k, n) in [("iv", 12), ("salt", 16), ("data", clear.len() + 16)] {
        assert_eq!(STANDARD.decode(a[k].as_str().unwrap()).unwrap().len(), n);
        assert_ne!(a[k], b[k]);
    }
    assert_eq!(decrypt_text(&a.to_string(), "abc").unwrap(), clear);
}

#[test]
fn golden_merges_and_keys() {
    let cases: Value =
        serde_json::from_str(include_str!("../../../fixtures/sync_merge_cases.json")).unwrap();
    for c in cases.as_array().unwrap() {
        let input = |k: &str| parse_sync_payload(&c[k].to_string()).unwrap();
        let a = input("a");
        let b = input("b");
        let out = merge_sync_payloads(&a, &b);
        assert_eq!(out, input("merged"));
        assert_eq!(
            out.required_schema(),
            c["merged"]["schema"].as_u64().unwrap() as u32
        );
        assert_eq!(out.records, merge_sync_payloads(&b, &a).records);
        if c.get("current").is_some() {
            let live = input("current");
            let mut edited = b.records[0].clone();
            edited.note = Some("同步期间修改".into());
            assert_eq!(stamp_changes(b, vec![edited], 300), live);
            let reconciled = merge_sync_payloads(&out, &live);
            assert_eq!(reconciled, input("reconciled"));
            assert_ne!(sync_payload_key(&out), sync_payload_key(&reconciled));
        }
        if let Some(key) = c["key"].as_str() {
            assert_eq!(sync_payload_key(&out), key);
        }
    }
}

#[test]
fn schema_legacy_config_and_reseeding() {
    let c: SyncConfig = serde_json::from_value(
        json!({"url":"https://dav.example","username":"u","password":"p","passphrase":"a"}),
    )
    .unwrap();
    assert!(!c.auto_sync && !c.sync_api_keys);
    assert!(matches!(
        parse_sync_payload(r#"{"schema":6,"records":[]}"#),
        Err(Error::SchemaTooNew(6))
    ));
    assert!(parse_sync_payload("{}").is_err());
    let mut p =
        parse_sync_payload(r#"[{"id":"a","title":"A","date":"2024.07.?","year":2024}]"#).unwrap();
    assert_eq!(p.records[0].currency, "CNY");
    assert_eq!(p.required_schema(), 3);
    p.cinema_corrections.insert(
        "a\nb".into(),
        CinemaCorrection {
            location: None,
            updated_at: 1,
        },
    );
    assert_eq!(p.required_schema(), 4);
    p.api_keys = Some(SyncedApiKeys::default());
    assert!(serde_json::to_value(&p).unwrap().get("apiKeys").is_none());
    p.api_keys = Some(
        serde_json::from_value(
            json!({"tmdb":{"value":"old","updatedAt":500},"omdb":{"value":"","updatedAt":500}}),
        )
        .unwrap(),
    );
    p.seed_api_keys("current", "");
    assert_eq!(
        serde_json::to_value(&p).unwrap()["apiKeys"],
        json!({"tmdb":{"value":"current","updatedAt":0}})
    );
    p.seed_api_keys("", "");
    assert_eq!(p.required_schema(), 4);
}

#[test]
fn tie_break_tombstones_and_stamps() {
    let a = MovieRecord {
        id: "same".into(),
        cinema: "Z".into(),
        updated_at: 5,
        ..MovieRecord::new("A", "2020.01.01")
    };
    let b = MovieRecord {
        title: "B".into(),
        cinema: "A".into(),
        ..a.clone()
    };
    let other = MovieRecord::new("other", "2020.01.01");
    let x = Snapshot {
        records: vec![a, other.clone()],
        tombstones: vec![],
    };
    let y = Snapshot {
        records: vec![b.clone()],
        tombstones: vec![Tombstone {
            id: "same".into(),
            deleted_at: 4,
        }],
    };
    let m = merge_snapshots(&x, &y);
    assert_eq!(m, merge_snapshots(&y, &x));
    assert!(m.records.contains(&b));
    assert!(m.tombstones.is_empty());
    let mut p = SyncPayload {
        records: m.records,
        ..SyncPayload::default()
    };
    p.seed_api_keys("test", "");
    p.cinema_corrections.insert(
        "x".into(),
        CinemaCorrection {
            location: None,
            updated_at: 2,
        },
    );
    p.posters.insert("A|2026".into(), PosterEntry::default());
    let q = stamp_changes(p.clone(), vec![b.clone()], 100);
    assert_eq!(p.api_keys, q.api_keys);
    assert_eq!(p.cinema_corrections, q.cinema_corrections);
    assert_eq!(p.posters, q.posters);
    assert_eq!(q.records[0].updated_at, 5);
    assert_eq!(q.tombstones[0].deleted_at, 100);
    let changed = MovieRecord {
        note: Some("不同".into()),
        ..b
    };
    let q = stamp_changes(q, vec![changed, other], 200);
    assert!(q.tombstones.is_empty());
    assert!(q.records.iter().all(|r| r.updated_at == 200));
}

#[test]
fn equal_time_locations_prefer_present_then_remote() {
    let a: CinemaCorrections = serde_json::from_value(json!({"a":{"updatedAt":10}})).unwrap();
    let b:CinemaCorrections=serde_json::from_value(json!({"a":{"updatedAt":10,"location":{"name":"影院","address":"","latitude":20,"longitude":110}}})).unwrap();
    let mut c = b.clone();
    c.get_mut("a").unwrap().location.as_mut().unwrap().name = "other".into();
    assert_eq!(merge_corrections(&a, &b), b);
    assert_eq!(merge_corrections(&b, &c), b);
    assert_eq!(merge_corrections(&b, &a), b);
}

#[test]
fn legacy_web_snapshots_and_future_shape() {
    let old = parse_sync_payload(r#"[{"id":1,"title":"a"},{"id":2,"title":"b"}]"#).unwrap();
    assert_eq!(old.required_schema(), 3);
    assert_eq!(old.records.len(), 2);
    assert!(
        old.records
            .iter()
            .all(|r| uuid::Uuid::parse_str(&r.id).is_ok() && r.updated_at == 0)
    );
    let second = parse_sync_payload(r#"{
        "schema":2, "records":[{"id":"a","title":"A","updatedAt":5}],
        "tombstones":[{"id":"b","deletedAt":9},{"id":"a","deletedAt":3},{"id":"b","deletedAt":7},{"deletedAt":1}]
    }"#).unwrap();
    assert_eq!(second.records[0].id, "a");
    assert_eq!(
        second.tombstones,
        [Tombstone {
            id: "b".into(),
            deleted_at: 9
        }]
    );
    assert!(matches!(
        parse_sync_payload(r#"{"schema":6,"records":{"data":[]}}"#),
        Err(Error::SchemaTooNew(6))
    ));
}

#[test]
fn key_edits_only_stamp_changed_slots() {
    let mut p = SyncPayload::default();
    p.seed_api_keys("movie", "omdb");
    p.update_api_keys(None, Some("".into()), 900);
    p.update_api_keys(Some("movie".into()), None, 1000);
    assert_eq!(
        json!(p)["apiKeys"],
        json!({"tmdb":{"value":"movie","updatedAt":0},"omdb":{"value":"","updatedAt":900}})
    );
    p.update_api_keys(Some("rotated".into()), None, 1234);
    assert_eq!(json!(p)["apiKeys"]["tmdb"]["updatedAt"], 1234);
    p.seed_api_keys("rotated", "");
    assert_eq!(
        json!(p)["apiKeys"],
        json!({"tmdb":{"value":"rotated","updatedAt":0}})
    );
}

#[test]
fn account_or_toggle_resets_metadata_but_passphrase_alone_preserves_it() {
    let original = SyncConfig {
        url: "https://example.org/dav".into(),
        username: "a".into(),
        password: "secret".into(),
        passphrase: "first".into(),
        auto_sync: false,
        sync_api_keys: true,
    };
    let mut payload = SyncPayload::default();
    payload.update_api_keys(Some("first".into()), Some("".into()), 321);
    let mut config = original.clone();
    config.passphrase = "next".into();
    let change = config.apply_to(Some(&original), payload.clone(), "first", "");
    assert!(!change.account_changed && change.invalidate_sync && !change.keys_changed);
    assert_eq!(change.payload, payload);
    let mut other = original.clone();
    other.username = "b".into();
    let change = other.apply_to(Some(&original), payload.clone(), "second", "");
    assert!(change.account_changed && change.invalidate_sync && change.keys_changed);
    assert_eq!(
        json!(change.payload)["apiKeys"],
        json!({"tmdb":{"value":"second","updatedAt":0}})
    );
    let mut disabled = original.clone();
    disabled.sync_api_keys = false;
    let change = disabled.apply_to(Some(&original), payload, "first", "");
    assert!(!change.account_changed && change.invalidate_sync && change.keys_changed);
    assert!(change.payload.api_keys.is_none());
    let enabled = original.apply_to(Some(&disabled), change.payload, "first", "");
    assert_eq!(
        json!(enabled.payload)["apiKeys"],
        json!({"tmdb":{"value":"first","updatedAt":0}})
    );
}
