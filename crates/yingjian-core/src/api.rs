//! Kotlin 与 ArkTS 共用的粗粒度调用。复杂值以协议 JSON 传递，时间由宿主提供。
use crate::{
    Error, HttpError, HttpRequest, HttpResponse, HttpTransport, MovieRecord, Result,
    models::{
        self, brands, cinema_location, cleanup,
        filter::RecordFilter,
        geo::{self, Coordinate},
        parse_sync_payload as payload,
        record::RecordCustomField,
        record_change::{RecordChange, RecordDraft},
        rules, stats, viewing_city,
    },
    storage, sync, tmdb,
    vision::{self, KnownNames, TicketAliases, TicketDraft, VisionConfig},
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Mutex};

fn decode<T: DeserializeOwned>(s: &str) -> Result<T> {
    Ok(serde_json::from_str(s)?)
}
fn encode(v: impl Serialize) -> Result<String> {
    Ok(serde_json::to_string(&v)?)
}
fn rows(s: &str) -> Result<Vec<MovieRecord>> {
    decode(s)
}
fn day(s: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(&s.replace('.', "-"), "%Y-%m-%d").map_err(|_| Error::InvalidFormat)
}

pub fn encrypt_text(plaintext: String, passphrase: String) -> Result<String> {
    sync::encrypt_text(&plaintext, &passphrase)
}
pub fn decrypt_text(envelope: String, passphrase: String) -> Result<String> {
    sync::decrypt_text(&envelope, &passphrase)
}
pub fn parse_sync_payload(input: String) -> Result<String> {
    encode(payload(&input)?)
}
pub fn merge_sync_payloads(remote: String, local: String) -> Result<String> {
    encode(sync::merge_sync_payloads(
        &payload(&remote)?,
        &payload(&local)?,
    ))
}
pub fn sync_payload_key(input: String) -> Result<String> {
    Ok(models::sync_payload_key(&payload(&input)?))
}

// 旧宿主可能在重编码时丢弃自定义栏。只补回被省略的属性，显式的 [] 表示清空。
fn preserve_omitted_fields<'a>(
    row: &mut Value,
    find: impl FnOnce(&str) -> Option<&'a MovieRecord>,
) {
    if row.get("customFields").is_none()
        && let Some(id) = row["id"].as_str().filter(|id| !id.is_empty())
        && let Some(old) = find(id)
        && !old.custom_fields.is_empty()
    {
        row["customFields"] = json!(old.custom_fields);
    }
}

pub fn stamp_changes(previous: String, records: String, now: i64) -> Result<String> {
    let previous = payload(&previous)?;
    let with_fields: HashMap<_, _> = previous
        .records
        .iter()
        .filter(|r| !r.custom_fields.is_empty())
        .map(|r| (r.id.as_str(), r))
        .collect();
    let next = if with_fields.is_empty() {
        rows(&records)?
    } else {
        let mut records: Vec<Value> = decode(&records)?;
        for row in &mut records {
            preserve_omitted_fields(row, |id| with_fields.get(id).copied());
        }
        serde_json::from_value(Value::Array(records))?
    };
    encode(sync::stamp_changes(previous, next, now))
}
pub fn build_library(input: String, today: String, seed: i64) -> Result<String> {
    encode(models::library::build_library(
        &payload(&input)?,
        day(&today)?,
        seed as u64,
    ))
}
pub fn prepare_record(input: String, draft: String, editing_id: String) -> Result<String> {
    let snapshot = payload(&input)?;
    let draft: RecordDraft = decode(&draft)?;
    let fields_provided = draft.custom_fields.is_some();
    let prepared = models::record_change::prepare_record(&snapshot.records, draft, &editing_id)?;
    // 存档省略空数组。交给表单回传的编辑结果要保留「清空」的意图。
    if fields_provided && !editing_id.is_empty() && prepared.record.custom_fields.is_empty() {
        let mut result = serde_json::to_value(prepared)?;
        result["record"]["customFields"] = json!([]);
        return encode(result);
    }
    encode(prepared)
}

// 旧版 Android 把撤销凭据解码成自己的 Movie，回传时会丢掉自定义栏。
// 客户端只支持撤销最近一次删除。栏位留在进程内，不写入墓碑。
struct UndoFields {
    id: String,
    deleted_at: i64,
    fields: Vec<RecordCustomField>,
}

