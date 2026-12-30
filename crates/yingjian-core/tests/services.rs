use chrono::NaiveDate;
use serde_json::{Value, json};
use std::cell::RefCell;
use yingjian_core::{
    Error, HttpError, HttpRequest, HttpResponse, HttpTransport, tmdb::*, vision::*,
};

fn ticket_vectors() -> Value {
    serde_json::from_str(include_str!("../../../fixtures/ticket_ocr_grounding.json")).unwrap()
}
fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 17).unwrap()
}

#[derive(Default)]
struct Mock {
    requests: RefCell<Vec<HttpRequest>>,
    responses: RefCell<std::collections::VecDeque<HttpResponse>>,
}
impl Mock {
    fn reply(&self, status: u16, body: impl Into<String>) {
        self.responses.borrow_mut().push_back(HttpResponse {
            status,
            body: body.into(),
            ..Default::default()
        })
    }
}
impl HttpTransport for Mock {
    fn send(&self, request: HttpRequest) -> Result<HttpResponse, HttpError> {
        self.requests.borrow_mut().push(request);
        Ok(self
            .responses
            .borrow_mut()
            .pop_front()
            .expect("unexpected HTTP request"))
    }
}

#[test]
fn golden_provider_requests_include_image_and_ocr_hint() {
    let fixtures = ticket_vectors();
    let prompts = &fixtures["prompts"];
    let hint = prompts["ocr"].as_str().unwrap();
    assert_eq!(prompt(today(), "\n "), prompts["plain"]);
    assert_eq!(prompt(today(), hint), prompts["hinted"]);
    assert_eq!(PROVIDERS.len(), 7);
    for mut vector in fixtures["providers"].as_array().unwrap().clone() {
        let id = vector["id"].as_str().unwrap().to_owned();
        let p = provider(&id);
        let config = VisionConfig {
            provider: id,
            api_key: " key ".into(),
            model: if p.is_custom {
                "custom-vl".into()
            } else {
                String::new()
            },
            base_url: p
                .is_custom
                .then(|| format!(" {}/CHAT/Completions/ ", p.base_url)),
        };
        assert!(config.is_configured());
        let req = config.build_vlm_request("/9g=", hint, today()).unwrap();
        assert_eq!(req.url, vector["url"]);
        assert_eq!(req.method, "POST");
        assert_eq!(req.timeout_seconds, Some(120));
        assert_eq!(req.headers["Authorization"], "Bearer key");
        assert_eq!(req.headers["Content-Type"], "application/json");
        vector["body"]["messages"][0]["content"][1]["text"] = prompts["hinted"].clone();
        assert_eq!(
            serde_json::from_str::<Value>(&req.body.unwrap()).unwrap(),
            vector["body"]
        );
    }
}

