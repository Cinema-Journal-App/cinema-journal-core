use serde_json::{Value, json};
use std::sync::LazyLock;
use yingjian_core::{MovieRecord, vision::*};

static FIX: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../fixtures/ticket_ocr_grounding.json")).unwrap()
});
fn date() -> chrono::NaiveDate {
    "2026-12-18".parse().unwrap()
}

#[test]
fn swift_ocr_lines_and_rendered_ticket() {
    for name in ["layout", "rendered"] {
        let v = &FIX[name];
        let mut lines: Vec<OcrLine> = serde_json::from_value(v["lines"].clone()).unwrap();
        lines.reverse();
        let p = parse_ticket_ocr(&lines, &[], date());
        assert_eq!(p.full_text, v["text"]);
        if name == "rendered" {
            assert_eq!(
                p.draft,
                serde_json::from_value(v["expected"].clone()).unwrap()
            );
        }
    }
    let line = |y| OcrLine {
        x: 0.,
        y,
        width: 10.,
        height: 10.,
        text: "A".into(),
    };
    assert_eq!(rows(&[line(0.), line(5.)]).len(), 2);
    assert_eq!(rows(&[line(0.), line(4.), line(8.)]).len(), 1);
}

#[test]
fn swift_ticket_text_all_fields() {
    for v in FIX["tickets"].as_array().unwrap() {
        let lines: Vec<OcrLine> = serde_json::from_value(v["lines"].clone()).unwrap();
        let regions: Vec<String> = serde_json::from_value(v["knownRegions"].clone()).unwrap();
        let today = v["today"].as_str().unwrap().parse().unwrap();
        let result = parse_ticket_text(v["text"].as_str().unwrap(), &lines, &regions, today);
        assert_eq!(
            result,
            serde_json::from_value(v["expected"].clone()).unwrap(),
            "{}",
            v["text"]
        );
    }
}
#[test]
fn history_and_aliases_preserve_recognized_text() {
    for v in FIX["ground"].as_array().unwrap() {
        let records: Vec<MovieRecord> = serde_json::from_value(v["records"].clone()).unwrap();
        let aliases = serde_json::from_value(v["aliases"].clone()).unwrap();
        let scanned = serde_json::from_value(v["draft"].clone()).unwrap();
        let known = KnownNames::from_records(&records);
        let out = ground_ticket_draft(scanned, &known, &aliases);
        assert_eq!(json!(out), v["expected"]);
        assert!(
            !known
                .special_by_hall
                .contains_key("万达影城 (华南 MALL 店)|3号厅")
        );
    }
}
#[test]
fn learn_forget_and_fill_only_gaps() {
    use TicketField::*;
    let draft = TicketDraft {
        title: "星海归逢".into(),
        cinema: "WANDA CINEMA 华南".into(),
        hall: "3厅".into(),
        date: "2026.12.20".into(),
        seat: "7排8座".into(),
        format: "IMAX 2D".into(),
        price: Some(45.),
        currency: "HKD".into(),
        ..Default::default()
    };
    let mut saved = MovieRecord {
        cinema: "万达影城 (华南 MALL 店)".into(),
        hall: "3号厅".into(),
        ..MovieRecord::new("星海归途", "2026.12.20")
    };
    let mut aliases = TicketAliases::default();
    assert!(aliases.learn(&draft, &saved));
    assert_eq!(aliases.titles["星海归逢"], saved.title);
    assert_eq!(aliases.halls["万达影城 (华南 MALL 店)|3厅"], "3号厅");
    saved.title.clone_from(&draft.title);
    assert!(aliases.learn(&draft, &saved));
    assert!(!aliases.learn(&draft, &saved));
    assert!(aliases.titles.is_empty() && !aliases.cinemas.is_empty());
    let mut planned = MovieRecord {
        format: "2D".into(),
        cinema: "已有影院".into(),
        region: "深圳".into(),
        ..MovieRecord::new("星海归途", "2026.12.?")
    };
    let changed = draft.apply(&mut planned, "东莞", true);
    assert_eq!(changed, [Date, Hall, Seat, Format, Price, Currency].into());
    assert_eq!(planned.cinema, "已有影院");
    assert_eq!(planned.region, "深圳");
    assert!(draft.apply(&mut planned, "东莞", true).is_empty());
    let mut ai = TicketDraft::default();
    ai.fill_missing_core_fields(&draft);
    assert!(ai.price.is_none() && ai.hall.is_empty());
    assert_eq!(ai.uncertain, [Title, Date, Cinema].into());
    ai.fill_gaps(&draft);
    assert_eq!(ai.price, Some(45.));
    assert!(ai.uncertain.contains(&Price));
}

