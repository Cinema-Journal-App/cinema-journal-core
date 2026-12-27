use serde_json::{Value, json};
use std::sync::LazyLock;
use yingjian_core::{MovieRecord, api, models::rules::normalize_date, vision::*};

static BUSINESS: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../fixtures/rules_brands_stats.json")).unwrap()
});
static VISION: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../fixtures/ticket_ocr_grounding.json")).unwrap()
});

fn value(text: String) -> Value {
    serde_json::from_str(&text).unwrap()
}

#[test]
fn import_preferences_keeps_gateway_bound_to_its_key() {
    let f: Value =
        serde_json::from_str(include_str!("../../../fixtures/backup_transfer_cases.json")).unwrap();
    let f = &f["preferences"];
    let apply = |saved| {
        value(
            api::apply_preferences(f["current"].to_string(), f["imported"].to_string(), saved)
                .unwrap(),
        )
    };
    let result = apply(true);
    assert_eq!(result["keepGateway"], f["keepGateway"]);
    assert_eq!(result["settings"], f["expected"]);
    assert_eq!(result["keyChanges"], json!({"omdb":"new-omdb"}));
    let result = apply(false);
    assert_eq!(
        result["settings"]["visionCustomBaseURL"],
        f["imported"]["visionCustomBaseURL"]
    );
    assert_eq!(result["keepGateway"], false);
}

#[test]
fn featured_prioritizes_upcoming_and_wraps_year() {
    let cases = BUSINESS["featured"].as_array().unwrap();
    assert_eq!(cases.len(), 2);
    for f in cases {
        let result = value(
            api::featured(
                f["records"].to_string(),
                f["today"].as_str().unwrap().into(),
            )
            .unwrap(),
        );
        let order: Vec<_> = result
            .as_array()
            .unwrap()
            .iter()
            .map(|s| json!([s["record"]["id"], s["label"]]))
            .collect();
        assert_eq!(json!(order), f["expected"]);
    }
}

#[test]
fn viewing_map_groups_by_city_and_site() {
    let case = &BUSINESS["map"];
    let mut expected = case["expected"].clone();
    for city in expected.as_array_mut().unwrap() {
        for site in city["cinemas"].as_array_mut().unwrap() {
            let rows: Vec<MovieRecord> = serde_json::from_value(site["records"].take()).unwrap();
            site["records"] = json!(rows);
        }
    }
    let result = value(api::viewing_map(case["records"].to_string()).unwrap());
    assert_eq!(result, expected);
}

#[test]
fn place_search_url_filter_and_address() {
    let f: Value =
        serde_json::from_str(include_str!("../../../fixtures/place_search.json")).unwrap();
    let transport = api::JsonTransport {
        send: |request: String| {
            let req = value(request);
            assert_eq!(req["method"], "GET");
            assert_eq!(req["url"], f["url"]);
            Ok(json!({"status":200,"body":f["response"].to_string()}).to_string())
        },
        cancel: || false,
    };
    for (name, flag) in [("all", false), ("cities", true)] {
        let query =
            json!({"action":"places","query":f["query"],"center":f["center"],"citiesOnly":flag});
        let result = value(api::service_request(&query.to_string(), &transport).unwrap());
        let actual: Vec<yingjian_core::models::CinemaLocation> =
            serde_json::from_value(result).unwrap();
        assert_eq!(
            actual,
            serde_json::from_value::<Vec<_>>(f[name].clone()).unwrap()
        );
    }
}

#[test]
fn available_and_recommended_models() {
    let f = &VISION["models"];
    let data = f["rawIds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| json!({"id":id}))
        .collect::<Vec<_>>();
    let models = parse_models(&json!({"data":data}).to_string()).unwrap();
    assert_eq!(json!(models), f["ids"]);
    let recommended: Vec<&str> = f["recommended"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect();
    assert_eq!(json!(model_choices(&models, &recommended)), f["choices"]);
}

#[test]
fn web_ticket_text() {
    let cases = VISION["webTickets"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    for v in cases {
        let lines: Vec<OcrLine> = serde_json::from_value(v["lines"].clone()).unwrap();
        let text = v["text"].as_str().unwrap();
        let mut expected: TicketDraft = serde_json::from_value(v["expected"].clone()).unwrap();
        expected.date = normalize_date(&expected.date);
        // 固定版本的 Web 样本沿用了旧的厅名和制式规则，移动端按新版 iOS 的同一张票核对。
        if let Some(reference) = VISION["tickets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["text"] == text)
        {
            let ios: TicketDraft = serde_json::from_value(reference["expected"].clone()).unwrap();
            expected.hall = ios.hall;
            expected.special = ios.special;
        }
        let mut actual = parse_ticket_text(text, &lines, &[], "2026-12-18".parse().unwrap());
        actual.uncertain.clear();
        actual.city.clear();
        assert_eq!(actual, expected, "{text}");
    }
}

#[test]
fn poster_cache_migration_and_manual_overrides() {
    use yingjian_core::models::posters::*;
    let film: Value =
        serde_json::from_str(include_str!("../../../fixtures/film_info.json")).unwrap();
    let cache = &film["posterCache"];
    let migrated = migrate_legacy_cache(&cache["v1"]);
    assert_eq!(json!(migrated), cache["entries"]);
    let mut mixed = cache["entries"].clone();
    mixed["bad"] = json!({"match":{"title":"no id"}});
    assert_eq!(sanitize_poster_entries(&mixed), migrated);
    let f = &film["posterPatch"];
    let p = json!({"schema":3,"records":[],"posters":f["before"]});
    let auto = api::set_poster_matches(p.to_string(), f["patch"].to_string(), false, 1).unwrap();
    assert_eq!(value(auto.clone())["posters"], f["automatic"]);
    let manually =
        api::set_poster_matches(auto, f["manual"].to_string(), true, 1_780_000_000_000).unwrap();
    assert_eq!(value(manually)["posters"], f["expected"]);
    assert_eq!(
        poster_url(Some("/p1.jpg"), PosterSize::default()).as_deref(),
        Some("https://image.tmdb.org/t/p/w342/p1.jpg")
    );
    assert!(poster_url(None, PosterSize::W92).is_none());
}
