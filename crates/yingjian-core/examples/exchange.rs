//! 在 Swift Testing / Vitest 与 Rust 之间交换真实加密快照和离线备份。
use serde::Deserialize;
use serde_json::{Value, json};
use std::{env, fs, path::Path};
use yingjian_core::{models::*, storage::*, sync::*};

const PASS: &str = "口令-test 🎬";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Site {
    name: String,
    city: String,
    latitude: f64,
    longitude: f64,
    map_kit: Option<[f64; 2]>,
}

// 两组来源各自回读，校正记录不在序列化时转换坐标。
fn places() -> Result<Vec<SyncPayload>, Box<dyn std::error::Error>> {
    let sites: Vec<Site> =
        serde_json::from_str(include_str!("../../../docs/p1.1/controls/cinemas.json"))?;
    let mut snapshots = Vec::new();
    for apple in [false, true] {
        let mut payload = String::from("[]");
        for site in &sites {
            let [latitude, longitude] = if apple {
                let Some(point) = site.map_kit else { continue };
                point
            } else {
                [site.latitude, site.longitude]
            };
            let location = CinemaLocation {
                name: site.name.clone(),
                address: site.city.clone(),
                latitude,
                longitude,
            };
            payload = yingjian_core::api::correct_cinema_location(
                payload,
                site.city.clone(),
                site.name.clone(),
                serde_json::to_string(&location)?,
                1_797_916_800_000,
            )?;
        }
        snapshots.push(parse_sync_payload(&payload)?);
    }
    Ok(snapshots)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = env::var("EXCHANGE_DIR")?;
    let dir = Path::new(&root);
    if env::args().nth(1).as_deref() == Some("write") {
        fs::write(
            dir.join("rust.coordinates.json"),
            serde_json::to_string(&places()?)?,
        )?;
        let payload = parse_sync_payload(
            r#"{
            "schema":5,
            "records":[{"id":"r1","title":"流浪地球 2 🎬","date":"2026.07.?","year":2026,"updatedAt":100,
                "price":68.5,"currency":"HKD","region":"香港","note":"A,\"B\"\nC","format":"IMAX 2D",
                "cinema":"百老汇","hall":"2厅","seat":"3排4座","special":"IMAX GT"}],
            "posters":{"流浪地球 2 🎬|2026":{"match":{"id":842675,"title":"流浪地球2","poster":"/sample.jpg","year":2023},"updatedAt":42},
                "花样年华|2026":{"match":null,"updatedAt":0}},
            "tombstones":[{"id":"gone","deletedAt":10}],
            "cinemaCorrections":{"香港\n百老汇":{"updatedAt":50},
                "北京\n资料馆":{"updatedAt":100,"location":{"name":"中国电影资料馆","address":"北京","latitude":39.9,"longitude":116.4}}},
            "apiKeys":{"tmdb":{"value":"sync-only","updatedAt":22},"omdb":{"value":"","updatedAt":21}}
        }"#,
        )?;
        let settings: AppBackupSettings = serde_json::from_value(json!({
            "appearance":"dark","homeLayout":"tickets","tmdbKey":"tmdb-backup-key","omdbKey":"omdb-backup-key",
            "ticketAliases":{"cinemas":{"百老匯":"百老汇"},"titles":{},"halls":{}},
            "visionModels":{"qwen":"test-vl"},"ignoredCinemaMerges":["A|B"],"ignoredTitleFixes":["C|D"],
            "ignoredMatchReviews":["E|F"],"visionMode":"cloud","visionProvider":"qwen",
            "visionCustomBaseURL":"https://gateway.example/v1"
        }))?;
        fs::write(
            dir.join("rust.settings.json"),
            serde_json::to_string(&settings)?,
        )?;
        let clear = serde_json::to_string(&payload)?;
        fs::write(
            dir.join("rust.snapshot.json.enc"),
            encrypt_text(&clear, PASS)?,
        )?;
        fs::write(dir.join("rust.json"), &clear)?;
        fs::write(
            dir.join("rust.backup.json"),
            export_full_backup(&payload, Some(settings), None)?,
        )?;
        fs::write(dir.join("rust.csv"), export_csv(&payload.records)?)?;
    } else {
        for source in ["ios", "web"] {
            let read = |file: &str| fs::read_to_string(dir.join(format!("{source}.{file}")));
            let received: Vec<SyncPayload> = serde_json::from_str(&read("coordinates.json")?)?;
            let expected = places()?;
            assert_eq!(received.len(), expected.len());
            for (reloaded, sent) in received.iter().zip(expected) {
                assert_eq!(reloaded.required_schema(), 4);
                assert_eq!(reloaded.cinema_corrections, sent.cinema_corrections);
            }
            let encrypted = read("snapshot.json.enc")?;
            let clear = decrypt_text(&encrypted, PASS)?;
            assert_eq!(clear, read("json")?);
            let payload = parse_sync_payload(&clear)?;
            assert_eq!(payload.required_schema(), 5);
            let backup = read("backup.json")?;
            let raw: Value = serde_json::from_str(&backup)?;
            assert!(raw.get("apiKeys").is_none());
            assert_eq!(raw["schema"], 4);
            let parsed = parse_import(&backup, "json")?;
            assert!(parsed.is_full_backup);
            assert_eq!(parsed.records, payload.records);
            assert_eq!(parsed.tombstones, payload.tombstones);
            assert_eq!(parsed.posters, payload.posters);
            assert_eq!(parsed.cinema_corrections, payload.cinema_corrections);
            let settings = parsed.settings.unwrap();
            assert_eq!(serde_json::to_value(&settings)?, raw["settings"]);
            assert_eq!(settings.tmdb_key.as_deref(), Some("tmdb-backup-key"));
            assert_eq!(settings.omdb_key.as_deref(), Some("omdb-backup-key"));
            println!("{source} → Rust: snapshot + backup OK");
        }
    }
    Ok(())
}
