use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncConfig {
    pub url: String,
    pub username: String,
    pub password: String,
    pub passphrase: String,
    #[serde(default)]
    pub auto_sync: bool,
    #[serde(default, rename = "syncAPIKeys")]
    pub sync_api_keys: bool,
}

use super::SyncPayload;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncConfigChange {
    pub payload: SyncPayload,
    pub account_changed: bool,
    pub invalidate_sync: bool,
    pub keys_changed: bool,
}

impl SyncConfig {
    /// 账号由 WebDAV 地址和用户名共同确定，口令变更只使进行中的同步失效。
    pub fn apply_to(
        &self,
        previous: Option<&SyncConfig>,
        mut payload: SyncPayload,
        tmdb_key: &str,
        omdb_key: &str,
    ) -> SyncConfigChange {
        let account_changed =
            previous.is_none_or(|p| p.url != self.url || p.username != self.username);
        let reset =
            account_changed || previous.is_none_or(|p| p.sync_api_keys != self.sync_api_keys);
        let invalidate_sync = reset || previous.is_none_or(|p| p.passphrase != self.passphrase);
        let keys_changed = if reset {
            let old = payload.api_keys.take();
            if self.sync_api_keys {
                payload.seed_api_keys(tmdb_key, omdb_key);
            }
            old != payload.api_keys
        } else {
            false
        };
        SyncConfigChange {
            payload,
            account_changed,
            invalidate_sync,
            keys_changed,
        }
    }
}
