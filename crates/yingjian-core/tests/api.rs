//! 验证跨端传入的 JSON 可以直接串起业务用例。
use serde_json::{Value, json};
use yingjian_core::api::*;

fn decode(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn both_import_modes_preserve_local_slots_and_restore_backup_partitions() {
    let f = decode(include_str!("../../../fixtures/backup_transfer_cases.json"));
    let local = seed_api_keys(f["web"].to_string(), "device-only".into(), String::new()).unwrap();
    let parsed = parse_import(f["ios"].to_string(), "json".into()).unwrap();
    let merged = decode(&merge_import(local.clone(), parsed.clone(), 5000).unwrap());
    let replaced = decode(&replace_payload(local, parsed, 5000).unwrap());
    for result in [&merged, &replaced] {
        let p = &result["payload"];
        assert_eq!(result["settings"], f["ios"]["settings"]);
        assert_eq!(p["schema"], 5);
        assert_eq!(p["apiKeys"]["tmdb"]["value"], "device-only");
        assert_eq!(p["posters"]["沙丘2|2024"]["match"]["id"], 693134);
        assert_eq!(
            p["cinemaCorrections"]["北京\n中国电影资料馆（艺术影院）"]["updatedAt"],
            42
        );
        assert!(
            p["tombstones"]
                .as_array()
                .unwrap()
                .contains(&json!({"id":"gone","deletedAt":35}))
        );
        assert_eq!(result["added"], 2);
    }
    assert_eq!(merged["payload"]["records"].as_array().unwrap().len(), 3);
    assert_eq!(replaced["payload"]["records"].as_array().unwrap().len(), 2);
    assert!(
        replaced["payload"]["tombstones"]
            .as_array()
            .unwrap()
            .contains(&json!({"id":"r1","deletedAt":5000}))
    );

    let prefs =
        decode(&apply_preferences("{}".into(), merged["settings"].to_string(), false).unwrap());
    let updated = decode(
        &update_api_keys(
            merged["payload"].to_string(),
            prefs["keyChanges"].to_string(),
            5001,
        )
        .unwrap(),
    );
    assert_eq!(
        updated["apiKeys"]["tmdb"],
        json!({"value":"tmdb-backup-key","updatedAt":5001})
    );
    assert_eq!(
        updated["apiKeys"]["omdb"],
        json!({"value":"omdb-backup-key","updatedAt":5001})
    );
}

#[test]
fn cleanup_and_map_actions_use_the_same_city_key() {
    let fixture = decode(include_str!("../../../fixtures/backup_transfer_cases.json"));
    let mut data = parse_sync_payload(fixture["ios"].to_string()).unwrap();
    let action =
        json!({"action":"renameCinemas","names":["中国电影资料馆（艺术影院）"],"target":"资料馆"});
    data = apply_cleanup(data, action.to_string(), 1000).unwrap();
    let action = json!({"action":"setRegion","cinema":"资料馆","region":"北京市"});
    data = apply_cleanup(data, action.to_string(), 1100).unwrap();
    let action = json!({"action":"renameTitle","old":"沙丘2","target":"沙丘第二部"});
    data = apply_cleanup(data, action.to_string(), 1200).unwrap();
    let p = decode(&data);
    assert_eq!(p["posters"]["沙丘第二部|2024"]["match"]["id"], 693134);
    let rows = p["records"].to_string();
    let filter = json!({"query":"沙丘 资料馆","region":"北京市","year":2024});
    let filtered = decode(&filter_records(rows.clone(), filter.to_string()).unwrap());
    assert_eq!(filtered.as_array().unwrap().len(), 1);
    let map = decode(&viewing_map(rows).unwrap());
    let key = map
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "北京市")
        .unwrap()["cinemas"][0]["key"]
        .as_str()
        .unwrap();
    assert_eq!(p["cinemaCorrections"][key]["location"]["address"], "北京");
    let cleared = decode(
        &correct_cinema_location(data, "北京市".into(), "资料馆".into(), "null".into(), 1300)
            .unwrap(),
    );
    assert_eq!(cleared["cinemaCorrections"][key], json!({"updatedAt":1300}));
}

#[test]
fn rendered_ticket_flows_through_grounding_and_saved_aliases() {
    let fixture = decode(include_str!("../../../fixtures/ticket_ocr_grounding.json"));
    let result = decode(
        &parse_ticket_ocr(
            fixture["rendered"]["lines"].to_string(),
            "[]".into(),
            "2026-12-18".into(),
        )
        .unwrap(),
    );
    let grounded = decode(
        &ground_ticket_draft(result["draft"].to_string(), "[]".into(), "{}".into()).unwrap(),
    );
    let draft = grounded["draft"].to_string();
    let empty = json!({"id":"ticket","title":"","date":"","year":2026});
    let applied =
        decode(&apply_ticket_draft(draft, empty.to_string(), "北京".into(), false).unwrap());
    assert_eq!(
        applied["record"]["title"],
        fixture["rendered"]["expected"]["title"]
    );
    let mut edited = applied["record"].clone();
    edited["cinema"] = json!("常去的电影院");
    let aliases = learn_ticket_aliases(
        "{}".into(),
        grounded["recognized"].to_string(),
        edited.to_string(),
    )
    .unwrap();
    let remembered = decode(
        &ground_ticket_draft(
            result["draft"].to_string(),
            json!([edited]).to_string(),
            aliases,
        )
        .unwrap(),
    );
    assert_eq!(remembered["draft"]["cinema"], "常去的电影院");
    assert_eq!(remembered["cinemaNote"]["kind"], "remembered");
}
