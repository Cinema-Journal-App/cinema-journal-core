use super::{TmdbClient, omdb_ratings};
use crate::{Error, HttpTransport};
use serde::Serialize;

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "status", content = "message", rename_all = "camelCase")]
pub enum KeyCheck {
    Ok(String),
    Warning(String),
    Failed(String),
}

pub fn check_tmdb_key(key: &str, transport: &dyn HttpTransport) -> KeyCheck {
    let client = TmdbClient { key, transport };
    match client.check_key() {
        Ok(()) => KeyCheck::Ok("可以用".into()),
        Err(Error::InvalidApiKey(_)) if key.starts_with("eyJ") => {
            KeyCheck::Failed("这是 v4 读取令牌，这里要填它上面那个 32 位的 API Key".into())
        }
        Err(Error::InvalidApiKey(_)) => {
            KeyCheck::Failed("TMDB 不认这个 Key，请检查后重新填写".into())
        }
        Err(e) => KeyCheck::Failed(e.to_string()),
    }
}
pub fn check_omdb_key(key: &str, transport: &dyn HttpTransport) -> KeyCheck {
    match omdb_ratings(key, "tt0111161", transport) {
        Ok(_) => KeyCheck::Ok("可以用".into()),
        Err(Error::InvalidApiKey(_)) => {
            KeyCheck::Failed("OMDb 不认这个 Key。新申请的 Key 要先点邮件里的链接激活".into())
        }
        Err(Error::LimitReached) => {
            KeyCheck::Warning("Key 有效，但今天的请求次数用完了，明天恢复".into())
        }
        Err(e) => KeyCheck::Failed(e.to_string()),
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct VisionKeyCheck {
    pub check: KeyCheck,
    pub models: Vec<String>,
    pub choices: Vec<String>,
}

pub fn check_vision_key(
    config: &crate::vision::VisionConfig,
    transport: &dyn HttpTransport,
) -> VisionKeyCheck {
    match config.available_models(transport) {
        Ok(models) => {
            let wanted = config.model_name();
            let check = if wanted.is_empty() {
                KeyCheck::Warning(format!(
                    "Key 有效（共 {} 个可用模型），请在下方选择或填写模型",
                    models.len()
                ))
            } else if models.is_empty() || models.iter().any(|m| m == wanted) {
                KeyCheck::Ok(format!("可以用，模型 {wanted}"))
            } else {
                KeyCheck::Warning(format!(
                    "Key 有效，但列表里没找到 {wanted}，可在下方直接点选可用模型"
                ))
            };
            let choices = crate::vision::model_choices(
                &models,
                crate::vision::provider(&config.provider).models,
            );
            VisionKeyCheck {
                check,
                models,
                choices,
            }
        }
        Err(e) => VisionKeyCheck {
            check: KeyCheck::Failed(e.to_string()),
            models: Vec::new(),
            choices: Vec::new(),
        },
    }
}
