use serde::Deserialize;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use yingjian_core::{
    Error, HttpError, HttpRequest, HttpResponse, HttpTransport, models::*, sync::*,
};

#[derive(Default)]
struct Dav {
    base: String,
    replies: RefCell<VecDeque<HttpResponse>>,
    calls: RefCell<Vec<HttpRequest>>,
    cancel_at: usize,
    checks: Cell<usize>,
}

impl HttpTransport for Dav {
    fn send(&self, req: HttpRequest) -> Result<HttpResponse, HttpError> {
        assert_eq!(req.headers["Authorization"], "Basic dTpw");
        let path = if req.method == "MKCOL" {
            "movie-tracker/"
        } else {
            "movie-tracker/snapshot.json.enc"
        };
        assert_eq!(
            req.url,
            format!("{}/{path}", self.base.trim_end_matches('/'))
        );
        self.calls.borrow_mut().push(req);
        Ok(self
            .replies
            .borrow_mut()
            .pop_front()
            .expect("unexpected HTTP request"))
    }
    fn should_cancel(&self) -> bool {
        self.checks.set(self.checks.get() + 1);
        self.checks.get() == self.cancel_at
    }
}

fn dav(replies: Vec<HttpResponse>) -> Dav {
    Dav {
        base: cfg(false).url,
        replies: RefCell::new(replies.into()),
        ..Default::default()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Vectors {
    ios: KeySync,
    web: Vec<Retry>,
    read_only: Vec<(String, Option<String>)>,
}

#[derive(Deserialize)]
struct KeySync {
    url: String,
    conditions: Vec<String>,
    newer: SyncPayload,
    uploaded: SyncPayload,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Retry {
    url: String,
    sync_api_keys: bool,
    tags: [String; 2],
    conditions: Vec<String>,
    ids: Vec<String>,
}

fn vectors() -> Vectors {
    serde_json::from_str(include_str!("../../../fixtures/webdav_cases.json")).unwrap()
}

fn check_writes(server: &Dav, conditions: &[String]) -> SyncPayload {
    let calls = server.calls.borrow();
    let writes: Vec<_> = calls.iter().filter(|r| r.method == "PUT").collect();
    assert_eq!(writes.len(), conditions.len());
    assert_eq!(server.checks.get(), writes.len());
    for (req, value) in writes.iter().zip(conditions) {
        let (required, absent) = if value == "*" {
            ("If-None-Match", "If-Match")
        } else {
            ("If-Match", "If-None-Match")
        };
        assert_eq!(&req.headers[required], value);
        assert!(!req.headers.contains_key(absent));
    }
    let body = writes.last().unwrap().body.as_deref().unwrap();
    let clear = decrypt_text(body, "pw").unwrap();
    let wire: serde_json::Value = serde_json::from_str(&clear).unwrap();
    let schema = wire["schema"].as_u64().unwrap();
    let uploaded = SyncPayload::try_from(wire).unwrap();
    assert_eq!(schema, u64::from(uploaded.required_schema()));
    uploaded
}

fn status(code: u16) -> HttpResponse {
    HttpResponse {
        status: code,
        ..Default::default()
    }
}
fn remote(payload: &SyncPayload, tag: &str) -> HttpResponse {
    HttpResponse {
        headers: [("eTaG".into(), tag.into())].into(),
        body: encrypt_text(&serde_json::to_string(payload).unwrap(), "pw").unwrap(),
        ..status(200)
    }
}
fn cfg(keys: bool) -> SyncConfig {
    SyncConfig {
        url: "https://dav.example/dav".into(),
        username: "u".into(),
        password: "p".into(),
        passphrase: "pw".into(),
        auto_sync: false,
        sync_api_keys: keys,
    }
}
fn data() -> SyncPayload {
    let mut p = SyncPayload::default();
    p.records.push(MovieRecord::new("花样年华", "2026.01.?"));
    p.seed_api_keys("local", "local-omdb");
    p
}

#[test]
fn first_write_then_retry_after_precondition_failed() {
    let mut other = data();
    other.seed_api_keys("remote", "");
    other.records[0].title = "另一场".into();
    let server = dav(vec![
        status(409),
        status(404),
        status(412),
        remote(&other, "\"rev2\""),
        status(204),
    ]);
    let final_data = webdav_sync(&cfg(false), data(), &server).unwrap();
    assert_eq!(final_data.records.len(), 2);
    assert!(final_data.api_keys.is_none());
    assert_eq!(server.checks.get(), 2);
    let calls = server.calls.borrow();
    assert_eq!(
        calls.iter().map(|c| c.method.as_str()).collect::<Vec<_>>(),
        ["MKCOL", "GET", "PUT", "GET", "PUT"]
    );
    assert_eq!(calls[2].headers["If-None-Match"], "*");
    assert_eq!(calls[4].headers["If-Match"], "\"rev2\"");
    let uploaded = |n: usize| {
        parse_sync_payload(&decrypt_text(calls[n].body.as_ref().unwrap(), "pw").unwrap()).unwrap()
    };
    assert!(uploaded(2).api_keys.is_none());
    assert_eq!(uploaded(4).api_keys, other.api_keys);
    assert_eq!(uploaded(4).records, final_data.records);
}

#[test]
fn ios_enabling_key_sync_retries_with_the_new_nutstore_version() {
    let case = vectors().ios;
    let previous = SyncConfig {
        url: case.url,
        ..cfg(false)
    };
    let initial = remote(&SyncPayload::default(), "v1");
    let mut server = dav(vec![
        status(405),
        initial.clone(),
        status(405),
        initial,
        status(412),
        remote(&case.newer, "v2._~+/=-"),
        status(204),
    ]);
    server.base = previous.url.clone();
    let pulled = webdav_sync(&previous, SyncPayload::default(), &server).unwrap();
    assert_eq!(server.calls.borrow().len(), 2);
    let config = SyncConfig {
        sync_api_keys: true,
        ..previous.clone()
    };
    let change = config.apply_to(Some(&previous), pulled, "local-key", "");
    let result = webdav_sync(&config, change.payload, &server).unwrap();
    assert_eq!(result, case.uploaded);
    assert_eq!(check_writes(&server, &case.conditions), result);
}

#[test]
fn web_retries_creation_and_update_without_retaining_the_stale_snapshot() {
    let snapshot = |id: &str| {
        let mut p = SyncPayload::default();
        p.records.push(MovieRecord {
            id: id.into(),
            ..MovieRecord::new("片名", "2026.01.01")
        });
        p
    };
    for case in vectors().web {
        let config = SyncConfig {
            url: case.url,
            ..cfg(case.sync_api_keys)
        };
        let [first, latest] = case.tags.map(|s| format!(" \t{s}\t "));
        let mut server = dav(vec![
            status(201),
            status(404),
            status(412),
            remote(&snapshot("first"), &first),
            status(412),
            remote(&snapshot("latest"), &latest),
            status(201),
        ]);
        server.base = config.url.clone();
        let mut local = snapshot("mine");
        if config.sync_api_keys {
            local.seed_api_keys("local-key", "");
        }
        let result = webdav_sync(&config, local.clone(), &server).unwrap();
        let uploaded = check_writes(&server, &case.conditions);
        assert_eq!(uploaded, result);
        assert_eq!(uploaded.api_keys, local.api_keys);
        assert_eq!(
            uploaded
                .records
                .into_iter()
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            case.ids
        );
    }
}

#[test]
fn readonly_without_version_and_forbid_overwrite() {
    let p = data();
    let body = remote(&p, "").body;
    for (url, tag) in vectors().read_only {
        let config = SyncConfig { url, ..cfg(false) };
        let reply = HttpResponse {
            headers: tag.into_iter().map(|v| ("ETag".into(), v)).collect(),
            body: body.clone(),
            ..status(200)
        };
        let mut server = dav(vec![status(405), reply.clone(), status(405), reply]);
        server.base = config.url.clone();
        let pulled = webdav_sync(&config, SyncPayload::default(), &server).unwrap();
        assert_eq!(pulled.records, p.records);
        assert!(pulled.api_keys.is_none());
        assert!(matches!(
            webdav_sync(&config, data(), &server),
            Err(Error::MissingVersion)
        ));
        assert_eq!(server.calls.borrow().len(), 4);
        assert_eq!(server.checks.get(), 0);
    }
}

#[test]
fn quoted_opaque_tag_is_one_value_and_repeated_headers_are_not() {
    let version = remote(&SyncPayload::default(), " \t\"v1,v2\"\t ");
    let server = dav(vec![status(405), version.clone(), status(204)]);
    webdav_sync(&cfg(true), data(), &server).unwrap();
    assert_eq!(server.calls.borrow()[2].headers["If-Match"], "\"v1,v2\"");
    let mut repeated = version.clone();
    repeated.headers.insert("ETag".into(), "\"v3\"".into());
    let server = dav(vec![status(405), repeated]);
    assert!(matches!(
        webdav_sync(&cfg(true), data(), &server),
        Err(Error::MissingVersion)
    ));
    for invalid in ["", "\"v 1\"", "\"v\t1\"", "\"v1\" \"v2\""] {
        let mut reply = version.clone();
        reply.headers.insert("eTaG".into(), invalid.into());
        let server = dav(vec![status(405), reply]);
        assert!(matches!(
            webdav_sync(&cfg(true), data(), &server),
            Err(Error::MissingVersion)
        ));
    }
}

#[test]
fn stop_after_three_attempts_and_cancel_before_each_put() {
    let mut replies = vec![status(405)];
    for _ in 0..3 {
        replies.extend([status(404), status(412)]);
    }
    let server = dav(replies.clone());
    assert!(matches!(
        webdav_sync(&cfg(true), data(), &server),
        Err(Error::Conflict)
    ));
    assert_eq!(server.checks.get(), 3);
    assert_eq!(server.calls.borrow().len(), 7);
    let mut server = dav(replies);
    server.cancel_at = 2;
    assert!(matches!(
        webdav_sync(&cfg(true), data(), &server),
        Err(Error::Cancelled)
    ));
    assert_eq!(server.calls.borrow().len(), 4);
    assert_eq!(server.calls.borrow().last().unwrap().method, "GET");
}

#[test]
fn bad_download_never_creates_a_replacement() {
    let server = dav(vec![status(405), status(200)]);
    assert!(matches!(
        webdav_sync(&cfg(true), data(), &server),
        Err(Error::DecryptFailed)
    ));
    let server = dav(vec![status(401)]);
    assert!(matches!(
        webdav_sync(&cfg(true), data(), &server),
        Err(Error::HttpStatus(401))
    ));
    let server = dav(vec![
        status(201),
        HttpResponse {
            body: encrypt_text(r#"{"schema":6,"records":[]}"#, "pw").unwrap(),
            ..status(200)
        },
    ]);
    assert!(matches!(
        webdav_sync(&cfg(true), data(), &server),
        Err(Error::SchemaTooNew(6))
    ));
}

#[test]
fn upload_same_timestamp_winner_but_ignore_row_order() {
    let mut other = data();
    other.records[0].title = "A".into();
    let mut local = other.clone();
    local.records[0].title = "B".into();
    let server = dav(vec![status(405), remote(&other, "\"v1\""), status(204)]);
    let winner = webdav_sync(&cfg(true), local, &server).unwrap();
    assert_eq!(winner.records[0].title, "B");
    assert_eq!(server.calls.borrow()[2].headers["If-Match"], "\"v1\"");
    other.records[0].id = "z".into();
    other.records.push(MovieRecord {
        id: "a".into(),
        ..MovieRecord::new("三体", "2026.06.01")
    });
    let server = dav(vec![status(405), remote(&other, "")]);
    assert_eq!(
        webdav_sync(&cfg(true), other, &server)
            .unwrap()
            .records
            .len(),
        2
    );
    assert_eq!(server.checks.get(), 0);
}

#[test]
fn mobile_edits_survive_a_conflict_with_a_remote_deletion_then_undo() {
    let config = SyncConfig {
        passphrase: "journal-test".into(),
        ..cfg(true)
    };
    let snapshot =
        |text: &str| parse_sync_payload(&decrypt_text(text, &config.passphrase).unwrap()).unwrap();
    let reply = |envelope: &str, tag: &str| HttpResponse {
        headers: [("ETag".into(), tag.into())].into(),
        body: envelope.to_owned(),
        ..status(200)
    };
    let android = include_str!("../../../fixtures/device_exchange/android.snapshot.json.enc");
    let mut local = snapshot(include_str!(
        "../../../fixtures/device_exchange/harmony.snapshot.json.enc"
    ));
    let deleted = include_str!("../../../fixtures/device_exchange/deleted.snapshot.json.enc");
    let restored = include_str!("../../../fixtures/device_exchange/restored.snapshot.json.enc");
    let server = dav(vec![
        status(405),
        reply(android, "\"android\""),
        status(412),
        reply(deleted, "\"deleted\""),
        status(204),
        status(405),
        reply(restored, "\"restored\""),
        status(204),
    ]);

    let screening = MovieRecord::new("本机新增", "2026.12.22");
    local.records.push(screening.clone());
    let first = webdav_sync(&config, local, &server).unwrap();
    assert_eq!(first.records.len(), 2);
    assert!(first.records.contains(&screening));
    assert!(!first.records.iter().any(|record| record.id == "id-2"));
    assert_eq!(first.tombstones, snapshot(deleted).tombstones);
    let second = webdav_sync(&config, first.clone(), &server).unwrap();
    let mut expected = snapshot(restored);
    expected.records.push(screening);
    expected.records.sort_by(|a, b| a.id.cmp(&b.id));
    assert_eq!(second, expected);
    let requests = server.calls.borrow();
    for (index, tag, saved) in [(4, "\"deleted\"", first), (7, "\"restored\"", second)] {
        assert_eq!(requests[index].headers["If-Match"], tag);
        assert_eq!(snapshot(requests[index].body.as_ref().unwrap()), saved);
    }
}
