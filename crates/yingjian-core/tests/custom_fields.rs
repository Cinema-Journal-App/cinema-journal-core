use serde_json::{Value, json};
use yingjian_core::{Error, api, models::*, storage::*};

const IOS: &str = include_str!("../../../fixtures/custom_fields.ios.json");

#[test]
fn ios_fields_survive_native_library_storage_and_transfer() {
    let mut p = parse_sync_payload(IOS).unwrap();
    let rows = &p.records;
    let fields = &rows[0].custom_fields;
    assert_eq!(fields.len(), 3);
    assert_eq!(fields[0].name, fields[2].name);
    assert_eq!(fields[1].value, "VIP, \"双人\"\n特典 / 🎟️");
    assert_eq!(p.required_schema(), 6);
    let lib: Value =
        serde_json::from_str(&api::build_library(IOS.into(), "2027.01.01".into(), 1).unwrap())
            .unwrap();
    assert_eq!(lib["customFieldNames"], json!(["同行人", "票类"]));
    let results = filter::RecordFilter {
        query: "同行人 Yui 2027".into(),
        ..Default::default()
    }
    .apply(rows);
    assert_eq!(results, vec![&rows[0]]);
    assert_eq!(
        parse_json(&export_json(rows).unwrap()).unwrap().records,
        *rows
    );
    let csv = export_csv(rows).unwrap();
    assert!(csv.lines().next().unwrap().ends_with(",自定义栏"));
    let imported = parse_csv(&csv).unwrap();
    assert_eq!(imported.records[0].custom_fields, *fields);
    assert!(imported.records[1].custom_fields.is_empty());
    p.seed_api_keys("local", "");
    let backup = export_full_backup(&p, None, None).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&backup).unwrap()["schema"], 6);
    assert!(!backup.contains("apiKeys"));
    assert_eq!(parse_json(&backup).unwrap().records, p.records);
    let dir = tempfile::tempdir().unwrap();
    let store = LocalStore::new(dir.path()).unwrap();
    store.save(&p).unwrap();
    let restored = store.load(false, "", "").unwrap();
    assert_eq!(restored.required_schema(), 6);
    assert_eq!(restored.records, p.records);
    assert!(restored.api_keys.is_none());
}

#[test]
fn prepare_edit_clear_and_reject_incomplete_values() {
    let mut draft = json!({"title":"花样年华","date":"2027.01.05","customFields":[
        {"name":" 票类 ","value":" 会员票\n"},{"name":"","value":" "}]});
    let prepared = |d: &Value| api::prepare_record(IOS.into(), d.to_string(), "custom-abc".into());
    let save = |d: &Value| {
        let data: Value = serde_json::from_str(&prepared(d).unwrap()).unwrap();
        let action = json!({"action":"save","record":data["record"]});
        let changed: Value = serde_json::from_str(
            &api::apply_record_change(IOS.into(), action.to_string(), 200).unwrap(),
        )
        .unwrap();
        serde_json::from_str::<Value>(changed["payloadJson"].as_str().unwrap()).unwrap()
    };
    let edited = save(&draft);
    assert_eq!(
        edited["records"][0]["customFields"],
        json!([{"name":"票类","value":"会员票"}])
    );
    assert_eq!(edited["records"][0]["updatedAt"], 200);
    assert_eq!(edited["schema"], 6);
    draft["customFields"] = json!([]);
    let cleared = save(&draft);
    assert!(cleared["records"][0].get("customFields").is_none());
    assert_eq!(cleared["schema"], 3);
    draft["customFields"] = json!([{"name":"票类","value":"  "}]);
    assert!(matches!(prepared(&draft), Err(Error::InvalidFormat)));
    assert!(parse_json(&json!([draft]).to_string()).is_err());
    assert!(parse_csv("影片,自定义栏\n花样年华,票类").is_err());
}
