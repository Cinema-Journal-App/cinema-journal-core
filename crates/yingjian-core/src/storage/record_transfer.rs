use crate::{
    Error, Result,
    models::{
        record::{
            RecordSource, clean_custom_fields, currency, derive_year, nonempty, number,
            sanitize_records,
        },
        rules::*,
        *,
    },
    sync::{merge_corrections, merge_poster_entries},
    vision::TicketAliases,
};
use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

pub const BACKUP_TYPE: &str = "yingjian-backup";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppBackupSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub appearance: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home_layout: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vision_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vision_provider: Option<String>,
    #[serde(
        rename = "visionCustomBaseURL",
        skip_serializing_if = "Option::is_none"
    )]
    pub vision_custom_base_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vision_models: Option<BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignored_cinema_merges: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignored_title_fixes: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignored_match_reviews: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticket_aliases: Option<TicketAliases>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tmdb_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub omdb_key: Option<String>,
}

impl AppBackupSettings {
    pub(super) fn trim_keys(&mut self) {
        for slot in [&mut self.tmdb_key, &mut self.omdb_key] {
            *slot = slot
                .take()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty());
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FullBackup<'a> {
    #[serde(rename = "_type")]
    kind: &'static str,
    version: u8,
    exported_at: String,
    schema: u32,
    records: &'a [MovieRecord],
    tombstones: &'a [Tombstone],
    cinema_corrections: &'a CinemaCorrections,
    posters: &'a PosterEntries,
    #[serde(skip_serializing_if = "Option::is_none")]
    settings: Option<AppBackupSettings>,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedImport {
    pub records: Vec<MovieRecord>,
    #[serde(default)]
    pub tombstones: Vec<Tombstone>,
    #[serde(default)]
    pub dropped: usize,
    #[serde(default)]
    pub posters: PosterEntries,
    #[serde(default)]
    pub cinema_corrections: CinemaCorrections,
    pub settings: Option<AppBackupSettings>,
    #[serde(default)]
    pub is_full_backup: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MergeImportResult {
    pub records: Vec<MovieRecord>,
    pub added: usize,
    pub skipped: usize,
}

pub fn export_json(rows: &[MovieRecord]) -> Result<String> {
    Ok(serde_json::to_string_pretty(rows)?)
}

pub fn export_full_backup(
    payload: &SyncPayload,
    mut settings: Option<AppBackupSettings>,
    exported_at: Option<String>,
) -> Result<String> {
    if let Some(ref mut s) = settings {
        s.trim_keys();
    }
    let backup = FullBackup {
        kind: BACKUP_TYPE,
        version: 1,
        exported_at: exported_at
            .unwrap_or_else(|| Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)),
        schema: payload.schema_without_keys(),
        records: &payload.records,
        tombstones: &payload.tombstones,
        cinema_corrections: &payload.cinema_corrections,
        posters: &payload.posters,
        settings,
    };
    Ok(serde_json::to_string_pretty(&backup)?)
}

const CSV_COLUMNS: [&[&str]; 12] = [
    &["影片", "片名", "title"],
    &["日期", "date"],
    &["地区", "城市", "region"],
    &["格式", "制式", "format"],
    &["影院", "cinema"],
    &["影厅", "hall"],
    &["座位", "seat"],
    &["票价", "price"],
    &["币种", "currency"],
    &["备注", "note"],
    &["特效厅标注", "特效厅", "特效", "special"],
    &["自定义栏", "customfields"],
];

pub fn export_csv(records: &[MovieRecord]) -> Result<String> {
    let mut writer = csv::Writer::from_writer(vec![0xEF, 0xBB, 0xBF]);
    let column_count = if records.iter().any(|r| !r.custom_fields.is_empty()) {
        CSV_COLUMNS.len()
    } else {
        CSV_COLUMNS.len() - 1
    };
    writer
        .write_record(CSV_COLUMNS[..column_count].iter().map(|col| col[0]))
        .map_err(|_| Error::InvalidFormat)?;
    for r in records {
        let price = r
            .price
            .filter(|p| p.is_finite())
            .map(|n| n.to_string())
            .unwrap_or_default();
        let cur = match r.currency.trim() {
            "" => "CNY",
            s => s,
        };
        let fields = if r.custom_fields.is_empty() {
            String::new()
        } else {
            serde_json::to_string(&r.custom_fields)?
        };
        writer
            .write_record(
                [
                    r.title.as_str(),
                    &r.date,
                    &r.region,
                    &r.format,
                    &r.cinema,
                    &r.hall,
                    &r.seat,
                    &price,
                    cur,
                    r.note.as_deref().unwrap_or_default(),
                    r.special.as_deref().unwrap_or_default(),
                    &fields,
                ]
                .into_iter()
                .take(column_count),
            )
            .map_err(|_| Error::InvalidFormat)?;
    }
    let mut bytes = writer.into_inner().map_err(|e| e.into_error())?;
    bytes.pop(); // 与 iOS 导出一致，末行不加换行。
    String::from_utf8(bytes).map_err(|_| Error::InvalidFormat)
}

pub fn parse_json(json: &str) -> Result<ParsedImport> {
    let mut raw: Value = serde_json::from_str(json.trim_start_matches('\u{feff}'))?;
    let mut out = ParsedImport::default();
    if raw.is_object() {
        if let Some(s) = number(&raw["schema"])
            .map(|n| n as u32)
            .filter(|&s| s > SCHEMA_VERSION)
        {
            return Err(Error::SchemaTooNew(s));
        }
        if raw["_type"] == BACKUP_TYPE {
            if raw["version"] != 1 {
                return Err(Error::InvalidFormat);
            }
            out.is_full_backup = true;
            if raw["tombstones"].is_array() {
                out.tombstones = serde_json::from_value(raw["tombstones"].take())?;
            }
        }
        if raw["cinemaCorrections"].is_object() {
            out.cinema_corrections = serde_json::from_value(raw["cinemaCorrections"].take())?;
        }
        out.posters = posters::sanitize_poster_entries(&raw["posters"]);
        out.settings = serde_json::from_value(raw["settings"].take()).ok();
        if let Some(ref mut settings) = out.settings {
            settings.trim_keys();
        }
        raw = raw["records"].take();
    }
    let rows = raw.as_array().ok_or(Error::InvalidFormat)?;
    out.records = sanitize_records(rows, RecordSource::Transfer)?;
    out.dropped = rows.len() - out.records.len();
    Ok(out)
}

pub fn parse_csv(data: &str) -> Result<ParsedImport> {
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(data.as_bytes());
    let headers: Vec<_> = reader
        .headers()
        .map_err(|_| Error::InvalidFormat)?
        .iter()
        .map(|s| s.trim().to_lowercase())
        .collect();
    let map = CSV_COLUMNS.map(|aliases| {
        aliases
            .iter()
            .find_map(|name| headers.iter().position(|s| s == name))
    });
    if map[0].is_none() {
        return Err(Error::InvalidFormat);
    }
    let mut out = ParsedImport::default();
    for record in reader.records() {
        let row = record.map_err(|_| Error::InvalidFormat)?;
        if row.iter().all(|s| s.trim().is_empty()) {
            continue;
        }
        let [
            title,
            date,
            region,
            format,
            cinema,
            hall,
            seat,
            price,
            cur,
            note,
            special,
            custom_fields,
        ] = map.map(|i| i.and_then(|n| row.get(n)).unwrap_or_default().trim());
        if title.is_empty() {
            out.dropped += 1;
            continue;
        }
        out.records.push(MovieRecord {
            region: region.into(),
            format: format.into(),
            cinema: cinema.into(),
            hall: hall.into(),
            seat: seat.into(),
            price: price.parse::<f64>().ok().filter(|n| n.is_finite()),
            currency: currency(cur),
            note: nonempty(note.into()),
            custom_fields: if custom_fields.is_empty() {
                Vec::new()
            } else {
                clean_custom_fields(serde_json::from_str(custom_fields)?)?
            },
            special: nonempty(special.into()),
            ..MovieRecord::new(title, normalize_date(date))
        });
    }
    Ok(out)
}

pub fn parse_import(data: &str, extension: &str) -> Result<ParsedImport> {
    let data = data.trim_start_matches('\u{feff}');
    match extension.trim().to_ascii_lowercase().as_str() {
        "json" => parse_json(data),
        "csv" => parse_csv(data),
        _ if data.trim_start().starts_with(['[', '{']) => parse_json(data),
        _ => parse_csv(data),
    }
}

fn prepare_import(r: &mut MovieRecord, regions: &HashMap<String, String>, now: i64) {
    if r.region.trim().is_empty() {
        r.region = regions.get(r.cinema.trim()).cloned().unwrap_or_default();
    }
    r.year = derive_year(&r.date);
    r.updated_at = now;
}

pub fn merge_into(
    mut existing: Vec<MovieRecord>,
    incoming: Vec<MovieRecord>,
    now: i64,
) -> MergeImportResult {
    let mut seats = HashMap::<String, HashSet<String>>::new();
    let mut ids = HashSet::new();
    let regions = learn_region_map(existing.iter().chain(&incoming));
    for r in &existing {
        seats
            .entry(dedup_base(r))
            .or_default()
            .insert(norm_seat(&r.seat));
        ids.insert(r.id.clone());
    }
    let count = incoming.len();
    let mut skipped = 0;
    for mut r in incoming {
        prepare_import(&mut r, &regions, now);
        let seen = seats.entry(dedup_base(&r)).or_default();
        let seat = norm_seat(&r.seat);
        if (!seen.is_empty() && seat.is_empty()) || seen.contains("") || !seen.insert(seat) {
            skipped += 1;
            continue;
        }
        if r.id.is_empty() || !ids.insert(r.id.clone()) {
            r.id = Uuid::new_v4().to_string();
            ids.insert(r.id.clone());
        }
        existing.push(r);
    }
    MergeImportResult {
        records: existing,
        added: count - skipped,
        skipped,
    }
}

pub use crate::models::restore_tombstones;

pub fn replace_payload(
    mut previous: SyncPayload,
    mut incoming: Vec<MovieRecord>,
    now: i64,
) -> SyncPayload {
    let regions = learn_region_map(&incoming);
    for r in &mut incoming {
        prepare_import(r, &regions, now);
    }
    let old = std::mem::replace(&mut previous.records, incoming);
    let removed = old
        .into_iter()
        .map(|r| Tombstone {
            id: r.id,
            deleted_at: now,
        })
        .collect();
    restore_tombstones(&mut previous, removed);
    previous
}

#[derive(Serialize)]
pub struct ImportedPayload {
    pub payload: SyncPayload,
    pub settings: Option<AppBackupSettings>,
    pub added: usize,
    pub skipped: usize,
}

/// settings 中的非空 Key 由宿主写入安全存储。
pub fn apply_import(
    mut p: SyncPayload,
    file: ParsedImport,
    replace: bool,
    now: i64,
) -> ImportedPayload {
    let (added, skipped) = if replace {
        p = replace_payload(p, file.records, now);
        (p.records.len(), 0)
    } else {
        let result = merge_into(p.records, file.records, now);
        p.records = result.records;
        (result.added, result.skipped)
    };
    restore_tombstones(&mut p, file.tombstones);
    p.posters = merge_poster_entries(&p.posters, &file.posters);
    p.cinema_corrections = merge_corrections(&p.cinema_corrections, &file.cinema_corrections);
    ImportedPayload {
        payload: p,
        settings: file.settings,
        added,
        skipped,
    }
}
