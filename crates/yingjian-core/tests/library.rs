use serde_json::{Value, json};
use yingjian_core::{Error, api::*};

const SAMPLE: &str = include_str!("../../../docs/p1/sample.json");

fn decode(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap()
}
fn prepare(p: &str, draft: Value, id: &str) -> Value {
    decode(&prepare_record(p.into(), draft.to_string(), id.into()).unwrap())
}
fn apply(p: &str, action: Value, now: i64) -> Value {
    decode(&apply_record_change(p.into(), action.to_string(), now).unwrap())
}
fn data(change: &Value) -> &str {
    change["payloadJson"].as_str().unwrap()
}

#[test]
fn screen_reader_distinguishes_month_only_free_and_unknown_prices() {
    let payload = json!({"records":[
        {"id":"a","title":"重看","date":"2026.12.22","year":2026,"currency":"CNY","price":0},
        {"id":"b","title":"重看","date":"2026.07.?","year":2026},
        {"id":"c","title":"重看","date":"2025.01.01","year":2025,"currency":"HKD","price":68.5},
        {"id":"d","title":"重看","date":"2024.01.01","year":2024,"currency":"JPY","price":1600}
    ]});
    let list = decode(&build_library(payload.to_string(), "2026.12.22".into(), 0).unwrap());
    let items = &list["items"];
    assert_eq!(items[0]["spokenDate"], "2026年12月22日，周二");
    assert_eq!(items[0]["spokenPrice"], "0元");
    assert_eq!(items[1]["spokenDate"], "2026年7月，日期未记录");
    assert_eq!(items[1]["spokenPrice"], "未记录");
    assert_eq!(items[2]["spokenPrice"], "68.50港币");
    assert_eq!(items[3]["spokenPrice"], "1600日元");
    assert_eq!(items[2]["priceLabel"], "HK$68.50");
    assert!(items[0]["record"].get("spokenDate").is_none());
}

#[test]
fn matches_swift_library_for_four_refreshes() {
    let expected = decode(include_str!("../../../fixtures/library_ios.json"));
    for (seed, slides) in expected["heroes"].as_array().unwrap().iter().enumerate() {
        let library = decode(
            &build_library(
                SAMPLE.into(),
                expected["today"].as_str().unwrap().into(),
                seed as i64,
            )
            .unwrap(),
        );
        let items = library["items"].as_array().unwrap();
        assert_eq!(
            json!([
                items.len(),
                library["cinemas"].as_array().unwrap().len(),
                library["regionCount"]
            ]),
            expected["counts"]
        );
        for (row, source) in items.iter().zip(expected["items"].as_array().unwrap()) {
            for (key, val) in source.as_object().unwrap() {
                let actual = if key == "id" {
                    &row["record"]["id"]
                } else {
                    &row[key]
                };
                assert_eq!(actual, val, "{} {key}", source["id"]);
            }
        }
        let years: Vec<_> = library["sections"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                json!([
                    s["year"],
                    s["count"],
                    s["spend"].as_f64().unwrap().round() as i64
                ])
            })
            .collect();
        assert_eq!(json!(years), expected["years"]);
        let ids: Vec<_> = library["featured"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| &s["id"])
            .collect();
        assert_eq!(json!(ids), *slides);
        assert_eq!(library["sections"][0]["spendLabel"], "约 ¥914");
        assert_eq!(items[1]["print"]["primaryLogo"], "format-dolby-cinema");
        assert_eq!(items[1]["print"]["filmLogo"], "format-dolby-vision");
        assert_eq!(items[1]["print"]["dimension"], "2D");
        assert!(items[8]["priceText"].as_str().unwrap().is_empty());
        assert_eq!(items[10]["priceText"], "0");
    }
}

#[test]
fn ticket_header_is_local_and_summary_keeps_distinct_formats() {
    let input = json!({"records":[
        {"id":"1","title":"观星","date":"2026.12.30","year":2026,"format":"IMAX 2D","special":"IMAX COLA"},
        {"id":"2","title":"逐浪","date":"2026.12.24","year":2026,"format":"2D 杜比全景声","special":"杜比全景声"},
        {"id":"3","title":"风筝","date":"2026.09.?","year":2026,"format":"3D","special":"4DX"},
        {"id":"4","title":"河谷","date":"2026.01.08","year":2026,"format":"CINITY LED 3D","special":"CINITY"}
    ]});
    let library = decode(&build_library(input.to_string(), "2026.12.23".into(), 0).unwrap());
    let items = &library["items"];
    assert_eq!(items[0]["relativeDate"], "7 天后");
    assert_eq!(items[1]["relativeDate"], "明天");
    assert!(items[2]["relativeDate"].is_null());
    assert!(items[3]["relativeDate"].is_null());
    assert!(items[0]["record"].get("relativeDate").is_none());
    assert_eq!(items[0]["record"]["special"], "IMAX COLA");
    assert_eq!(items[0]["print"]["variant"], "商业激光");
    assert_eq!(items[0]["print"]["listTint"], "#2F80ED");
    assert_eq!(items[0]["print"]["merged"], true);
    assert_eq!(items[0]["print"]["primaryLogo"], "format-imax");
    assert_eq!(items[0]["print"]["dimension"], "2D");
    assert_eq!(items[1]["print"]["summarySounds"], json!([]));
    assert_eq!(
        items[1]["print"]["soundLogos"],
        json!(["format-dolby-atmos"])
    );
    assert_eq!(items[2]["print"]["merged"], false);
    assert_eq!(items[2]["print"]["hallLogo"], "format-4dx");
    assert_eq!(items[3]["print"]["primaryLogo"], "format-cinity-led");
    assert_eq!(items[3]["print"]["dimension"], "3D");
}