fn review(local: Value, cloud: Value, records: Value, aliases: Value) -> Value {
    let resolved = yingjian_core::api::resolve_ticket_draft(
        local.to_string(),
        cloud.to_string(),
        records.to_string(),
        aliases.to_string(),
    )
    .unwrap();
    serde_json::from_str(&resolved).unwrap()
}

#[test]
fn cloud_keeps_deliberate_blanks_and_marks_only_local_repairs() {
    let local = json!({"title":"晚风吹过", "date":"2026.07.18", "cinema":"南城影城", "hall":"3号厅", "price":37.5, "special":"IMAX", "note":"测试"});
    let cloud = json!({"title":"晚风吹过", "date":"2026.02.30", "seat":"A9"});
    let result = review(local.clone(), cloud, json!([]), json!({}));
    assert_eq!(result["source"], "cloud");
    assert_eq!(
        result["fields"],
        json!({"title":"晚风吹过","date":"2026.07.18","cinema":"南城影城","seat":"A9"})
    );
    assert_eq!(result["doubtful"], json!(["cinema", "date"]));
    assert_eq!(result["recognized"]["price"], Value::Null);
    for missing in [Value::Null, json!({})] {
        let back = review(local.clone(), missing, json!([]), json!({}));
        assert_eq!(back["source"], "local");
        assert_eq!(back["fields"]["priceText"], "37.5");
    }
    let none = review(Value::Null, Value::Null, json!([]), json!({}));
    assert_eq!(none["fields"], json!({}));
}

#[test]
fn exact_screening_wins_over_p09_and_only_missing_fields_are_filled() {
    let mut rows = serde_json::from_str::<Value>(include_str!("../../../docs/p1/sample.json"))
        .unwrap()["records"]
        .take();
    let local = json!({"title":"晚风吹过","date":"2026.07.18","cinema":"南城影城","city":"东莞","seat":"6排9座","price":68,"currency":"HKD"});
    let result = review(local.clone(), Value::Null, rows.clone(), json!({}));
    let completion = &result["completion"];
    assert_eq!(completion["original"]["id"], "p09");
    assert_eq!(
        completion["fields"],
        json!({"date":"2026.07.18","cinema":"南城影城","region":"东莞","seat":"6排9座","priceText":"68","currency":"HKD"})
    );
    rows.as_array_mut().unwrap().push(json!({"id":"exact","title":"晚风吹过","date":"2026.7.18","cinema":"另一影院","price":10,"year":2026}));
    let exact = review(local, Value::Null, rows.clone(), json!({}));
    assert_eq!(exact["completion"]["original"]["id"], "exact");
    assert_eq!(
        exact["completion"]["fields"],
        json!({"seat":"6排9座","region":"东莞"})
    );
    let again = review(
        json!({"title":"晚风吹过","date":"2026.08.18"}),
        Value::Null,
        rows,
        json!({}),
    );
    assert_eq!(again["rewatch"], 3); // p09、p33 和新增的同日场次
    assert!(again["completion"].is_null());
}

#[test]
fn alias_learning_uses_the_ticket_spelling_before_grounding() {
    let input =
        json!({"title":"星海归逢","cinema":"A电影院","hall":"3厅","uncertain":["title","cinema"]});
    let saved = json!({"id":"existing","title":"星海归途","cinema":"南城影城","hall":"3号厅","date":"2026.07.18","region":"东莞","special":"IMAX","year":2026});
    let aliases =
        yingjian_core::api::learn_ticket_aliases("{}".into(), input.to_string(), saved.to_string())
            .unwrap();
    let r = review(
        input,
        Value::Null,
        json!([saved]),
        serde_json::from_str(&aliases).unwrap(),
    );
    assert_eq!(
        r["fields"],
        json!({"title":"星海归途","cinema":"南城影城","hall":"3号厅","region":"东莞","special":"IMAX"})
    );
    assert_eq!(
        r["cinemaNote"],
        json!({"kind":"remembered","name":"A电影院"})
    );
    assert_eq!(r["recognized"]["title"], "星海归逢");
    assert_eq!(r["doubtful"], json!(["special"]));
    assert_eq!(r["rememberedSpecial"], true);
    assert!(r["completion"].is_null());
}