#[test]
fn vision_response_fences_defaults_and_price() {
    let f = ticket_vectors();
    let text = f["fenced"]["text"].as_str().unwrap();
    let draft = parse_draft(text).unwrap();
    assert_eq!(
        draft,
        serde_json::from_value(f["fenced"]["expected"].clone()).unwrap()
    );
    assert_eq!(
        parse_vlm_response(&json!({"choices":[{"message":{"content":text}}]}).to_string()).unwrap(),
        draft
    );
    assert!(matches!(parse_vlm_response("oops"), Err(Error::NoResult)));
    assert!(matches!(parse_vlm_response("{}"), Err(Error::NoResult)));
    assert!(matches!(
        parse_draft("{title: 非 JSON}"),
        Err(Error::Unparsable)
    ));
    let draft=parse_draft(r#"{"city":"东莞市","date":"2026.3.5","price":"HK$１２０","currency":"hkd","uncertain":["date"," PRICE ","other"]}"#).unwrap();
    assert_eq!(draft.city, "东莞");
    assert_eq!(draft.format, "2D");
    assert_eq!(draft.date, "2026.03.05");
    assert_eq!(draft.currency, "HKD");
    assert_eq!(draft.price, Some(120.));
    assert_eq!(
        draft.uncertain,
        [TicketField::Date, TicketField::Price].into()
    );
    for v in [json!(true), json!(-3), json!("兑换券"), Value::Null] {
        assert_eq!(price(&v), None)
    }
    assert_eq!(price(&json!("¥45.9")), Some(45.9));
}

#[test]
fn cloud_month_and_day_use_the_local_presale_window() {
    let mock = Mock::default();
    let config = VisionConfig {
        api_key: "key".into(),
        ..Default::default()
    };
    mock.reply(
        200,
        r#"{"choices":[{"message":{"content":"{\"date\":\"01.01\",\"uncertain\":[\"seat\"]}"}}]}"#,
    );
    let draft = config.read("", "", today(), &mock).unwrap();
    assert_eq!(draft.date, "2027.01.01");
    assert_eq!(
        draft.uncertain,
        [TicketField::Date, TicketField::Seat].into()
    );
}

#[test]
fn temperature_retry_only_for_explicit_rejection() {
    let mock = Mock::default();
    let mut config = VisionConfig {
        api_key: "key".into(),
        ..Default::default()
    };
    mock.reply(400, "Unsupported TEMPERATURE");
    mock.reply(
        200,
        r#"{"choices":[{"message":{"content":"{\"title\":\"海\"}"}}]}"#,
    );
    let draft = config.read("", "", today(), &mock).unwrap();
    assert_eq!(draft.title, "海");
    let temps: Vec<Value> = mock
        .requests
        .borrow()
        .iter()
        .map(|request| {
            serde_json::from_str::<Value>(request.body.as_ref().unwrap()).unwrap()["temperature"]
                .clone()
        })
        .collect();
    assert_eq!(temps, [json!(0.1), json!(1)]);
    mock.reply(400, "other");
    assert!(matches!(
        config.read("", "", today(), &mock),
        Err(Error::VisionHttp(400, _))
    ));
    config.model = "o3-mini".into();
    mock.reply(400, "temperature");
    assert!(matches!(
        config.read("", "", today(), &mock),
        Err(Error::VisionHttp(400, _))
    ));
    mock.reply(404, "");
    assert!(matches!(
        config.read("", "", today(), &mock),
        Err(Error::ModelNotFound(_, "deepseek-flash"))
    ));
}

#[test]
fn provider_key_check_and_custom_endpoint() {
    let mock = Mock::default();
    let mut config = VisionConfig {
        api_key: " k ".into(),
        provider: "moonshot".into(),
        ..Default::default()
    };
    let f = ticket_vectors();
    mock.reply(200, r#"{"data":[{"id":"kimi-k2.5"}]}"#);
    assert_eq!(
        json!(config.available_models(&mock).unwrap()),
        f["keyCheck"]["models"]
    );
    let req = mock.requests.borrow()[0].clone();
    assert_eq!(req.url, f["keyCheck"]["url"]);
    assert_eq!(req.headers["Authorization"], "Bearer k");
    assert_eq!(req.timeout_seconds, Some(20));
    mock.reply(401, "");
    assert!(matches!(
        config.available_models(&mock),
        Err(Error::InvalidApiKey("Moonshot（Kimi）"))
    ));
    config.provider = "custom".into();
    assert!(matches!(
        config.build_vlm_request("", "", today()),
        Err(Error::MissingBaseUrl)
    ));
    config.base_url = Some("https://api.example.com/v1/models".into());
    assert_eq!(
        config.endpoint().as_deref(),
        Some("https://api.example.com/v1")
    );
    assert!(matches!(
        config.build_vlm_request("", "", today()),
        Err(Error::MissingModel)
    ));
    assert!(normalize_base_url("ftp://example.org").is_none());
    assert!(normalize_base_url(" ").is_none());
    assert_eq!(provider("other").id, "deepseek");
    for model in ["kimi-k2.5", "kimi-k3", "thinking", "o3-mini", "gpt-5"] {
        assert!(temperature_locked(model))
    }
}

#[test]
fn golden_movie_search_details_and_ratings() {
    let f: Value = serde_json::from_str(include_str!("../../../fixtures/film_info.json")).unwrap();
    let mock = Mock::default();
    let client = TmdbClient {
        key: "abc",
        transport: &mock,
    };
    for key in ["tmdb", "tmdb", "filmInfo", "ratings"] {
        mock.reply(200, f[key]["text"].as_str().unwrap())
    }
    let items = client.search("沙丘", Some(2021)).unwrap();
    assert_eq!(
        items,
        serde_json::from_value::<Vec<_>>(f["tmdb"]["expected"].clone()).unwrap()
    );
    assert_eq!(pick_best_poster(&items).unwrap().id, 2);
    assert_eq!(pick_best_poster(&items[..1]).unwrap().id, 1);
    assert!(pick_best_poster(&[]).is_none());
    assert_eq!(client.candidates("沙丘", None).unwrap().len(), 10);
    let info = client.details(157336).unwrap();
    assert_eq!(json!(info), f["filmInfo"]["expected"]);
    assert_eq!(info.release_year(), Some(2014));
    let ratings = omdb_ratings("key", info.imdb_id.as_ref().unwrap(), &mock).unwrap();
    assert_eq!(json!(ratings), f["ratings"]["expected"]);
    let req = mock.requests.borrow();
    assert_eq!(
        req[0].url,
        "https://api.tmdb.org/3/search/movie?api_key=abc&query=%E6%B2%99%E4%B8%98&year=2021&language=zh-CN"
    );
    assert!(!req[1].url.contains("&year="));
    assert!(
        req[2]
            .url
            .ends_with("/movie/157336?api_key=abc&language=zh-CN&append_to_response=credits")
    );
    assert!(req[3].url.ends_with("/?i=tt0816692&apikey=key"));
    assert!(douban_link(info.imdb_id.as_deref(), "").ends_with("search_text=tt0816692&cat=1002"));
    assert!(douban_link(None, "A & B").contains("A%20%26%20B"));
    let missing = parse_details(r#"{"id":1,"vote_average":0,"runtime":0,"imdb_id":""}"#).unwrap();
    assert_eq!(
        (missing.vote_average, missing.runtime, missing.imdb_id),
        (None, None, None)
    );
    assert!(
        parse_ratings(r#"{"Response":"False","Error":"Movie not found!"}"#)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        parse_ratings(
            r#"{"Metascore":"N/A","Ratings":[{"Source":"Metacritic","Value":"73/100"}]}"#
        )
        .unwrap()
        .metacritic
        .as_deref(),
        Some("73")
    );
}

#[test]
fn tmdb_and_omdb_key_check_statuses() {
    let mock = Mock::default();
    mock.reply(200, "{}");
    assert!(matches!(check_tmdb_key("abc123", &mock), KeyCheck::Ok(_)));
    assert_eq!(
        mock.requests.borrow()[0].url,
        "https://api.tmdb.org/3/configuration?api_key=abc123"
    );
    mock.reply(401, "");
    assert!(matches!(check_tmdb_key("eyJ...",&mock),KeyCheck::Failed(m) if m.contains("v4")));
    mock.reply(
        401,
        r#"{"Response":"False","Error":"Request limit reached!"}"#,
    );
    assert!(matches!(check_omdb_key("key", &mock), KeyCheck::Warning(_)));
    mock.reply(200, r#"{"Response":"False","Error":"Invalid API key!"}"#);
    assert!(matches!(check_omdb_key("key", &mock), KeyCheck::Failed(_)));
}

#[test]
fn web_ratings_labels_and_partial_service_failure() {
    let film: Value =
        serde_json::from_str(include_str!("../../../fixtures/film_info.json")).unwrap();
    let f = &film["reviews"];
    let mock = Mock::default();
    mock.reply(200, f["movie"].to_string());
    mock.reply(200, f["reviews"].to_string());
    let request =
        json!({"action":"filmRatings","key":"tmdb-backup-key","omdbKey":"new-omdb","id":278});
    let labels = yingjian_core::api::service_request(&request.to_string(), &mock).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&labels).unwrap(),
        f["expected"]
    );
    let urls: Vec<_> = mock
        .requests
        .borrow()
        .iter()
        .map(|r| r.url.clone())
        .collect();
    assert_eq!(json!(urls), f["urls"]);
    mock.reply(200, f["movie"].to_string());
    mock.reply(401, "");
    assert_eq!(film_ratings(278, "k", Some("old"), &mock), ["TMDB 8.4/10"]);
    assert!(film_ratings(278, "", None, &mock).is_empty());
}
