use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    sync::LazyLock,
};
use yingjian_core::models::{
    brands::*, cinema_location::*, cleanup::*, filter::*, format::*, name_matching::*, record::*,
    rules::*, stats::*, viewing_city::*, *,
};

static FIX: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../fixtures/rules_brands_stats.json")).unwrap()
});

fn rows(v: &Value) -> Vec<MovieRecord> {
    serde_json::from_value(v["records"].clone()).unwrap()
}
fn cases(name: &str) -> &'static [Value] {
    FIX[name].as_array().unwrap()
}
fn field<'a>(v: &'a Value, name: &str) -> &'a str {
    v[name].as_str().unwrap()
}

fn equal_json(actual: &Value, expected: &Value) {
    match (actual, expected) {
        (Value::Number(x), Value::Number(y)) => assert_eq!(x.as_f64(), y.as_f64()),
        (Value::Object(a), Value::Object(b)) => {
            assert!(a.keys().eq(b.keys()), "{a:?} vs {b:?}");
            for (k, v) in a {
                equal_json(v, &b[k]);
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len());
            for (x, y) in a.iter().zip(b) {
                equal_json(x, y);
            }
        }
        _ => assert_eq!(actual, expected),
    }
}

#[test]
fn rules_prices_and_ticket_numbers() {
    for pair in cases("dates") {
        assert_eq!(normalize_date(pair[0].as_str().unwrap()), pair[1]);
    }
    for (id, n) in FIX["tickets"].as_object().unwrap() {
        assert_eq!(ticket_number(id) as u64, n.as_u64().unwrap());
    }
    for (i, &code) in SUPPORTED_CURRENCIES.iter().enumerate() {
        assert_eq!(
            approx_cny(Some(1.), code),
            Some([1., 0.92, 0.89, 0.22, 7.1, 7.7, 0.047, 0.0052][i])
        );
    }
    assert_eq!(format_price(None, "CNY"), "—");
    assert_eq!(format_price(Some(42.), "HKD"), "HK$42");
    assert_eq!(format_price(Some(42.5), "USD"), "US$42.50");
    assert_eq!(
        ranked_values(["a", "b", "b", "c", "a", "b", ""]),
        ["b", "a", "c"]
    );
    let mut list = vec![
        MovieRecord::new("沙丘3", "2026.12.20"),
        MovieRecord::new("A", "2024.05.01"),
        MovieRecord::new("沙丘3", "2025.03.01"),
    ];
    list[0].cinema = "X".into();
    list[0].region = "广州".into();
    list[1].cinema = "X".into();
    list[1].region = "东莞".into();
    assert_eq!(learn_region_map(&list[..1])["X"], "广州");
    assert!(!learn_region_map(&list).contains_key("X"));
    let jobs = posters_to_match(&list, &[("A|2023".into(), PosterEntry::default())].into());
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].key, "沙丘3|2025");
}

#[test]
fn format_copy_hall_and_categories() {
    for v in cases("categories") {
        assert_eq!(format_category(v[0].as_str().unwrap(), v[1].as_str()), v[2]);
    }
    for v in cases("film") {
        let f = film_format(field(v, "format"));
        assert_eq!(json!(f), v["film"], "{}", v["format"]);
        assert_eq!(json!(f.color_hex()), v["color"]);
        assert_eq!(f.caption(), v["caption"]);
    }
    for v in cases("hall") {
        let h = special_hall(v["special"].as_str());
        assert_eq!(json!(h), v["hall"], "{}", v["special"]);
        assert_eq!(json!(h.map(|h| h.color_hex())), v["color"]);
    }
    for v in cases("brandDates") {
        let brand = serde_json::from_value(v[0].clone()).unwrap();
        assert_eq!(format_logo_name(brand, v[1].as_str()), v[2]);
    }
}

