use serde_json::{Value, json};
use yingjian_core::api::*;

const SAMPLE: &str = include_str!("../../../docs/p1/sample.json");
fn parse(s: &str) -> Value {
    serde_json::from_str(s).unwrap()
}
fn search(input: &str, filter: Value) -> Value {
    parse(&search_library(input.into(), filter.to_string()).unwrap())
}
fn edit(raw: &str, action: Value, now: i64) -> String {
    apply_cleanup(raw.into(), action.to_string(), now).unwrap()
}
fn subset(titles: &[&str]) -> Value {
    let mut p = parse(SAMPLE);
    let rows = p["records"].as_array_mut().unwrap();
    rows.truncate(titles.len());
    for (r, t) in rows.iter_mut().zip(titles) {
        r["title"] = json!(t);
    }
    p
}

#[test]
fn searches_intersect_across_fields_and_only_text_suggests_cinemas() {
    let expected = parse(include_str!("../../../docs/p1/expected.json"));
    for case in expected["filters"].as_array().unwrap() {
        let result = search(SAMPLE, case["filter"].clone());
        assert_eq!(result["ids"], case["ids"]);
        assert_eq!(result["cinemas"], json!([]));
    }
    let plain = search(SAMPLE, json!({"query":"北京  万达"}));
    assert_eq!(plain["cinemas"][0]["name"], "万达影城（CBD店）");
    assert_eq!(plain["cinemas"][0]["visits"], 8);
    assert_eq!(plain["cinemas"][1]["name"], "万达影城(CBD店)");
    assert_eq!(plain["cinemas"][1]["visits"], 1);
    assert_eq!(plain["ids"].as_array().unwrap().len(), 9);
    let hit = search(
        SAMPLE,
        json!({"query":"汽笛 ５排 北京 激光","year":2026,
        "region":"北京","cinema":"万达影城（CBD店）","formatCategory":"IMAX 激光","onlyWithPhoto":true,"photoIDs":["p08"]}),
    );
    assert_eq!(hit["ids"], json!(["p08"]));
    assert_eq!(
        search(SAMPLE, json!({"onlyWithPhoto":true}))["ids"],
        json!([])
    );
}

#[test]
fn five_sorts_include_unknown_prices_and_use_currency_and_natural_numbers() {
    let mut p = subset(&["A10", "A1", "A2"]);
    for (i, (amount, currency)) in [(Some(30), "CNY"), (Some(10), "USD"), (None, "CNY")]
        .into_iter()
        .enumerate()
    {
        p["records"][i]["price"] = json!(amount);
        p["records"][i]["currency"] = json!(currency);
    }
    for (sort, ids) in [
        ("dateDesc", ["p01", "p02", "p03"]),
        ("dateAsc", ["p03", "p02", "p01"]),
        ("priceAsc", ["p01", "p02", "p03"]),
        ("priceDesc", ["p02", "p01", "p03"]),
        ("titleAsc", ["p02", "p03", "p01"]),
    ] {
        assert_eq!(
            search(&p.to_string(), json!({"sort":sort}))["ids"],
            json!(ids),
            "{sort}"
        );
    }
}

#[test]
fn manual_poster_and_text_cover_win_against_pending_results_even_if_first_year_changed() {
    let old = json!({"id":1,"title":"旧","poster":"/one.jpg","year":2020});
    let chosen = json!({"id":2,"title":"Voyage","poster":"/two.jpg","year":2022});
    let mut p = subset(&["银河", "银河", "夜色", "另一个片名"]);
    p["records"][1]["year"] = json!(2024);
    let auto = json!({"action":"matchMissing","matches":{"银河|2026":old,"夜色|2026":old,"已删除|2026":old,"另一个片名|2026":null}});
    let first = edit(
        &p.to_string(),
        json!({"action":"setPoster","title":"银河","match":chosen}),
        100,
    );
    let text = edit(
        &first,
        json!({"action":"setPoster","title":"夜色","match":null}),
        101,
    );
    let merged = edit(&text, auto, 102);
    let posters = &parse(&merged)["posters"];
    assert_eq!(posters.as_object().unwrap().len(), 3);
    assert_eq!(
        posters["银河|2024"],
        json!({"match":chosen,"updatedAt":100})
    );
    assert_eq!(posters["夜色|2026"], json!({"match":null,"updatedAt":101}));
    assert_eq!(
        posters["另一个片名|2026"],
        json!({"match":null,"updatedAt":0})
    );
    assert_eq!(posters_to_match(merged.clone()).unwrap(), "[]");
    assert_eq!(
        search(&merged, json!({"query":"voyage"}))["ids"],
        json!(["p01", "p02"])
    );
    let library = parse(&build_library(merged, "2026.12.22".into(), 0).unwrap());
    assert_eq!(library["items"][0]["posterCaption"], "Voyage · 2022 年上映");
    let items = library["items"].as_array().unwrap();
    let stamp =
        |id: &str| &items.iter().find(|r| r["record"]["id"] == id).unwrap()["posterUpdatedAt"];
    assert_eq!(stamp("p01"), 100);
    assert_eq!(stamp("p03"), 101);
    assert_eq!(stamp("p04"), 0);
    assert!(
        library["formats"]
            .as_array()
            .unwrap()
            .contains(&json!("IMAX 激光"))
    );
}

