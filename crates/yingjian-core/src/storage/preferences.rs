use super::AppBackupSettings;
use crate::vision::{PROVIDERS, normalize_base_url};
use serde::{Deserialize, Serialize};

#[derive(Default, Deserialize, Serialize)]
pub struct KeyChanges {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tmdb: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub omdb: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppliedPreferences {
    pub settings: AppBackupSettings,
    pub keep_gateway: bool,
    pub key_changes: KeyChanges,
}

fn union(current: &mut Option<Vec<String>>, imported: Option<Vec<String>>) {
    if let Some(items) = imported {
        let values = current.get_or_insert_default();
        for item in items {
            if !values.contains(&item) {
                values.push(item);
            }
        }
    }
}

/// 只传入是否已保存自定义网关凭据。凭据本身不进入导入、备份或地址比较。
pub fn apply_preferences(
    mut current: AppBackupSettings,
    mut imported: AppBackupSettings,
    has_custom_key: bool,
) -> AppliedPreferences {
    imported.trim_keys();
    if matches!(
        imported.appearance.as_deref(),
        Some("light" | "dark" | "system")
    ) {
        current.appearance = imported.appearance;
    }
    if matches!(imported.home_layout.as_deref(), Some("wall" | "tickets")) {
        current.home_layout = imported.home_layout;
    }
    if matches!(imported.vision_mode.as_deref(), Some("cloud" | "local")) {
        current.vision_mode = imported.vision_mode;
    }
    for provider in PROVIDERS {
        if imported.vision_provider.as_deref() == Some(provider.id) {
            current.vision_provider = Some(provider.id.into());
        }
        if let Some(model) = imported
            .vision_models
            .as_ref()
            .and_then(|m| m.get(provider.id))
        {
            current
                .vision_models
                .get_or_insert_default()
                .insert(provider.id.into(), model.trim().into());
        }
    }

    let url = imported
        .vision_custom_base_url
        .as_deref()
        .and_then(normalize_base_url);
    let keep_gateway = has_custom_key
        && url.is_some()
        && url
            != current
                .vision_custom_base_url
                .as_deref()
                .and_then(normalize_base_url);
    if url.is_some() && !keep_gateway {
        current.vision_custom_base_url = url;
    }
    union(
        &mut current.ignored_cinema_merges,
        imported.ignored_cinema_merges,
    );
    union(
        &mut current.ignored_title_fixes,
        imported.ignored_title_fixes,
    );
    union(
        &mut current.ignored_match_reviews,
        imported.ignored_match_reviews,
    );
    if let Some(aliases) = imported.ticket_aliases {
        let values = current.ticket_aliases.get_or_insert_default();
        values.titles.extend(aliases.titles);
        values.cinemas.extend(aliases.cinemas);
        values.halls.extend(aliases.halls);
    }

    let mut key_changes = KeyChanges::default();
    for (old, new, changed) in [
        (
            &mut current.tmdb_key,
            imported.tmdb_key,
            &mut key_changes.tmdb,
        ),
        (
            &mut current.omdb_key,
            imported.omdb_key,
            &mut key_changes.omdb,
        ),
    ] {
        if new.is_some() && new != *old {
            old.clone_from(&new);
            *changed = new;
        }
    }
    AppliedPreferences {
        settings: current,
        keep_gateway,
        key_changes,
    }
}
