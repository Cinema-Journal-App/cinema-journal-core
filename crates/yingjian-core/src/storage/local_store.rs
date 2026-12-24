use crate::{Result, models::*};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KeyUpdate {
    updated_at: i64,
    cleared: bool,
}

impl From<&SyncedApiKey> for KeyUpdate {
    fn from(key: &SyncedApiKey) -> Self {
        Self {
            updated_at: key.updated_at,
            cleared: key.value.is_empty(),
        }
    }
}

fn restore(meta: Option<KeyUpdate>, value: &str) -> Option<SyncedApiKey> {
    if value.is_empty() {
        meta.filter(|m| m.cleared).map(|m| SyncedApiKey {
            value: String::new(),
            updated_at: m.updated_at,
        })
    } else {
        let updated_at = meta.filter(|m| !m.cleared).map_or(0, |m| m.updated_at);
        Some(SyncedApiKey {
            value: value.into(),
            updated_at,
        })
    }
}

#[derive(Default, Deserialize)]
struct LocalMetadata {
    #[serde(rename = "localTMDB")]
    tmdb: Option<KeyUpdate>,
    #[serde(rename = "localOMDb")]
    omdb: Option<KeyUpdate>,
}

// 落盘只序列化列出的字段，Key 只提供时间戳及清除标记。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LocalSnapshot<'a> {
    schema: u32,
    records: &'a [MovieRecord],
    tombstones: &'a [Tombstone],
    posters: &'a PosterEntries,
    cinema_corrections: &'a CinemaCorrections,
    #[serde(rename = "localTMDB", skip_serializing_if = "Option::is_none")]
    tmdb: Option<KeyUpdate>,
    #[serde(rename = "localOMDb", skip_serializing_if = "Option::is_none")]
    omdb: Option<KeyUpdate>,
}

pub struct LocalStore {
    path: PathBuf,
}

impl LocalStore {
    pub fn new(directory: impl AsRef<Path>) -> Result<Self> {
        fs::create_dir_all(directory.as_ref())?;
        Ok(Self {
            path: directory.as_ref().join("snapshot.json"),
        })
    }

    pub fn load(&self, sync_api_keys: bool, tmdb_key: &str, omdb_key: &str) -> Result<SyncPayload> {
        let json = match fs::read_to_string(&self.path) {
            Ok(json) => json,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let mut p = SyncPayload::default();
                if sync_api_keys {
                    p.seed_api_keys(tmdb_key, omdb_key);
                }
                return Ok(p);
            }
            Err(e) => return Err(e.into()),
        };
        let mut payload = parse_sync_payload(&json)?;
        payload.api_keys = None;
        if sync_api_keys {
            let meta: LocalMetadata = if json.trim_start().starts_with('[') {
                LocalMetadata::default()
            } else {
                serde_json::from_str(&json)?
            };
            payload.api_keys = SyncedApiKeys {
                tmdb: restore(meta.tmdb, tmdb_key),
                omdb: restore(meta.omdb, omdb_key),
            }
            .into_option();
        }
        Ok(payload)
    }

    pub fn save(&self, p: &SyncPayload) -> Result<()> {
        let keys = p.api_keys.as_ref();
        let disk = LocalSnapshot {
            schema: if p.cinema_corrections.is_empty() {
                3
            } else {
                4
            },
            records: &p.records,
            tombstones: &p.tombstones,
            posters: &p.posters,
            cinema_corrections: &p.cinema_corrections,
            tmdb: keys.and_then(|k| k.tmdb.as_ref()).map(Into::into),
            omdb: keys.and_then(|k| k.omdb.as_ref()).map(Into::into),
        };
        let bytes = serde_json::to_vec_pretty(&disk)?;
        let tmp = self.path.with_extension(format!("{}.tmp", Uuid::new_v4()));
        if let Err(e) = fs::write(&tmp, bytes).and_then(|_| fs::rename(&tmp, &self.path)) {
            let _ = fs::remove_file(tmp);
            return Err(e.into());
        }
        Ok(())
    }
}