#[test]
fn preview_and_unify_keep_records_and_migrate_cover_in_one_change() {
    let source = subset(&["星际穿越", "星际 穿越", "星际 穿越", "星际穿越", "星際穿越"]);
    let matched = json!({"id":45,"title":"星际穿越","poster":"/test.jpg","year":2014});
    let data = edit(
        &source.to_string(),
        json!({"action":"matchMissing","matches":{"星际 穿越|2026":matched}}),
        120,
    );
    let desk = parse(&title_desk(data.clone(), "".into()).unwrap());
    assert_eq!(desk["fixes"][0]["reason"], "variant");
    let search = parse(&title_desk(data.clone(), " 星际穿 ".into()).unwrap());
    assert_eq!(
        search["titles"][1],
        json!({"title":"星际 穿越","count":2,"id":"p03"})
    );
    let names = json!(["星际 穿越", "星際穿越", "星际穿越"]);
    let preview = parse(
        &preview_title_change(data.clone(), names.to_string(), " 星际穿越\u{200b} ".into())
            .unwrap(),
    );
    assert_eq!(
        preview,
        json!({"target":"星际穿越","existing":2,"affected":3,"total":5})
    );
    let result = parse(&edit(
        &data,
        json!({"action":"unifyTitles","titles":names,"target":preview["target"]}),
        123,
    ));
    assert!(
        result["records"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["title"] == "星际穿越")
    );
    assert_eq!(
        result["records"][0]["updatedAt"],
        source["records"][0]["updatedAt"]
    );
    assert_eq!(result["records"][1]["updatedAt"], 123);
    assert_eq!(
        result["posters"]["星际穿越|2026"],
        json!({"match":matched,"updatedAt":123})
    );
    assert_eq!(result["tombstones"], source["tombstones"]);
}

#[test]
fn detail_card_combines_independent_caches_and_preserves_douban_fallback() {
    let fixtures = parse(include_str!("../../../fixtures/film_info.json"));
    let mut info = json!({"info":fixtures["filmInfo"]["expected"]});
    let card = |id, details: &Value| {
        parse(
            &film_card(
                "A&B".into(),
                id,
                details.to_string(),
                fixtures["ratings"]["expected"].to_string(),
            )
            .unwrap(),
        )
    };
    let v = card(157336, &info);
    assert_eq!(v["originalTitle"], "Interstellar");
    for title in ["星际穿越", "A&B"] {
        let mut named = info.clone();
        named["info"]["originalTitle"] = json!(title);
        assert_eq!(card(157336, &named)["originalTitle"], "");
    }
    assert_eq!(v["facts"], "2014 · 冒险 / 剧情 · 2 小时 49 分");
    assert_eq!(
        v["ratings"][0],
        json!({"source":"TMDB","value":"8.5","detail":"3.7 万人评分"})
    );
    assert_eq!(v["ratings"][1]["detail"], "230 万人评分");
    assert_eq!(v["ratings"][2]["value"], "73%");
    assert_eq!(v["ratings"][3]["value"], "74");
    assert!(v["douban"].as_str().unwrap().contains("tt0816692"));
    info["info"]["voteCount"] = json!(9);
    assert_eq!(card(157336, &info)["ratings"][0]["source"], "IMDb");
    let empty = card(0, &Value::Null);
    assert_eq!(empty["originalTitle"], "");
    assert_eq!(empty["ratings"], json!([]));
    assert!(empty["douban"].as_str().unwrap().contains("A%26B"));
    assert!(empty["tmdb"].is_null());
}
