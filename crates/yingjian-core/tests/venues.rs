use serde_json::{Value, json};
use yingjian_core::api::*;

const SAMPLE: &str = include_str!("../../../docs/p1/sample.json");
const CBD: &str = "万达影城（CBD店）";
const OTHER: &str = "万达影城(CBD店)";
const NOW: i64 = 1800000000000;
fn read(input: &str) -> Value {
    serde_json::from_str(input).unwrap()
}
fn list(s: &str, filters: Value) -> Value {
    read(&cinema_desk(s.into(), filters.to_string()).unwrap())
}
fn point(name: &str) -> Value {
    json!({"name":name,"address":"建国路","latitude":39.909,"longitude":116.475})
}
fn pin(s: &str, name: &str, location: Value, time: i64) -> String {
    correct_cinema_location(
        s.into(),
        "北京".into(),
        name.into(),
        location.to_string(),
        time,
    )
    .unwrap()
}
fn mixed() -> String {
    let mut data = read(SAMPLE);
    for i in [0, 17] {
        let mut r = data["records"][i].clone();
        r["region"] = json!("上海");
        r["id"] = json!(format!("s{i}"));
        data["records"].as_array_mut().unwrap().push(r);
    }
    data.to_string()
}
#[test]
fn overview_counts_real_venues_and_keeps_incomplete_visits_accessible() {
    let c = list(SAMPLE, json!({}));
    assert_eq!(
        (c["count"].as_i64(), c["chainCount"].as_i64()),
        (Some(11), Some(9))
    );
    let cities = c["cities"].as_array().unwrap();
    assert_eq!(cities.len(), 8);
    assert!(cities.iter().all(|v| v["center"]["latitude"].is_number()));
    assert_eq!(
        cities
            .iter()
            .map(|c| c["visits"].as_u64().unwrap())
            .sum::<u64>(),
        35
    );
    assert_eq!(cities[0]["visits"], 14);
    let v = &c["venues"][0];
    assert_eq!(v["key"], format!("北京\n{CBD}"));
    assert_eq!(v["firstDate"], "2022.11.17");
    assert_eq!(v["lastDate"], "2026.12.25");
    assert_eq!(v["spend"], "¥544");
    assert_eq!(v["ids"].as_array().unwrap().len(), 8);
    assert_eq!(
        v["formats"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["count"].as_u64().unwrap())
            .sum::<u64>(),
        8
    );
    let groups = c["groups"].as_array().unwrap();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0]["label"], "11 家影院");
    assert_eq!(groups[0]["visits"], 35);
    assert_eq!(groups[1]["label"], "没填影院");
    assert_eq!(groups[1]["visits"], 1);
    assert_eq!(
        c["venues"].as_array().unwrap().last().unwrap()["ids"],
        json!(["p09"])
    );
    let filtered = list(
        SAMPLE,
        json!({"query":"ｃｂｄ","region":"北京","chain":v["chain"],"sort":"recent"}),
    );
    assert_eq!(filtered["groups"][0]["visits"], 9);
    assert_eq!(filtered["groups"][0]["keys"][0], v["key"]);
    assert_eq!(
        list(SAMPLE, json!({"query":"深圳","region":"北京"}))["groups"],
        json!([])
    );
}

#[test]
fn overview_ranks_cinemas_across_cities_before_and_after_chain_filtering() {
    let mut data = read(SAMPLE);
    let mut records = Vec::new();
    for (city, name, visits, date) in [
        ("北京", "万达影城（西单店）", 2, "2026.12.18"),
        ("上海", "万达影城（五角场店）", 4, "2026.12.22"),
        ("北京", CBD, 5, "2026.12.20"),
        ("上海", "上海影城", 3, "2026.12.25"),
        ("", "万达影城（中心店）", 3, "2026.12.19"),
    ] {
        for _ in 0..visits {
            let mut r = data["records"][0].clone();
            r["id"] = json!(format!("r{}", records.len()));
            r["region"] = json!(city);
            r["cinema"] = json!(name);
            r["date"] = json!(date);
            records.push(r);
        }
    }
    data["records"] = json!(records);
    let input = data.to_string();
    let beijing = format!("北京\n{CBD}");
    let shanghai = "上海\n万达影城（五角场店）";
    let other = "上海\n上海影城";
    let unassigned = "\n万达影城（中心店）";
    let xidan = "北京\n万达影城（西单店）";
    let ordered = |filters| {
        let desk = list(&input, filters);
        assert_eq!(desk["groups"].as_array().unwrap().len(), 1);
        desk["groups"][0]["keys"].clone()
    };
    assert_eq!(
        ordered(json!({})),
        json!([beijing, shanghai, other, unassigned, xidan])
    );
    assert_eq!(
        ordered(json!({"chain":"万达", "sort":"visits"})),
        json!([beijing, shanghai, unassigned, xidan])
    );
    assert_eq!(
        ordered(json!({"chain":"万达", "sort":"recent"})),
        json!([shanghai, beijing, unassigned, xidan])
    );
    assert_eq!(
        ordered(json!({"chain":"万达", "sort":"name"})),
        json!([shanghai, xidan, unassigned, beijing])
    );
    assert_eq!(
        ordered(json!({"query":"万达"})),
        json!([beijing, shanghai, unassigned, xidan])
    );
    assert_eq!(
        ordered(json!({"chain":"万达", "region":"北京"})),
        json!([beijing, xidan])
    );
    assert_eq!(ordered(json!({"region":""})), json!([unassigned]));
}

