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
fn new_year_presale_uses_the_screening_date() {
    let read = |text| parse_ticket_text(text, &[], &[], "2026-12-30".parse().unwrap());
    let ticket = read("下单时间 2026-12-30\n放映日期 1月1日 周五 19:30");
    assert_eq!(ticket.date, "2027.01.01");
    assert!(ticket.uncertain.contains(&TicketField::Date));
    assert_eq!(read("放映日期 2026年1月1日").date, "2026.01.01");
    assert_eq!(read("3月2日").date, "2027.03.02");
    assert_eq!(read("3月3日").date, "2026.03.03");
    assert_eq!(
        parse_ticket_text("2月29日", &[], &[], "2027-12-30".parse().unwrap()).date,
        "2028.02.29"
    );
    assert_eq!(
        parse_ticket_text("2月29日", &[], &[], "2024-12-30".parse().unwrap()).date,
        "2024.02.29"
    );
    assert!(read("2月29日").date.is_empty());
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
    assert_eq!(rows(&[line(0.), line(4.), line(8.)]).len(), 2);
}

#[test]
fn swift_ticket_text_all_fields() {
    let mixed = regex::Regex::new(r"\d+月\d+日|\d+排\d+[座号]").unwrap();
    let cases = FIX["tickets"].as_array().unwrap();
    assert_eq!(cases.len(), 93);
    for v in cases {
        let lines: Vec<OcrLine> = serde_json::from_value(v["lines"].clone()).unwrap();
        let regions: Vec<String> = serde_json::from_value(v["knownRegions"].clone()).unwrap();
        let today = v["today"].as_str().unwrap().parse().unwrap();
        let result = parse_ticket_text(v["text"].as_str().unwrap(), &lines, &regions, today);
        let mut expected: TicketDraft = serde_json::from_value(v["expected"].clone()).unwrap();
        // 无行框时，纯文本中的日期和座位可能被 Swift 并入影院名。
        if lines.is_empty() && mixed.is_match(&expected.cinema) {
            expected.cinema.clear();
        }
        assert_eq!(result, expected, "{}", v["text"]);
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
                .contains_key("东莞\n万达影城 (华南 MALL 店)|3号厅")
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
    assert_eq!(aliases.halls["\n万达影城 (华南 MALL 店)|3厅"], "3号厅");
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

fn local(text: &str) -> TicketDraft {
    parse_ticket_text(text, &[], &[], date())
}

#[test]
fn imax_type_comes_from_the_screening() {
    for kind in ["Xenon", "COLA", "XT", "GT"] {
        let label = format!("IMAX {kind}");
        assert_eq!(local(&label).special.as_deref(), Some(label.as_str()));
    }
    assert_eq!(local("示例IMAX影城\n1号厅").format, "2D");
    assert_eq!(local("IMAX 3D").special, None);
}

#[test]
fn duplicate_seats_on_english_tickets_are_removed() {
    assert_eq!(local("Seat: C-8 C-9\nSeat: C-8").seat, "C8 C9");
}

fn block(text: &str, x: f64, y: f64, height: f64) -> OcrLine {
    OcrLine {
        text: text.into(),
        x,
        y,
        width: 100.,
        height,
    }
}

#[test]
fn large_stub_does_not_join_independent_rows() {
    let lines = [
        block("3排8座", 20., 40., 30.),
        block("58.00", 150., 44., 30.),
        block("0.00", 150., 72., 30.),
        block("副券", 270., 30., 80.),
        block("放映日期：", 20., 140., 25.),
        block("副券", 270., 140., 25.),
        block("20261004", 20., 172., 25.),
    ];
    let ticket = parse_ticket_ocr(&lines, &[], date());
    assert!(ticket.full_text.starts_with("3排8座 58.00"));
    assert_eq!(ticket.draft.price, Some(58.));
    assert!(ticket.draft.uncertain.contains(&TicketField::Price));
    assert_eq!(ticket.draft.date, "2026.10.04");
}

#[test]
fn faint_titles_on_the_main_ticket_and_stub() {
    for (caption, title) in [
        ("|片名：雾港来信2（杜比视界 2D）", "雾港来信2"),
        ("社比视界3D-山海之间：夏", "山海之间：夏"),
        ("夏日终曲(...", "夏日终曲"),
    ] {
        let lines = [
            block("团体票", 0., 10., 44.),
            block("爆米花套餐", 0., 70., 46.),
            block("2D）（英语）", 0., 125., 24.),
            block(caption, 0., 170., 24.),
        ];
        assert_eq!(parse_ticket_ocr(&lines, &[], date()).draft.title, title);
    }
}

#[test]
fn explicit_format_and_currency_update_only_the_intended_fields() {
    let mut r = MovieRecord {
        format: "IMAX 3D".into(),
        currency: "HKD".into(),
        ..MovieRecord::new("星海归途", "2026.10.04")
    };
    let missing = local("影厅 5号厅");
    assert_eq!(missing.apply(&mut r, "", false), [TicketField::Hall].into());
    assert_eq!(r.format, "IMAX 3D");
    assert_eq!(r.currency, "HKD");
    assert_eq!(
        review(json!(missing), Value::Null, json!([]), json!({}))["fields"],
        json!({"hall":"5号厅"})
    );
    let explicit = local("制式 2D\n实付 ¥75");
    assert_eq!(
        review(json!(explicit), Value::Null, json!([]), json!({}))["fields"]["format"],
        "2D"
    );
    r.price = Some(75.);
    assert!(explicit.apply(&mut r, "", true).is_empty());
    assert_eq!(
        explicit.apply(&mut r, "", false),
        [TicketField::Format, TicketField::Currency].into()
    );
    assert_eq!(r.currency, "CNY");
}

#[test]
fn deskew_uses_aligned_boxes_and_keeps_known_venue_spelling() {
    let both = json!({
        "original":["英皇电影城-星河店", "片名：夏日终曲"],
        "aligned":[block("英垦电影城-星河店",10.,20.,20.),block("3号厅 6排8号",10.,80.,20.)]
    });
    let parsed: Value = serde_json::from_str(
        &yingjian_core::api::parse_ticket_ocr(both.to_string(), "[]".into(), "2026-12-18".into())
            .unwrap(),
    )
    .unwrap();
    assert_eq!(parsed["draft"]["cinema"], "英皇电影城-星河店");
    assert_eq!(parsed["fullText"], "英皇电影城-星河店\n3号厅 6排8号");
}

#[test]
fn rotated_ticket_keeps_the_seat_only_seen_on_the_first_pass() {
    let input = json!({
        "original":["House: House 7", "Seat: E-3", "Date: 08/05/2826"],
        "aligned":[block("Movie: Summer Light",0.,10.,28.),
                   block("House: House8",0.,50.,18.),block("Date: 08/05/2026",0.,80.,18.)]
    });
    let result: Value = serde_json::from_str(
        &yingjian_core::api::parse_ticket_ocr(input.to_string(), "[]".into(), "2026-12-18".into())
            .unwrap(),
    )
    .unwrap();
    let draft = &result["draft"];
    assert_eq!(draft["date"], "2026.05.08");
    assert_eq!(draft["hall"], "House 8");
    assert_eq!(draft["seat"], "E3");
    assert!(!result["fullText"].as_str().unwrap().contains("2826"));
}

#[test]
fn blurred_receipt_uses_the_duplicate_amount_and_keeps_fee_columns_separate() {
    assert_eq!(local("票价: 42 50元\n副券 |42.50元").price, Some(42.5));
    assert_eq!(local("票价 42 50元\n服务费 3元").price, None);
    assert_eq!(local("3排6座 65. 00\n0.00").price, Some(65.));
    assert_eq!(local("票价 Y56").price, Some(56.));
    assert_eq!(local("票价\n\\56").price, Some(56.));
    assert_eq!(local("优惠金额 6元\n票价 —\n服务费 ¥5").price, None);
}

#[test]
fn blurred_format_labels_do_not_turn_into_cinema_names() {
    let d = local("社比视界3D-夏日终曲\n7号杜社比影院 4K");
    assert_eq!(d.hall, "7号杜比影院");
    assert_eq!(d.cinema, "");
    assert_eq!(d.format, "杜比视界 3D");
    assert_eq!(
        local("IMAX 激数光\n影厅 IMAX厅").special.as_deref(),
        Some("IMAX 激光")
    );
}

#[test]
fn combined_date_and_seat_are_not_part_of_the_venue() {
    for text in ["2026年12月1日 海滨影城", "4排12座 5排2座 海滨影城"] {
        assert!(local(text).cinema.is_empty());
    }
    assert_eq!(local("B万达影城（海滨店）").cinema, "万达影城（海滨店）");
    assert_eq!(local("123排20号").seat, "");
}

#[test]
fn same_name_ticket_uses_only_its_city_for_hall_and_special() {
    let rows = json!([
        {"id":"1","title":"河岸","date":"2026.04.01","year":2026,"region":"北京","cinema":"城市影院","hall":"3号厅","special":"IMAX"},
        {"id":"2","title":"长夜","date":"2026.05.01","year":2026,"region":"北京","cinema":"城市影院","hall":"3号厅","special":"IMAX"},
        {"id":"3","title":"星海","date":"2026.06.01","year":2026,"region":"上海","cinema":"城市影院","hall":"3厅","special":"杜比影院"}
    ]);
    let aliases = json!({"halls":{"城市影院|3厅":"3号厅"}});
    for (city, hall, special) in [
        ("北京", "3号厅", json!("IMAX")),
        ("上海", "3厅", json!("杜比影院")),
        ("", "3厅", Value::Null),
        ("南京", "3厅", Value::Null),
    ] {
        let result = review(
            json!({"cinema":"城市影院","city":city,"hall":"3厅"}),
            Value::Null,
            rows.clone(),
            aliases.clone(),
        );
        assert_eq!(result["region"], city);
        assert_eq!(result["draft"]["hall"], hall);
        assert_eq!(result["draft"]["special"], special);
    }
    let away = review(
        json!({"title":"河岸","date":"2026.04.01","cinema":"城市影院","city":"上海","seat":"B2"}),
        Value::Null,
        rows.clone(),
        json!({}),
    );
    assert!(away["completion"].is_null());
    let mut aliases = TicketAliases::default();
    let raw = TicketDraft {
        cinema: "城市影院".into(),
        hall: "误识".into(),
        ..Default::default()
    };
    for row in [&rows[0], &rows[2]] {
        assert!(aliases.learn(&raw, &serde_json::from_value(row.clone()).unwrap()));
    }
    for (city, expected) in [("北京", "3号厅"), ("上海", "3厅"), ("", "误识")] {
        let result = review(
            json!({"cinema":"城市影院","city":city,"hall":"误识"}),
            Value::Null,
            rows.clone(),
            json!(aliases),
        );
        assert_eq!(result["draft"]["hall"], expected);
    }
}

#[test]
fn ticket_cinema_corrections_are_scoped_to_the_printed_city() {
    let mut aliases = TicketAliases::default();
    let mut rows = Vec::new();
    for (city, name) in [("北京", "北城影城"), ("上海", "南城影城")] {
        let record = MovieRecord {
            cinema: name.into(),
            region: city.into(),
            ..MovieRecord::new("归途", "2026.04.05")
        };
        let scan = TicketDraft {
            cinema: "城市剧院".into(),
            city: city.into(),
            ..Default::default()
        };
        assert!(aliases.learn(&scan, &record));
        rows.push(record);
    }
    for (city, name) in [("北京", "北城影城"), ("上海", "南城影城"), ("", "城市剧院")]
    {
        let read = review(
            json!({"cinema":"城市剧院","city":city}),
            Value::Null,
            json!(rows),
            json!(aliases),
        );
        assert_eq!(read["draft"]["cinema"], name);
    }
}
