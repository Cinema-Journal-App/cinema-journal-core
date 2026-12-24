use super::{crypto::*, merge_engine::merge_sync_payloads};
use crate::{Error, HttpRequest, HttpTransport, Result, models::*};
use base64::{Engine, engine::general_purpose::STANDARD};
use url::Url;

fn update_tag<'a>(value: &'a str, file: &Url) -> Option<&'a str> {
    let tag = value.trim_matches([' ', '\t']);
    if let Some(opaque) = tag.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return opaque
            .chars()
            .all(|c| matches!(c, '!' | '#'..='~' | '\u{80}'..='\u{ff}'))
            .then_some(tag);
    }
    // 坚果云按原值比对版本号，给裸 ETag 补引号会导致 If-Match 失败。
    let nutstore = file.host_str() == Some("dav.jianguoyun.com")
        && !tag.is_empty()
        && !matches!(tag.as_bytes(), [b'W' | b'w', b'/', ..])
        && tag
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._~+/=-".contains(&c));
    nutstore.then_some(tag)
}

pub fn webdav_sync(
    config: &SyncConfig,
    mut local: SyncPayload,
    transport: &dyn HttpTransport,
) -> Result<SyncPayload> {
    let mut base = Url::parse(&config.url).map_err(|_| Error::BadUrl)?;
    if !matches!(base.scheme(), "http" | "https") {
        return Err(Error::BadUrl);
    }
    base.path_segments_mut()
        .map_err(|_| Error::BadUrl)?
        .pop_if_empty()
        .push("movie-tracker")
        .push("");
    let file = base.join("snapshot.json.enc").map_err(|_| Error::BadUrl)?;
    let auth = format!(
        "Basic {}",
        STANDARD.encode(format!("{}:{}", config.username, config.password))
    );
    let request =
        |method, url: &Url| HttpRequest::new(method, url.as_str()).header("Authorization", &auth);
    let status = transport.send(request("MKCOL", &base))?.status;
    if !matches!(status, 201 | 405 | 409) {
        return Err(Error::HttpStatus(status));
    }

    if !config.sync_api_keys {
        local.api_keys = None;
    }
    let for_device = |mut p: SyncPayload| {
        if !config.sync_api_keys {
            p.api_keys = None;
        }
        p
    };
    for _ in 0..3 {
        let response = transport.send(request("GET", &file).header("Cache-Control", "no-cache"))?;
        let (merged, condition, tag) = match response.status {
            404 => (local.clone(), "If-None-Match", "*"),
            200 => {
                let mut remote =
                    parse_sync_payload(&decrypt_text(&response.body, &config.passphrase)?)?;
                let merged = merge_sync_payloads(&remote, &local);
                // 记录、校正在时间相同时仍可能决出新值。仅消除顺序差异后比较完整内容。
                remote.records.sort_unstable_by(|a, b| a.id.cmp(&b.id));
                remote.tombstones.sort_unstable_by(|a, b| a.id.cmp(&b.id));
                if merged == remote {
                    return Ok(for_device(merged));
                }
                let tag = response
                    .header("ETag")
                    .and_then(|value| update_tag(value, &file))
                    .ok_or(Error::MissingVersion)?;
                (merged, "If-Match", tag)
            }
            code => return Err(Error::HttpStatus(code)),
        };
        let mut put = request("PUT", &file)
            .header(condition, tag)
            .header("Content-Type", "application/octet-stream");
        put.body = Some(encrypt_text(
            &serde_json::to_string(&merged)?,
            &config.passphrase,
        )?);
        if transport.should_cancel() {
            return Err(Error::Cancelled);
        }
        match transport.send(put)?.status {
            200..=299 => return Ok(for_device(merged)),
            412 => continue,
            code => return Err(Error::HttpStatus(code)),
        }
    }
    Err(Error::Conflict)
}
