use super::{
    MovieRecord, SyncPayload, Tombstone,
    record::{RecordCustomField, clean_custom_fields, currency, derive_year, nonempty},
    rules::{learn_region_map, normalize_date},
};
use crate::{Error, Result};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use uuid::Uuid;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RecordDraft {
    pub title: String,
    pub date: String,
    pub cinema: String,
    pub region: String,
    pub hall: String,
    pub seat: String,
    pub format: Option<String>,
    pub special: Option<String>,
    pub price_text: String,
    pub currency: String,
    pub note: Option<String>,
    pub custom_fields: Option<Vec<RecordCustomField>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedRecord<'a> {
    pub record: MovieRecord,
    pub duplicate: Option<&'a MovieRecord>,
    pub completion_id: Option<&'a str>,
}

fn parse_price(input: &str) -> Option<f64> {
    let half: String = input.trim().nfkc().collect();
    half.trim_start_matches('¥')
        .trim()
        .replace(['。', '｡', ','], ".")
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
}

fn optional_trim(value: Option<String>) -> Option<String> {
    value.and_then(|s| nonempty(s.trim().to_owned()))
}

/// 手填只提示同片同日。票面有完整日期时，还可补全同月缺日的原记录。
pub(crate) fn record_matches<'a>(
    records: &'a [MovieRecord],
    title: &str,
    date: &str,
    region: &str,
) -> (Option<&'a MovieRecord>, Option<&'a MovieRecord>) {
    if title.trim().is_empty() || date.is_empty() {
        return (None, None);
    }
    let same_title = || records.iter().filter(|r| r.title.trim() == title.trim());
    let duplicate = same_title().find(|r| normalize_date(&r.date) == date);
    let completion = if date.len() == 10 {
        // 同片同日仍然提醒，识票补全只能选本地或尚未填写城市的记录。
        let local = || {
            same_title().filter(|r| {
                region.is_empty()
                    || matches!(r.region.trim(), "" | "未知")
                    || r.region.trim() == region
            })
        };
        local()
            .find(|r| normalize_date(&r.date) == date)
            .or_else(|| {
                local().find(|r| {
                    let candidate = normalize_date(&r.date);
                    candidate.ends_with(".?") && candidate.starts_with(&date[..7])
                })
            })
    } else {
        None
    };
    (duplicate, completion)
}

pub fn prepare_record<'a>(
    records: &'a [MovieRecord],
    draft: RecordDraft,
    editing_id: &str,
) -> Result<PreparedRecord<'a>> {
    let title = draft.title.trim().to_owned();
    let date = normalize_date(&draft.date);
    let check_day = date.strip_suffix('?').map(|m| format!("{m}01"));
    if title.is_empty()
        || NaiveDate::parse_from_str(check_day.as_deref().unwrap_or(&date), "%Y.%m.%d").is_err()
    {
        return Err(Error::InvalidFormat);
    }
    let cinema = draft.cinema.trim().to_owned();
    let mut region = draft.region.trim().to_owned();
    let editing = if editing_id.is_empty() {
        None
    } else {
        records.iter().find(|r| r.id == editing_id)
    };
    if region.is_empty() && !cinema.is_empty() && editing.is_none_or(|r| r.cinema.trim() != cinema)
    {
        region = learn_region_map(records.iter().filter(|r| r.cinema.trim() == cinema))
            .remove(&cinema)
            .unwrap_or_default();
    }
    let (duplicate, completion) = if editing_id.is_empty() {
        record_matches(records, &title, &date, &region)
    } else {
        (None, None)
    };
    let completion_id = completion.map(|r| r.id.as_str());
    let record = MovieRecord {
        id: editing_id.to_owned(),
        title,
        year: derive_year(&date),
        date,
        format: draft.format.as_deref().unwrap_or("2D").trim().to_owned(),
        cinema,
        region,
        hall: draft.hall.trim().to_owned(),
        seat: draft.seat.trim().to_owned(),
        special: optional_trim(draft.special),
        price: parse_price(&draft.price_text),
        currency: currency(draft.currency.trim()),
        note: optional_trim(draft.note),
        custom_fields: match draft.custom_fields {
            Some(fields) => clean_custom_fields(fields)?,
            None => editing.map(|r| r.custom_fields.clone()).unwrap_or_default(),
        },
        updated_at: 0,
    };
    Ok(PreparedRecord {
        record,
        duplicate,
        completion_id,
    })
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deletion {
    pub record: MovieRecord,
    pub deleted_at: i64,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum RecordChange {
    Save { record: MovieRecord },
    Delete { id: String },
    Undo { deletion: Deletion },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangedRecord {
    pub id: String,
    pub changed: bool,
    pub deletion: Option<Deletion>,
    // 宿主只转交快照，不需要解析或重新拼装同步字段。
    pub payload_json: String,
}

pub fn apply_record_change(
    mut payload: SyncPayload,
    action: RecordChange,
    now: i64,
) -> Result<ChangedRecord> {
    let mut deletion = None;
    let mut changed = true;
    let id = match action {
        RecordChange::Save { mut record } => {
            if record.title.trim().is_empty() {
                return Err(Error::InvalidFormat);
            }
            record.year = derive_year(&record.date);
            if record.id.is_empty() {
                record.id = Uuid::new_v4().to_string();
                record.updated_at = now;
                let id = record.id.clone();
                payload.records.push(record);
                id
            } else {
                let current = payload
                    .records
                    .iter_mut()
                    .find(|r| r.id == record.id)
                    .ok_or(Error::NoResult)?;
                record.updated_at = current.updated_at;
                changed = *current != record;
                if changed {
                    record.updated_at = now;
                    *current = record;
                }
                current.id.clone()
            }
        }
        RecordChange::Delete { id } => {
            let index = payload
                .records
                .iter()
                .position(|r| r.id == id)
                .ok_or(Error::NoResult)?;
            deletion = Some(Deletion {
                record: payload.records.remove(index),
                deleted_at: now,
            });
            payload.tombstones.push(Tombstone {
                id: id.clone(),
                deleted_at: now,
            });
            id
        }
        RecordChange::Undo { deletion: removed } => {
            let mut record = removed.record;
            let id = record.id.clone();
            let position = payload
                .tombstones
                .iter()
                .position(|t| t.id == id && t.deleted_at == removed.deleted_at)
                .ok_or(Error::NoResult)?;
            payload.tombstones.remove(position);
            record.updated_at = now.max(removed.deleted_at.saturating_add(1));
            payload.records.push(record);
            id
        }
    };
    Ok(ChangedRecord {
        id,
        changed,
        deletion,
        payload_json: serde_json::to_string(&payload)?,
    })
}