pub fn apply_record_change(input: String, action: String, now: i64) -> Result<String> {
    static UNDO_FIELDS: Mutex<Option<UndoFields>> = Mutex::new(None);
    let snapshot = payload(&input)?;
    let mut raw: Value = decode(&action)?;
    if let Some(row) = raw.get_mut("record") {
        preserve_omitted_fields(row, |id| snapshot.records.iter().find(|r| r.id == id));
    }
    let missing_undo_fields = raw["deletion"]["record"].get("customFields").is_none();
    let mut change = serde_json::from_value(raw)?;
    if let RecordChange::Undo { deletion } = &mut change
        && missing_undo_fields
        && let Some(saved) = UNDO_FIELDS.lock().unwrap().as_ref()
        && saved.id == deletion.record.id
        && saved.deleted_at == deletion.deleted_at
    {
        deletion.record.custom_fields.clone_from(&saved.fields);
    }
    let result = models::record_change::apply_record_change(snapshot, change, now)?;
    if let Some(deletion) = &result.deletion {
        let record = &deletion.record;
        *UNDO_FIELDS.lock().unwrap() = (!record.custom_fields.is_empty()).then(|| UndoFields {
            id: record.id.clone(),
            deleted_at: deletion.deleted_at,
            fields: record.custom_fields.clone(),
        });
    }
    encode(result)
}
pub fn local_store_load(
    directory: String,
    sync_api_keys: bool,
    tmdb_key: String,
    omdb_key: String,
) -> Result<String> {
    encode(storage::LocalStore::new(directory)?.load(sync_api_keys, &tmdb_key, &omdb_key)?)
}
pub fn local_store_save(directory: String, input: String) -> Result<()> {
    storage::LocalStore::new(directory)?.save(&payload(&input)?)
}
pub fn apply_sync_config(
    input: String,
    previous: String,
    config: String,
    tmdb_key: String,
    omdb_key: String,
) -> Result<String> {
    let current: models::SyncConfig = decode(&config)?;
    let old: Option<models::SyncConfig> = decode(&previous)?;
    encode(current.apply_to(old.as_ref(), payload(&input)?, &tmdb_key, &omdb_key))
}
pub fn seed_api_keys(input: String, tmdb_key: String, omdb_key: String) -> Result<String> {
    let mut p = payload(&input)?;
    p.seed_api_keys(&tmdb_key, &omdb_key);
    encode(p)
}
pub fn update_api_keys(input: String, changes: String, now: i64) -> Result<String> {
    let changed: storage::KeyChanges = decode(&changes)?;
    let mut p = payload(&input)?;
    p.update_api_keys(changed.tmdb, changed.omdb, now);
    encode(p)
}
pub fn apply_preferences(
    current: String,
    imported: String,
    has_custom_key: bool,
) -> Result<String> {
    encode(storage::apply_preferences(
        decode(&current)?,
        decode(&imported)?,
        has_custom_key,
    ))
}
pub fn export_full_backup(input: String, settings: String) -> Result<String> {
    storage::export_full_backup(&payload(&input)?, decode(&settings)?, None)
}
pub fn export_json(records: String) -> Result<String> {
    storage::export_json(&rows(&records)?)
}
pub fn export_csv(records: String) -> Result<String> {
    storage::export_csv(&rows(&records)?)
}
pub fn parse_import(data: String, extension: String) -> Result<String> {
    encode(storage::parse_import(&data, &extension)?)
}
pub fn merge_import(input: String, parsed: String, now: i64) -> Result<String> {
    encode(storage::apply_import(
        payload(&input)?,
        decode(&parsed)?,
        false,
        now,
    ))
}
pub fn replace_payload(input: String, parsed: String, now: i64) -> Result<String> {
    encode(storage::apply_import(
        payload(&input)?,
        decode(&parsed)?,
        true,
        now,
    ))
}
pub fn compute_stats(records: String, year: Option<i32>) -> Result<String> {
    encode(stats::compute_stats(&rows(&records)?, year))
}
pub fn filter_records(records: String, filter: String) -> Result<String> {
    encode(decode::<RecordFilter>(&filter)?.apply(&rows(&records)?))
}
pub fn search_library(input: String, filter: String) -> Result<String> {
    encode(models::discovery::search(
        &payload(&input)?,
        decode(&filter)?,
    ))
}
pub fn title_desk(input: String, query: String) -> Result<String> {
    encode(models::discovery::title_desk(&payload(&input)?, &query))
}
pub fn preview_title_change(input: String, titles: String, target: String) -> Result<String> {
    encode(models::discovery::title_change(
        &payload(&input)?,
        &decode::<Vec<_>>(&titles)?,
        &target,
    ))
}
pub fn film_card(title: String, id: i64, details: String, ratings: String) -> Result<String> {
    encode(tmdb::card::film_card(
        &title,
        id,
        decode(&details)?,
        decode(&ratings)?,
    ))
}
pub fn build_cleanup_report(input: String) -> Result<String> {
    encode(cleanup::build_cleanup_report(&payload(&input)?))
}
pub fn apply_cleanup(input: String, action: String, now: i64) -> Result<String> {
    let mut p = payload(&input)?;
    decode::<cleanup::CleanupAction>(&action)?.apply(&mut p, now)?;
    encode(p)
}
pub fn featured(records: String, today: String) -> Result<String> {
    encode(models::featured::featured(&rows(&records)?, day(&today)?)?)
}
pub fn cinema_desk(input: String, filter: String) -> Result<String> {
    encode(models::venues::desk(&payload(&input)?, decode(&filter)?))
}
pub fn preview_cinema_change(input: String, edit: String) -> Result<String> {
    encode(decode::<models::venues::CinemaEdit>(&edit)?.preview(&payload(&input)?))
}
pub fn viewing_map(records: String) -> Result<String> {
    encode(viewing_city::viewing_map(&rows(&records)?))
}
pub fn viewing_cities(records: String) -> Result<String> {
    encode(viewing_city::viewing_cities(&rows(&records)?))
}
pub fn match_cinema_location(city: String, cinema: String, candidates: String) -> Result<String> {
    encode(cinema_location::match_cinema_location(
        &city,
        &cinema,
        &decode::<Vec<_>>(&candidates)?,
    ))
}
pub fn correct_cinema_location(
    input: String,
    city: String,
    cinema: String,
    location: String,
    now: i64,
) -> Result<String> {
    let mut p = payload(&input)?;
    let key = models::CinemaCorrection::key(&city, &cinema);
    p.cinema_corrections.insert(
        key,
        models::CinemaCorrection {
            location: decode(&location)?,
            updated_at: now,
        },
    );
    encode(p)
}
pub fn resolve_brands_and_format(
    cinema: String,
    format: String,
    special: String,
    date: String,
) -> Result<String> {
    encode(brands::resolve_brands_and_format(
        &cinema,
        &format,
        (!special.is_empty()).then_some(&special),
        (!date.is_empty()).then_some(&date),
    ))
}
pub fn record_options() -> Result<String> {
    encode(
        json!({"formats":rules::FORMAT_OPTIONS,"specialHalls":rules::SPECIAL_HALL_OPTIONS,
        "currencies":models::record::SUPPORTED_CURRENCIES,"currencyNames":models::record::CURRENCY_NAMES,
        "approxCNYRates":models::record::APPROX_CNY_RATES,"providers":vision::PROVIDERS}),
    )
}
pub fn set_poster_matches(input: String, patch: String, manual: bool, now: i64) -> Result<String> {
    let mut p = payload(&input)?;
    models::posters::set_poster_matches(&mut p.posters, decode(&patch)?, manual, now);
    encode(p)
}
pub fn posters_to_match(input: String) -> Result<String> {
    let p = payload(&input)?;
    encode(rules::posters_to_match(&p.records, &p.posters))
}
pub fn parse_ticket_ocr(lines: String, regions: String, today: String) -> Result<String> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Scan {
        Single(Vec<vision::OcrLine>),
        Straightened {
            original: Vec<String>,
            aligned: Vec<vision::OcrLine>,
        },
    }
    let (lines, original) = match decode(&lines)? {
        Scan::Single(lines) => (lines, None),
        Scan::Straightened {
            original,
            mut aligned,
        } => {
            vision::ocr_layout::keep_venue(&original, &mut aligned);
            (aligned, Some(original))
        }
    };
    let today = day(&today)?;
    let mut ticket = vision::parse_ticket_ocr(&lines, &decode::<Vec<_>>(&regions)?, today);
    if let Some(original) = original {
        vision::ticket_text::fill_from_original(&mut ticket.draft, &original, today);
    }
    encode(ticket)
}
pub fn resolve_ticket_draft(
    local_draft: String,
    cloud_draft: String,
    records: String,
    aliases: String,
) -> Result<String> {
    encode(vision::resolve_ticket_draft(
        decode::<Option<TicketDraft>>(&local_draft)?.unwrap_or_default(),
        decode(&cloud_draft)?,
        &rows(&records)?,
        &decode(&aliases)?,
    ))
}
pub fn ground_ticket_draft(draft: String, records: String, aliases: String) -> Result<String> {
    encode(vision::ground_ticket_draft(
        decode(&draft)?,
        &KnownNames::from_records(&rows(&records)?),
        &decode(&aliases)?,
    ))
}
pub fn learn_ticket_aliases(aliases: String, draft: String, saved: String) -> Result<String> {
    let mut aliases: TicketAliases = decode(&aliases)?;
    aliases.learn(&decode(&draft)?, &decode(&saved)?);
    encode(aliases)
}
pub fn apply_ticket_draft(
    draft: String,
    record: String,
    region: String,
    filling_gaps: bool,
) -> Result<String> {
    let mut record: MovieRecord = decode(&record)?;
    let changed = decode::<TicketDraft>(&draft)?.apply(&mut record, &region, filling_gaps);
    encode(json!({"record":record,"changed":changed}))
}
pub fn build_vlm_request(
    config: String,
    jpeg_base64: String,
    ocr_text: String,
    today: String,
) -> Result<String> {
    encode(decode::<VisionConfig>(&config)?.build_vlm_request(
        &jpeg_base64,
        &ocr_text,
        day(&today)?,
    )?)
}
pub fn parse_vlm_response(response: String) -> Result<String> {
    encode(vision::parse_vlm_response(&response)?)
}
pub fn parse_ticket_draft(content: String) -> Result<String> {
    encode(vision::parse_draft(&content)?)
}
pub fn wgs84_to_gcj02(latitude: f64, longitude: f64) -> Result<String> {
    encode(geo::wgs84_to_gcj02(Coordinate {
        latitude,
        longitude,
    }))
}
pub fn gcj02_to_wgs84(latitude: f64, longitude: f64) -> Result<String> {
    encode(geo::gcj02_to_wgs84(Coordinate {
        latitude,
        longitude,
    }))
}