#[test]
fn logo_inventory_exactly_matches_all_dated_and_combination_logos() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let assets: BTreeSet<_> = fs::read_dir(dir.join("logos"))
        .unwrap()
        .map(|f| {
            let p = f.unwrap().path();
            assert!(matches!(
                p.extension().unwrap().to_str(),
                Some("png" | "svg")
            ));
            assert!(p.metadata().unwrap().len() > 0);
            p.file_stem().unwrap().to_string_lossy().into_owned()
        })
        .collect();
    let mut names = BTreeSet::new();
    for case in cases("chain") {
        let chain = cinema_chain(field(case, "cinema"));
        assert_eq!(chain, case["chain"]);
        let expected = field(case, "slug");
        assert_eq!(
            chain_logo_name(&chain, None),
            assets.contains(expected).then_some(expected)
        );
    }
    for v in cases("logos") {
        let date = v["date"].as_str();
        assert_eq!(chain_logo_name("万达", date).unwrap(), v["wanda"]);
        for &(_, name) in CINEMA_CHAINS {
            if let Some(logo) = chain_logo_name(name, date) {
                names.insert(logo.to_owned());
            }
        }
        for &brand in FormatBrand::ALL {
            let logo = format_logo_name(brand, date);
            assert_eq!(logo, v["formats"][json!(brand).as_str().unwrap()]);
            names.insert(logo.to_owned());
        }
    }
    assert_eq!(names.iter().filter(|s| s.starts_with("chain-")).count(), 31);
    let led = resolve_brands_and_format("万达影城", "CINITY LED 2D", Some("CINITY LED"), None);
    assert_eq!(led.film_logo, led.hall_logo);
    names.insert(led.film_logo.unwrap().into());
    assert_eq!(
        names.iter().filter(|s| s.starts_with("format-")).count(),
        18
    );
    assert_eq!(names, assets);
    for name in ["AppIcon", "AppIcon-Dark", "AppIcon-Tinted"] {
        let bytes = fs::read(dir.join("icon").join(format!("{name}.png"))).unwrap();
        assert_eq!(&bytes[16..24], &[0, 0, 4, 0, 0, 0, 4, 0]);
    }
}

#[test]
fn filter_fields_sort_order_photos_and_translated_title() {
    let records = serde_json::from_value::<Vec<MovieRecord>>(FIX["sample"].clone()).unwrap();
    for item in cases("filter") {
        let mut f: RecordFilter = serde_json::from_value(item["filter"].clone()).unwrap();
        f.photo_ids = ["2".into(), "4".into()].into();
        f.poster_titles.insert("1".into(), "Dune: Part Two".into());
        let ids: Vec<_> = f.apply(&records).iter().map(|r| r.id.clone()).collect();
        assert_eq!(json!(ids), item["ids"], "{f:?}");
        f.reset_constraints();
        assert_eq!(f.active_constraint_count(), 0);
        assert_eq!(f.is_active(), !f.query.is_empty());
    }
}

#[test]
fn swift_stats_and_city_visits() {
    for v in cases("stats") {
        let stats = compute_stats(&rows(v), v["year"].as_i64().map(|n| n as i32));
        equal_json(&json!(stats), &v["expected"]);
    }
    let city = &FIX["viewingCities"];
    assert_eq!(json!(viewing_cities(&rows(city))), city["expected"]);
    let empty = compute_stats(&[], None);
    assert_eq!(empty.monthly_trend.len(), 12);
    assert!(empty.busiest_day.is_none());
}

#[test]
fn stats_date_precision_and_leap_years() {
    let records = rows(&json!({"records": [
        {"id":"b","title":"B","year":2024,"date":"2024.02.29"},
        {"id":"a","title":"A","year":2024,"date":"2024.02.29"},
        {"id":"c","title":"C","year":2024,"date":"2024.04.31"},
        {"id":"d","title":"D","year":2024,"date":"2024.05.?"},
        {"id":"e","title":"E","year":2024,"date":"2024.3.2"},
        {"id":"f","title":"F","year":1900,"date":"1900.02.29"},
        {"id":"g","title":"G","year":2000,"date":"2000.02.29"},
        {"id":"h","title":"H","year":2023,"date":"2023.02.29"}
    ]}));
    let all = compute_stats(&records, None);
    assert_eq!(all.weekday_counts, [0, 0, 1, 0, 2, 0, 0]);
    assert_eq!(all.dated_count, 3);
    assert_eq!(all.unique_viewing_days, 2);
    assert_eq!(all.active_days, 0);
    assert!(all.day_record_ids.is_empty());

    let year = compute_stats(&records, Some(2024));
    assert_eq!(year.unique_viewing_days, 1);
    assert_eq!(year.dated_count, 2);
    assert_eq!(year.active_days, 3);
    assert_eq!(year.day_record_ids["2-29"], ["a", "b"]);
    assert_eq!(year.day_records["2-29"], ["A", "B"]);
}