#[test]
fn normalize_check_and_save() {
    let form = json!({"title":"  雾港来信  ","date":"2026.12.22","priceText":"￥７８。５","cinema":"万达影城（五角场店）","note":" ","currency":"hkd"});
    let checked = prepare(SAMPLE, form, "");
    assert_eq!(checked["duplicate"]["id"], "p02");
    assert_eq!(checked["completionId"], "p02");
    let record = &checked["record"];
    assert_eq!(record["title"], "雾港来信");
    assert_eq!(record["region"], "上海");
    assert_eq!(record["price"], 78.5);
    assert_eq!(record["currency"], "HKD");
    assert_eq!(record["format"], "2D");
    assert!(record["note"].is_null());
    let saved = apply(SAMPLE, json!({"action":"save","record":record}), 100);
    let added = &decode(data(&saved))["records"][36];
    assert_eq!(added["id"], saved["id"]);
    assert_eq!(added["updatedAt"], 100);
    assert!(uuid::Uuid::parse_str(added["id"].as_str().unwrap()).is_ok());
    let month = prepare(SAMPLE, json!({"title":"晚风吹过","date":"2026.7.12"}), "");
    assert!(month["duplicate"].is_null());
    assert_eq!(month["completionId"], "p09");
    let item = prepare(
        SAMPLE,
        json!({"title":"新片","date":"2027.2.？","priceText":"0"}),
        "",
    );
    assert_eq!(item["record"]["date"], "2027.02.?");
    assert_eq!(item["record"]["price"], 0);
    for (title, date) in [(" ", "2026.01.02"), ("片", "2027.02.29")] {
        assert!(matches!(
            prepare_record(
                SAMPLE.into(),
                json!({"title":title,"date":date}).to_string(),
                "".into()
            ),
            Err(Error::InvalidFormat)
        ));
    }
}

#[test]
fn edit_does_not_bump_unchanged_time_and_delete_undo_survive_merge() {
    let with_keys = seed_api_keys(SAMPLE.into(), "tmdb".into(), "".into()).unwrap();
    let now = 1900000000000;
    let rec = &decode(&with_keys)["records"][8];
    let ready = prepare(&with_keys, rec.clone(), "p09");
    let same = apply(
        &with_keys,
        json!({"action":"save","record":ready["record"]}),
        now,
    );
    assert_eq!(same["changed"], false);
    assert_eq!(decode(data(&same)), decode(&with_keys));
    let mut edited = ready["record"].clone();
    edited["date"] = json!("2027.01.01");
    let after = apply(&with_keys, json!({"action":"save","record":edited}), now);
    let row = &decode(data(&after))["records"][8];
    assert_eq!(row["year"], 2027);
    assert_eq!(row["updatedAt"], now);
    let removed = apply(data(&after), json!({"action":"delete","id":"p09"}), now + 1);
    let reverted = apply(
        data(&removed),
        json!({"action":"undo","deletion":removed["deletion"]}),
        now + 1,
    );
    let merged =
        decode(&merge_sync_payloads(data(&removed).into(), data(&reverted).into()).unwrap());
    assert_eq!(merged["tombstones"], json!([]));
    assert_eq!(merged["records"].as_array().unwrap().len(), 36);
    let restored = merged["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "p09")
        .unwrap();
    assert_eq!(restored["updatedAt"], now + 2);
    assert_eq!(merged["apiKeys"], decode(&with_keys)["apiKeys"]);
}

#[test]
fn poster_prefers_nearest_year_but_respects_explicit_miss_and_dates_sort_by_title() {
    let p = json!({"records":[{"id":"B","title":"B","year":2026,"date":"2026.01.01"},{"id":"A","title":"A","year":2019,"date":"2026.01.01"}],
        "posters":{"A|2018":{"match":{"id":1,"title":"A"}},"A|2020":{"match":{"id":2,"title":"A"}},
            "B|2026":{"match":null},"B|2025":{"match":{"id":3,"title":"B"}}}});
    let lib = decode(&build_library(p.to_string(), "2026.01.02".into(), 0).unwrap());
    assert_eq!(lib["items"][0]["record"]["id"], "A");
    assert_eq!(lib["items"][0]["viewingYear"], 2026);
    assert_eq!(lib["items"][0]["poster"]["id"], 1);
    assert!(lib["items"][1]["poster"].is_null());
    assert_eq!(lib["sections"].as_array().unwrap().len(), 1);
    let empty = decode(&build_library("[]".into(), "2026.01.02".into(), 0).unwrap());
    assert_eq!(empty["sections"], json!([]));
    assert_eq!(empty["featured"], json!([]));
}