/// 传输层返回原始响应，所有协议解析都留在 Rust 一侧。
pub struct JsonTransport<S, C> {
    pub send: S,
    pub cancel: C,
}
impl<S: Fn(String) -> std::result::Result<String, String>, C: Fn() -> bool> HttpTransport
    for JsonTransport<S, C>
{
    fn send(&self, request: HttpRequest) -> std::result::Result<HttpResponse, HttpError> {
        let json = serde_json::to_string(&request).map_err(|e| HttpError(e.to_string()))?;
        let response = (self.send)(json).map_err(HttpError)?;
        serde_json::from_str(&response).map_err(|e| HttpError(e.to_string()))
    }
    fn should_cancel(&self) -> bool {
        (self.cancel)()
    }
}
pub fn webdav_sync(
    config: &str,
    local_payload: &str,
    transport: &dyn HttpTransport,
) -> Result<String> {
    encode(sync::webdav_sync(
        &decode(config)?,
        payload(local_payload)?,
        transport,
    )?)
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum Request {
    Places {
        query: String,
        center: Option<Coordinate>,
        #[serde(default)]
        cities_only: bool,
    },
    CheckTmdb {
        key: String,
    },
    CheckOmdb {
        key: String,
    },
    CheckVision {
        config: VisionConfig,
    },
    Search {
        key: String,
        title: String,
        year: Option<i32>,
    },
    Candidates {
        key: String,
        title: String,
        year: Option<i32>,
    },
    Details {
        key: String,
        id: i64,
    },
    FilmRatings {
        key: String,
        omdb_key: Option<String>,
        id: i64,
    },
    Ratings {
        key: String,
        imdb_id: String,
    },
    ReadTicket {
        config: VisionConfig,
        jpeg_base64: String,
        #[serde(default)]
        ocr_text: String,
        today: String,
    },
}

pub fn service_request(input: &str, transport: &dyn HttpTransport) -> Result<String> {
    match decode::<Request>(input)? {
        Request::Places {
            query,
            center,
            cities_only,
        } => encode(models::place_search::search_places(
            &query,
            center,
            cities_only,
            transport,
        )?),
        Request::CheckTmdb { key } => encode(tmdb::check_tmdb_key(&key, transport)),
        Request::CheckOmdb { key } => encode(tmdb::check_omdb_key(&key, transport)),
        Request::CheckVision { config } => encode(tmdb::check_vision_key(&config, transport)),
        Request::Search { key, title, year } => {
            let items = tmdb::TmdbClient {
                key: &key,
                transport,
            }
            .search(&title, year)?;
            encode(json!({"best":tmdb::pick_best_poster(&items),"results":items}))
        }
        Request::Candidates { key, title, year } => encode(
            tmdb::TmdbClient {
                key: &key,
                transport,
            }
            .candidates(&title, year)?,
        ),
        Request::Details { key, id } => {
            let info = tmdb::TmdbClient {
                key: &key,
                transport,
            }
            .details(id)?;
            let imdb = info.imdb_id.as_deref();
            encode(
                json!({"info":info,"douban":tmdb::douban_link(imdb,&info.title),
                "imdb":imdb.map(tmdb::imdb_link),"tmdb":tmdb::tmdb_link(id)}),
            )
        }
        Request::FilmRatings { key, omdb_key, id } => {
            encode(tmdb::film_ratings(id, &key, omdb_key.as_deref(), transport))
        }
        Request::Ratings { key, imdb_id } => encode(tmdb::omdb_ratings(&key, &imdb_id, transport)?),
        Request::ReadTicket {
            config,
            jpeg_base64,
            ocr_text,
            today,
        } => encode(config.read(&jpeg_base64, &ocr_text, day(&today)?, transport)?),
    }
}