#[test]
fn stats_price_ties_and_format_categories() {
    let records = rows(&json!({"records": [
        {"id":"c","title":"C","year":2026,"date":"2026.01.03","price":20,"format":"3D"},
        {"id":"b","title":"B","year":2026,"date":"2026.01.03","price":20,"currency":" cny ","format":"2D"},
        {"id":"a","title":"A","year":2026,"date":"2026.01.02","price":20},
        {"id":"d","title":"D","year":2026,"date":"2026.01.01","price":40,"special":"IMAX"},
        {"id":"e","title":"E","year":2026,"date":"2026.01.01","price":40,"format":"IMAX"},
        {"id":"f","title":"F","year":2026,"date":"2026.01.04","price":40}
    ]}));
    let stats = compute_stats(&records, None);
    assert_eq!(stats.special_format_count, 2);
    assert_eq!(stats.weekend_count, 3);
    let spread = stats.price_spread.unwrap();
    assert_eq!(spread.min_record_id, "b");
    assert_eq!(spread.max_record_id, "e");
    assert_eq!(spread.median, 30.);
}

#[test]
fn web_stats_partial_year_and_currency() {
    let sample = &FIX["web"];
    let records = rows(sample);
    let all = compute_stats(&records, None);
    let stats = compute_stats(&records, Some(2026));
    assert_eq!(json!(stats.day_counts), sample["days"]);
    assert_eq!(
        json!({"total":all.total_screenings,"films":all.unique_films,"regions":all.unique_regions,"cinemas":all.unique_cinemas}),
        sample["overview"]
    );
    let spends: Vec<_> = all
        .spending
        .iter()
        .map(|s| json!({"currency":s.currency,"spend":s.total,"count":s.count,"avg":s.average}))
        .collect();
    equal_json(&json!(spends), &sample["spending"]);
    let y = stats.yoy.unwrap();
    equal_json(
        &json!({"count":y.count,"prevCount":y.previous_count,"maxMonth":y.max_month,"spend":y.cny_spend,
        "prevSpend":y.previous_cny_spend,"countDelta":y.count_delta,"countPercent":y.count_percent,"spendDelta":y.spend_delta,"spendPercent":y.spend_percent}),
        &sample["yoy"],
    );
}

#[test]
fn names_and_title_cleanup() {
    let titles = &FIX["titles"];
    let posters: PosterEntries = serde_json::from_value(titles["posters"].clone()).unwrap();
    assert_eq!(
        json!(title_report(&rows(titles), &posters)),
        titles["expected"]
    );
    let venues = &FIX["mergeCinema"];
    assert_eq!(
        json!(cinema_merge_suggestions(&rows(venues))),
        venues["expected"]
    );
    let cinemas: Vec<String> = serde_json::from_value(FIX["matches"]["cinemas"].clone()).unwrap();
    let known: Vec<String> = serde_json::from_value(FIX["matches"]["titles"].clone()).unwrap();
    assert_eq!(match_title("奧德賽", &known).unwrap(), "奥德赛");
    assert_eq!(
        match_title("排球少年！！垃圾场决战", &known).unwrap(),
        "排球少年!! 垃圾场决战"
    );
    assert_eq!(
        match_cinema("万达影城（宝安店）", &cinemas, "", &BTreeMap::new()),
        NameMatch::Maybe(cinemas[3].clone())
    );
    assert_eq!(
        match_cinema(
            "万达影城（广州华南MALL店）",
            &cinemas,
            "广州",
            &[(cinemas[0].clone(), "东莞".into())].into()
        ),
        NameMatch::None
    );
    assert_eq!(
        match_hall("IMAX激光厅", &["激光IMAX厅".into()]).unwrap(),
        "激光IMAX厅"
    );
    assert!(match_hall("21号激光厅", &["12号激光厅".into()]).is_none());
    for (x, y) in [
        ("解密", "记忆"),
        ("唐人街探案2", "唐人街探案3"),
        ("孤独摇滚（上）", "孤独摇滚（下）"),
        ("奧德賽", "奥德赛"),
    ] {
        assert!(!is_likely_typo(x, y));
    }
}

