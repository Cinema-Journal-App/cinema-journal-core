use serde_json::{Value, json};
use yingjian_core::{Error, api, models::*, storage::*};

const IOS: &str = include_str!("../../../fixtures/custom_fields.ios.json");

fn apply(snapshot: &str, action: Value, now: i64) -> Value {
    serde_json::from_str(
        &api::apply_record_change(snapshot.into(), action.to_string(), now).unwrap(),
    )
    .unwrap()
}

fn saved_payload(change: &Value) -> Value {
    serde_json::from_str(change["payloadJson"].as_str().unwrap()).unwrap()
}

#[test]
fn legacy_edits_keep_fields_even_when_the_host_discards_unknown_properties() {
    let original: Value =
        serde_json::from_str(&api::parse_sync_payload(IOS.into()).unwrap()).unwrap();
    let fields = &original["records"][0]["customFields"];
    let mut draft = original["records"][0].clone();
    draft.as_object_mut().unwrap().remove("customFields");
    draft["priceText"] = json!("25");
    draft["note"] = json!("只改备注");
    let mut expected = original["records"][0].clone();
    expected["note"] = draft["note"].clone();
    expected["updatedAt"] = json!(200);
    let prepare = |id: &str| -> Value {
        serde_json::from_str(
            &api::prepare_record(IOS.into(), draft.to_string(), id.into()).unwrap(),
        )
        .unwrap()
    };
    let mut record = prepare("custom-abc")["record"].clone();
    assert_eq!(record["customFields"], *fields);
    // 旧版 Kotlin 只会把认识的字段重新编码。旧版 ArkTS 直接转交整条记录。
    for strip in [false, true] {
        if strip {
            record.as_object_mut().unwrap().remove("customFields");
        }
        let saved = saved_payload(&apply(IOS, json!({"action":"save","record":record}), 200));
        assert_eq!(saved["schema"], 6);
        assert_eq!(saved["records"][0], expected);
        assert_eq!(saved["records"][1], original["records"][1]);
    }
    assert!(prepare("")["record"].get("customFields").is_none());
}

#[test]
fn omitting_fields_does_not_stamp_a_change_but_an_explicit_empty_list_clears_them() {
    let mut original: Value = serde_json::from_str(IOS).unwrap();
    let row = &mut original["records"][0];
    row.as_object_mut().unwrap().remove("customFields");
    let save = |record: &Value| apply(IOS, json!({"action":"save","record":record}), 300);
    assert_eq!(save(row)["changed"], false);
    row["customFields"] = json!([]);
    let cleared = save(row);
    assert_eq!(cleared["changed"], true);
    let payload = saved_payload(&cleared);
    assert_eq!(payload["schema"], 3);
    assert_eq!(payload["records"][0]["updatedAt"], 300);
    assert!(payload["records"][0].get("customFields").is_none());
}

#[test]
fn legacy_undo_restores_the_deleted_fields_without_storing_them_in_the_snapshot() {
    let deleted = apply(IOS, json!({"action":"delete","id":"custom-abc"}), 300);
    let after_delete = deleted["payloadJson"].as_str().unwrap();
    assert!(!after_delete.contains("customFields"));
    assert!(!after_delete.contains("小林"));
    let mut deletion = deleted["deletion"].clone();
    let fields = deletion["record"]
        .as_object_mut()
        .unwrap()
        .remove("customFields")
        .unwrap();
    let undo = |snapshot: &str, token: &Value| -> Value {
        saved_payload(&apply(
            snapshot,
            json!({"action":"undo","deletion":token}),
            400,
        ))
    };
    for (id, deleted_at) in [("another", 300), ("custom-abc", 301)] {
        let other = json!({"records":[], "tombstones":[{"id":id,"deletedAt":deleted_at}]});
        let mut token = deletion.clone();
        token["record"]["id"] = json!(id);
        token["deletedAt"] = json!(deleted_at);
        let restored = undo(&other.to_string(), &token);
        assert!(restored["records"][0].get("customFields").is_none());
    }
    let restored = undo(after_delete, &deletion);
    let row = restored["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "custom-abc")
        .unwrap();
    assert_eq!(row["customFields"], fields);
    assert_eq!(restored["schema"], 6);
    assert_eq!(row["updatedAt"], 400);
}

#[test]
fn batch_edits_preserve_omitted_fields_by_id_and_respect_explicit_removal() {
    let mut original: Value = serde_json::from_str(IOS).unwrap();
    let rows = original["records"].as_array_mut().unwrap();
    rows.reverse();
    let fields = rows[1]
        .as_object_mut()
        .unwrap()
        .remove("customFields")
        .unwrap();
    let stamp = |rows: &[Value]| -> Value {
        serde_json::from_str(
            &api::stamp_changes(IOS.into(), serde_json::to_string(rows).unwrap(), 500).unwrap(),
        )
        .unwrap()
    };
    let unchanged = stamp(rows);
    assert_eq!(unchanged["records"][1]["updatedAt"], 100);
    rows[1]["note"] = json!("只改备注");
    let edited = stamp(rows);
    assert_eq!(edited["records"][1]["customFields"], fields);
    assert_eq!(edited["records"][1]["updatedAt"], 500);
    assert!(edited["records"][0].get("customFields").is_none());
    rows[1]["customFields"] = json!([]);
    let cleared = stamp(rows);
    assert_eq!(cleared["schema"], 3);
    assert!(cleared["records"][1].get("customFields").is_none());
}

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
        saved_payload(&apply(IOS, action, 200))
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