#[test]
fn merges_only_selected_city_and_preserves_target_pin_and_other_ignores() {
    let input = pin(
        &pin(&mixed(), OTHER, point("旧址"), NOW - 2),
        CBD,
        point("保留"),
        NOW - 1,
    );
    let old = list(&input, json!({}));
    let ignored = &old["proposals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["region"] == "上海")
        .unwrap()["id"];
    let action = json!({"action":"changeCinema","city":"北京","region":"北京","names":[CBD,OTHER],"target":CBD});
    let preview = read(&preview_cinema_change(input.clone(), action.to_string()).unwrap());
    assert_eq!(preview["ids"], json!(["p18"]));
    assert_eq!(preview["total"], 9);
    assert_eq!(preview["existing"], 8);
    assert_eq!(preview["movesLocation"], true);
    assert_eq!(preview["keepsLocation"], true);
    let saved = apply_cleanup(input.clone(), action.to_string(), NOW).unwrap();
    let merged = merge_sync_payloads(input, saved).unwrap();
    let c = list(&merged, json!({}));
    assert_eq!(c["venues"][0]["correction"], point("保留"));
    assert_eq!(c["venues"][0]["ids"].as_array().unwrap().len(), 9);
    assert!(
        c["proposals"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| &x["id"] == ignored)
    );
    let tombstone = &read(&merged)["cinemaCorrections"][format!("北京\n{OTHER}")];
    assert!(tombstone["location"].is_null());
    assert_eq!(tombstone["updatedAt"], NOW);
    let hits = read(&search_library(merged, json!({"query":"CBD"}).to_string()).unwrap());
    assert_eq!(hits["cinemas"].as_array().unwrap().len(), 3);
    assert_eq!(hits["cinemas"][0]["visits"], 9);
}

#[test]
fn moving_city_migrates_manual_point_and_reset_wins_sync() {
    let input = pin(&mixed(), CBD, point("手选"), NOW - 2);
    let edit = json!({"action":"changeCinema","city":"北京","region":"天津","names":[CBD],"target":" 万博影城 "});
    let p = read(&preview_cinema_change(input.clone(), edit.to_string()).unwrap());
    assert_eq!(p["ids"].as_array().unwrap().len(), 8);
    assert_eq!(p["key"], "天津\n万博影城");
    let saved = apply_cleanup(input.clone(), edit.to_string(), NOW).unwrap();
    let before = merge_sync_payloads(saved, input).unwrap();
    let b = read(&export_full_backup(before.clone(), "{}".into()).unwrap());
    assert_eq!(
        b["cinemaCorrections"]["天津\n万博影城"]["location"],
        point("手选")
    );
    assert_eq!(b["schema"], 4);
    let after = correct_cinema_location(
        before.clone(),
        "天津".into(),
        "万博影城".into(),
        "null".into(),
        NOW + 1,
    )
    .unwrap();
    let synced = merge_sync_payloads(before, after).unwrap();
    assert!(list(&synced, json!({}))["venues"][0]["correction"].is_null());
    assert_eq!(
        read(&synced)["cinemaCorrections"]["天津\n万博影城"]["updatedAt"],
        NOW + 1
    );
}

#[test]
fn only_beijing_changes_coordinate_system_in_the_four_city_set() {
    let controls = read(include_str!("../../../docs/p1.1/controls/cinemas.json"));
    for row in controls.as_array().unwrap() {
        let (lat, lon) = (
            row["latitude"].as_f64().unwrap(),
            row["longitude"].as_f64().unwrap(),
        );
        let displayed = read(&wgs84_to_gcj02(lat, lon).unwrap());
        let (y, x) = (
            displayed["latitude"].as_f64().unwrap(),
            displayed["longitude"].as_f64().unwrap(),
        );
        assert_eq!(lon != x, row["city"] == "北京");
        let wgs = read(&gcj02_to_wgs84(y, x).unwrap());
        assert!((wgs["latitude"].as_f64().unwrap() - lat).abs() < 1e-6);
        assert!((wgs["longitude"].as_f64().unwrap() - lon).abs() < 1e-6);
    }
}

#[test]
fn venue_tags_keep_original_counts_and_print_variant_dimension_and_sound() {
    let mut data = read(SAMPLE);
    data["records"].as_array_mut().unwrap().truncate(2);
    for (i, movie) in data["records"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        movie["cinema"] = json!(CBD);
        movie["region"] = json!("北京");
        movie["special"] = json!("IMAX GT");
        movie["format"] = json!(["IMAX3D Dolby Atmos", "CINITY LED 2D"][i]);
    }
    let desk = list(&data.to_string(), json!({}));
    let cinema = &desk["venues"][0];
    let hall = &cinema["specials"][0];
    assert_eq!(hall["label"], "IMAX GT");
    assert_eq!(hall["count"], 2);
    assert_eq!(hall["caption"], "GT 激光");
    assert_eq!(hall["tint"], "#56CCF2");
    let formats = cinema["formats"].as_array().unwrap();
    let imax = formats.iter().find(|f| f["logo"] == "format-imax").unwrap();
    assert_eq!(imax["caption"], "3D");
    assert_eq!(
        imax["sounds"],
        json!([{"logo":"format-dolby-atmos","tint":"#8B5CF6"}])
    );
    let led = formats
        .iter()
        .find(|f| f["logo"] == "format-cinity-led")
        .unwrap();
    assert_eq!(led["caption"], "2D");
}
