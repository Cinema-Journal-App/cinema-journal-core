use super::{PosterEntries, PosterEntry, PosterMatch};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

pub type PosterCache = BTreeMap<String, Option<PosterMatch>>;

fn parse_match(value: &Value) -> Option<Option<PosterMatch>> {
    if value.is_null() {
        return Some(None);
    }
    Some(Some(PosterMatch {
        id: value["id"].as_i64()?,
        title: value["title"].as_str()?.into(),
        poster: value["poster"].as_str().map(str::to_owned),
        year: value["year"].as_i64().and_then(|n| n.try_into().ok()),
    }))
}

/// Web 海报缓存 v1 只有匹配对象和 null，均按自动匹配处理。
pub fn migrate_legacy_cache(raw: &Value) -> PosterEntries {
    raw.as_object()
        .into_iter()
        .flatten()
        .filter_map(|(key, value)| {
            Some((
                key.clone(),
                PosterEntry {
                    r#match: parse_match(value)?,
                    updated_at: 0,
                },
            ))
        })
        .collect()
}

pub fn sanitize_poster_entries(raw: &Value) -> PosterEntries {
    raw.as_object()
        .into_iter()
        .flatten()
        .filter_map(|(key, value)| {
            let matched = parse_match(value.get("match")?)?;
            let updated_at = value["updatedAt"].as_i64().unwrap_or_default().max(0);
            Some((
                key.clone(),
                PosterEntry {
                    r#match: matched,
                    updated_at,
                },
            ))
        })
        .collect()
}

/// 自动匹配不得覆盖已有的手动选择、清除标记或其他设备的自动结果。
pub fn set_poster_matches(entries: &mut PosterEntries, patch: PosterCache, manual: bool, now: i64) {
    for (key, matched) in patch {
        if manual {
            entries.insert(
                key,
                PosterEntry {
                    r#match: matched,
                    updated_at: now,
                },
            );
        } else {
            entries.entry(key).or_insert(PosterEntry {
                r#match: matched,
                updated_at: 0,
            });
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PosterSize {
    W92,
    W154,
    W185,
    #[default]
    W342,
    W500,
}

pub fn poster_url(path: Option<&str>, size: PosterSize) -> Option<String> {
    let width = match size {
        PosterSize::W92 => 92,
        PosterSize::W154 => 154,
        PosterSize::W185 => 185,
        PosterSize::W342 => 342,
        PosterSize::W500 => 500,
    };
    path.filter(|s| !s.is_empty())
        .map(|s| format!("https://image.tmdb.org/t/p/w{width}{s}"))
}