#[test]
fn local_unique_match_or_no_match() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../../../fixtures/cinema_matching.json")).unwrap();
    for v in cases {
        let candidates: Vec<CinemaLocation> =
            serde_json::from_value(v["candidates"].clone()).unwrap();
        let hit = match_cinema_location(field(&v, "city"), field(&v, "cinema"), &candidates);
        equal_json(&json!(hit), &v["expected"]);
    }
    assert!(region_aliases("ＭＯＮＴＲÉＡＬ").contains(&"蒙特利尔".into()));
    assert!(region_aliases("东京都新宿区").contains(&"tokyo".into()));
}

#[test]
fn edit_moves_corrections_and_keeps_old_poster_for_sync() {
    let mut p=parse_sync_payload(r#"{"records":[{"id":"1","title":"错字","date":"2024.01.?","year":2024,"region":"广州","cinema":"旧名"}],
        "posters":{"错字|2025":{"match":{"title":"正名","id":1},"updatedAt":0}},
        "cinemaCorrections":{"广州\n旧名":{"updatedAt":1,"location":{"name":"原址","address":"","latitude":23,"longitude":113}}}}"#).unwrap();
    assert_eq!(rename_cinemas(&mut p, &["旧名".into()], " 新名 ", 20), 1);
    assert!(p.cinema_corrections["广州\n旧名"].location.is_none());
    assert_eq!(set_region(&mut p, "新名", "东莞", 30), 1);
    assert!(p.cinema_corrections["广州\n新名"].location.is_none());
    assert_eq!(
        p.cinema_corrections["东莞\n新名"]
            .location
            .as_ref()
            .unwrap()
            .name,
        "原址"
    );
    assert_eq!(set_region(&mut p, "新名", "东莞", 35), 0);
    assert_eq!(rename_title(&mut p, "错字", "正名", 40), 1);
    assert_eq!(p.posters["正名|2024"].updated_at, 40);
    assert!(p.posters.contains_key("错字|2025"));
    p.posters
        .insert("正名|2025".into(), p.posters["正名|2024"].clone());
    set_poster(&mut p, "正名", None, 50);
    assert_eq!(p.posters["正名|2024"], p.posters["正名|2025"]);
    assert_eq!(p.posters["正名|2024"].updated_at, 50);
    assert!(p.posters["正名|2024"].r#match.is_none());
}

#[test]
fn overlapping_city_aliases_do_not_cross_city_boundaries() {
    let venue = |address: &str| CinemaLocation {
        name: "万达影城".into(),
        address: address.into(),
        latitude: 1.,
        longitude: 2.,
    };
    for (wanted, other, address) in [
        ("新北", "台北", "Banqiao, New Taipei City"),
        ("东京", "京都", "東京都渋谷区"),
    ] {
        let locations = [venue(address)];
        assert_eq!(
            match_cinema_location(wanted, "万达影城", &locations),
            Some(&locations[0])
        );
        assert_eq!(match_cinema_location(other, "万达影城", &locations), None);
    }
    assert!(region_aliases("Ｎｅｗ Ｔａｉｐｅｉ Ｃｉｔｙ").contains(&"新北".into()));
    let both = [venue("New Taipei City"), venue("Taipei City")];
    assert_eq!(
        match_cinema_location("台北", "万达影城", &both),
        Some(&both[1])
    );
}

#[test]
fn shared_theme_values_match_the_design_contract() {
    let tokens: Value = serde_json::from_str(include_str!("../../../assets/tokens.json")).unwrap();
    for (name, light, dark) in [
        ("background", "#F3EEE5", "#0D0C0B"),
        ("surface", "#FFFDF8", "#1A1816"),
        ("ink", "#1C1917", "#F4F1EA"),
        ("muted", "#78716C", "#A8A29E"),
        ("accent", "#B45309", "#F59E0B"),
        ("hairline", "#1C1917", "#FFFFFF"),
    ] {
        assert_eq!(tokens["light"][name], light);
        assert_eq!(tokens["dark"][name], dark);
    }
    assert_eq!(tokens["hairlineOpacity"], 0.1);
    assert_eq!(tokens["amber"], "#F59E0B");
    assert_eq!(tokens["fontSizes"]["ticketTitle"], 19.0);
    assert_eq!(tokens["radii"]["ticket"], 20.0);
}
