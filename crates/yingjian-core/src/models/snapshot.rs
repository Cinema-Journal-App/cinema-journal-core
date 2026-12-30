use super::record::{RecordSource, number, sanitize_records};
use super::{CinemaCorrections, MovieRecord};
use crate::{Error, Result};
use serde::{Deserialize, Serialize, Serializer, ser::SerializeStruct};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

pub const SCHEMA_VERSION: u32 = 6;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tombstone {
    pub id: String,
    pub deleted_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PosterMatch {
    pub id: i64,
    pub poster: Option<String>,
    pub title: String,
    pub year: Option<i32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PosterEntry {
    pub r#match: Option<PosterMatch>,
    #[serde(default)]
    pub updated_at: i64,
}

pub type PosterEntries = BTreeMap<String, PosterEntry>;

pub fn poster_cache_key(title: &str, year: i32) -> String {
    format!("{title}|{year}")
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncedApiKey {
    pub value: String,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncedApiKeys {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tmdb: Option<SyncedApiKey>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub omdb: Option<SyncedApiKey>,
}

impl SyncedApiKeys {
    pub fn is_empty(&self) -> bool {
        self.tmdb.is_none() && self.omdb.is_none()
    }
    pub fn into_option(self) -> Option<Self> {
        (!self.is_empty()).then_some(self)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub records: Vec<MovieRecord>,
    #[serde(default)]
    pub tombstones: Vec<Tombstone>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(try_from = "Value")]
pub struct SyncPayload {
    pub records: Vec<MovieRecord>,
    pub tombstones: Vec<Tombstone>,
    pub posters: PosterEntries,
    pub cinema_corrections: CinemaCorrections,
    pub api_keys: Option<SyncedApiKeys>,
}

impl SyncPayload {
    pub fn required_schema(&self) -> u32 {
        let schema = self.schema_without_keys();
        if self.api_keys.as_ref().is_some_and(|k| !k.is_empty()) {
            schema.max(5)
        } else {
            schema
        }
    }

    pub(crate) fn schema_without_keys(&self) -> u32 {
        if self.records.iter().any(|r| !r.custom_fields.is_empty()) {
            6
        } else if !self.cinema_corrections.is_empty() {
            4
        } else {
            3
        }
    }
    /// None 表示未编辑，Some("") 表示主动清空。
    pub fn update_api_keys(&mut self, tmdb: Option<String>, omdb: Option<String>, now: i64) {
        let mut keys = self.api_keys.take().unwrap_or_default();
        for (slot, value) in [(&mut keys.tmdb, tmdb), (&mut keys.omdb, omdb)] {
            if let Some(value) = value
                && slot.as_ref().is_none_or(|s| value != s.value)
            {
                *slot = Some(SyncedApiKey {
                    value,
                    updated_at: now,
                });
            }
        }
        self.api_keys = keys.into_option();
    }

    pub fn seed_api_keys(&mut self, tmdb: &str, omdb: &str) {
        fn seed(value: &str) -> Option<SyncedApiKey> {
            (!value.is_empty()).then(|| SyncedApiKey {
                value: value.into(),
                updated_at: 0,
            })
        }
        self.api_keys = SyncedApiKeys {
            tmdb: seed(tmdb),
            omdb: seed(omdb),
        }
        .into_option();
    }
}

impl Serialize for SyncPayload {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let keys = self.api_keys.as_ref().filter(|k| !k.is_empty());
        let mut s = serializer.serialize_struct("SyncPayload", 5 + usize::from(keys.is_some()))?;
        s.serialize_field("schema", &self.required_schema())?;
        s.serialize_field("records", &self.records)?;
        s.serialize_field("tombstones", &self.tombstones)?;
        s.serialize_field("posters", &self.posters)?;
        s.serialize_field("cinemaCorrections", &self.cinema_corrections)?;
        if let Some(keys) = keys {
            s.serialize_field("apiKeys", keys)?;
        }
        s.end()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WirePayload {
    records: Vec<MovieRecord>,
    tombstones: Option<Vec<Tombstone>>,
    posters: Option<PosterEntries>,
    cinema_corrections: Option<CinemaCorrections>,
    api_keys: Option<SyncedApiKeys>,
}

impl TryFrom<Value> for SyncPayload {
    type Error = Error;
    fn try_from(raw: Value) -> Result<Self> {
        let schema = match raw.get("schema") {
            None | Some(Value::Null) => 3,
            Some(s) => serde_json::from_value::<u32>(s.clone())?,
        };
        if schema > SCHEMA_VERSION {
            return Err(Error::SchemaTooNew(schema));
        }
        if raw.is_array() || schema < 3 {
            let rows = raw
                .as_array()
                .or_else(|| raw["records"].as_array())
                .ok_or(Error::InvalidFormat)?;
            let mut p = Self {
                records: sanitize_records(rows, RecordSource::LegacySnapshot)?,
                ..Self::default()
            };
            let tombs = raw["tombstones"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|t| {
                    let id = t["id"].as_str()?.trim();
                    (!id.is_empty() && id.chars().count() <= 64).then(|| Tombstone {
                        id: id.into(),
                        deleted_at: number(&t["deletedAt"]).unwrap_or_default().max(0.) as i64,
                    })
                })
                .collect();
            restore_tombstones(&mut p, tombs);
            return Ok(p);
        }
        let wire: WirePayload = serde_json::from_value(raw)?;
        Ok(Self {
            records: wire.records,
            tombstones: wire.tombstones.unwrap_or_default(),
            posters: wire.posters.unwrap_or_default(),
            cinema_corrections: wire.cinema_corrections.unwrap_or_default(),
            api_keys: wire.api_keys.and_then(SyncedApiKeys::into_option),
        })
    }
}

pub fn parse_sync_payload(json: &str) -> Result<SyncPayload> {
    serde_json::from_str::<Value>(json)?.try_into()
}

pub fn restore_tombstones(payload: &mut SyncPayload, entries: Vec<Tombstone>) {
    let live: HashSet<_> = payload.records.iter().map(|r| &r.id).collect();
    let mut deleted = BTreeMap::<String, i64>::new();
    for t in payload
        .tombstones
        .drain(..)
        .chain(entries)
        .filter(|t| !live.contains(&t.id))
    {
        let time = deleted.entry(t.id).or_default();
        *time = (*time).max(t.deleted_at);
    }
    payload.tombstones = deleted
        .into_iter()
        .map(|(id, deleted_at)| Tombstone { id, deleted_at })
        .collect();
}

fn sorted(values: impl Iterator<Item = String>) -> String {
    let mut v: Vec<_> = values.collect();
    v.sort_unstable();
    v.join(",")
}

pub fn snapshot_key(records: &[MovieRecord], tombstones: &[Tombstone]) -> String {
    let records = sorted(records.iter().map(|r| format!("{}={}", r.id, r.updated_at)));
    let tombs = sorted(
        tombstones
            .iter()
            .map(|t| format!("{}~{}", t.id, t.deleted_at)),
    );
    format!("{records}|{tombs}")
}

/// 与 MovieTrackerCore 的同步比较串一致，包含明文 Key，仅在内存中比较。
pub fn sync_payload_key(p: &SyncPayload) -> String {
    let base = snapshot_key(&p.records, &p.tombstones);
    let posters = sorted(p.posters.iter().map(|(k, v)| {
        format!(
            "{k}={}{}",
            v.updated_at,
            if v.r#match.is_none() { "?" } else { "" }
        )
    }));
    let locations = sorted(
        p.cinema_corrections
            .iter()
            .map(|(k, v)| format!("{k}={}", v.updated_at)),
    );
    let mut slots = Vec::new();
    if let Some(keys) = &p.api_keys {
        for (name, key) in [("tmdb", &keys.tmdb), ("omdb", &keys.omdb)] {
            if let Some(k) = key {
                slots.push(format!("{name}={}:{}", k.updated_at, k.value));
            }
        }
    }
    format!("{base}#{posters}#{locations}#{}", slots.join(","))
}
