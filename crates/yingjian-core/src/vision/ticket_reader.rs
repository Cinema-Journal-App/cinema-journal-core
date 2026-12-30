use super::{TicketDraft, TicketField, provider, ticket_text::infer_year};
use crate::{
    Error, HttpRequest, HttpResponse, HttpTransport, Result,
    models::{
        record::SUPPORTED_CURRENCIES,
        rules::{FORMAT_OPTIONS, SPECIAL_HALL_OPTIONS, normalize_date},
    },
};
use chrono::{Datelike, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;
use url::Url;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct VisionConfig {
    pub provider: String,
    #[serde(rename = "baseURL")]
    pub base_url: Option<String>,
    pub api_key: String,
    pub model: String,
}

pub fn normalize_base_url(raw: &str) -> Option<String> {
    let mut base = raw.trim().trim_end_matches('/');
    for suffix in ["/chat/completions", "/models"] {
        if base.to_ascii_lowercase().ends_with(suffix) {
            base = base[..base.len() - suffix.len()].trim_end_matches('/');
        }
    }
    let url = Url::parse(base).ok()?;
    if !matches!(url.scheme(), "https" | "http")
        || !url.has_host()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    Some(url.as_str().trim_end_matches('/').into())
}

pub fn temperature_locked(model: &str) -> bool {
    re!(r"(?i)thinking|reasoner|k2\.\d|k3|\bo[134](-|$)|gpt-[56]").is_match(model)
}

pub fn prompt(today: NaiveDate, ocr_text: &str) -> String {
    let mut text = include_str!("prompt.txt")
        .trim_end()
        .replace("{formatOptions}", &FORMAT_OPTIONS.join("、"))
        .replace("{specialHallOptions}", &SPECIAL_HALL_OPTIONS.join("、"))
        .replace("{supportedCurrencies}", &SUPPORTED_CURRENCIES.join("、"))
        .replace(
            "{today}",
            &format!(
                "{} 年 {} 月 {} 日",
                today.year(),
                today.month(),
                today.day()
            ),
        );
    let hint = ocr_text.trim();
    if !hint.is_empty() {
        text.push_str("\n\n下面是手机本机文字识别（OCR）从这张图里读出的文字，可能有错字、顺序也可能乱，只用来对照截图里看不清的小字，以截图为准：\n<<<\n");
        text.extend(hint.chars().take(2000));
        text.push_str("\n>>>");
    }
    text
}

impl VisionConfig {
    pub fn model_name(&self) -> &str {
        let model = self.model.trim();
        if model.is_empty() {
            provider(&self.provider).default_model
        } else {
            model
        }
    }

    pub fn endpoint(&self) -> Option<String> {
        let provider = provider(&self.provider);
        match self
            .base_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(s) => normalize_base_url(s),
            None if provider.is_custom => None,
            None => Some(provider.base_url.into()),
        }
    }

    pub fn is_configured(&self) -> bool {
        !self.api_key.trim().is_empty()
            && self.endpoint().is_some()
            && !self.model_name().is_empty()
    }

    fn request(&self, method: &str, path: &str, timeout: u32) -> Result<HttpRequest> {
        let key = self.api_key.trim();
        if key.is_empty() {
            return Err(Error::MissingKey);
        }
        let endpoint = self.endpoint().ok_or(Error::MissingBaseUrl)?;
        let mut request = HttpRequest::new(method, format!("{endpoint}/{path}"))
            .header("Authorization", format!("Bearer {key}"));
        request.timeout_seconds = Some(timeout);
        Ok(request)
    }

    fn check_response(&self, response: HttpResponse, chat: bool) -> Result<String> {
        let service = provider(&self.provider);
        match response.status {
            200..=299 => Ok(response.body),
            401 => Err(Error::InvalidApiKey(service.name)),
            404 if chat => Err(Error::ModelNotFound(
                self.model_name().into(),
                service.default_model,
            )),
            status => Err(Error::VisionHttp(
                status,
                response.body.chars().take(120).collect(),
            )),
        }
    }

    pub fn available_models(&self, transport: &dyn HttpTransport) -> Result<Vec<String>> {
        let response = transport.send(self.request("GET", "models", 20)?)?;
        parse_models(&self.check_response(response, false)?)
    }

    fn chat_request(
        &self,
        jpeg_base64: &str,
        ocr_text: &str,
        today: NaiveDate,
        locked: bool,
    ) -> Result<HttpRequest> {
        let mut request = self
            .request("POST", "chat/completions", 120)?
            .header("Content-Type", "application/json");
        let model = self.model_name();
        if model.is_empty() {
            return Err(Error::MissingModel);
        }
        request.body=Some(json!({
            "model":model,
            "temperature":if locked{json!(1)}else{json!(0.1)},
            "messages":[{"role":"user","content":[
                {"type":"image_url","image_url":{"url":format!("data:image/jpeg;base64,{jpeg_base64}")}},
                {"type":"text","text":prompt(today,ocr_text)}
            ]}]
        }).to_string());
        Ok(request)
    }

    pub fn build_vlm_request(
        &self,
        jpeg_base64: &str,
        ocr_text: &str,
        today: NaiveDate,
    ) -> Result<HttpRequest> {
        self.chat_request(
            jpeg_base64,
            ocr_text,
            today,
            temperature_locked(self.model_name()),
        )
    }

    pub fn read(
        &self,
        jpeg_base64: &str,
        ocr_text: &str,
        today: NaiveDate,
        transport: &dyn HttpTransport,
    ) -> Result<TicketDraft> {
        let mut response =
            transport.send(self.build_vlm_request(jpeg_base64, ocr_text, today)?)?;
        if response.status == 400
            && !temperature_locked(self.model_name())
            && response.body.to_ascii_lowercase().contains("temperature")
        {
            response = transport.send(self.chat_request(jpeg_base64, ocr_text, today, true)?)?;
        }
        parse_vlm_response_on(&self.check_response(response, true)?, today)
    }
}

pub fn parse_models(input: &str) -> Result<Vec<String>> {
    #[derive(Deserialize)]
    struct Models {
        data: Option<Vec<Value>>,
    }
    let models: Models = serde_json::from_str(input)?;
    let mut seen = std::collections::HashSet::new();
    Ok(models
        .data
        .iter()
        .flatten()
        .filter_map(|m| m["id"].as_str())
        .filter(|id| !id.trim().is_empty() && seen.insert(*id))
        .map(str::to_owned)
        .collect())
}

pub fn model_choices(ids: &[String], recommended: &[&str]) -> Vec<String> {
    use icu_collator::{Collator, CollatorBorrowed};
    use icu_locale_core::Locale;
    use std::sync::LazyLock;
    static EN: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| {
        let locale: Locale = "en-u-kn-true".parse().unwrap();
        Collator::try_new(locale.into(), Default::default()).unwrap()
    });
    fn priority(id: &str) -> u8 {
        if re!(r"(?i)vision|-vl|flash|k2\.5|k3").is_match(id) {
            0
        } else if re!(r"(?i)gemini|gpt-[456]|qwen[34]|doubao|claude").is_match(id) {
            1
        } else {
            2
        }
    }
    let mut choices: Vec<_> = ids
        .iter()
        .filter(|id| {
            !recommended.contains(&id.as_str())
                && !re!(r"(?i)embedding|tts|whisper|rerank|moderation").is_match(id)
        })
        .map(|id| (priority(id), id))
        .collect();
    choices.sort_by(|(p, a), (q, b)| p.cmp(q).then_with(|| EN.compare(a, b)));
    choices.into_iter().map(|(_, id)| id.clone()).collect()
}

pub fn parse_vlm_response(data: &str) -> Result<TicketDraft> {
    parse_vlm_response_on(data, Local::now().date_naive())
}

fn parse_vlm_response_on(data: &str, today: NaiveDate) -> Result<TicketDraft> {
    let response: Value = serde_json::from_str(data).map_err(|_| Error::NoResult)?;
    let content = response["choices"][0]["message"]["content"]
        .as_str()
        .ok_or(Error::NoResult)?;
    parse_draft_on(content, today)
}

pub fn price(value: &Value) -> Option<f64> {
    let n = if let Some(s) = value.as_str() {
        let halfwidth = s.nfkc().collect::<String>();
        re!(r"\d+(\.\d+)?")
            .find(&halfwidth)?
            .as_str()
            .parse()
            .ok()?
    } else {
        value.as_f64()?
    };
    (n.is_finite() && n >= 0.).then_some(n)
}

pub fn parse_draft(content: &str) -> Result<TicketDraft> {
    parse_draft_on(content, Local::now().date_naive())
}

fn parse_draft_on(content: &str, today: NaiveDate) -> Result<TicketDraft> {
    let text = re!(r"(?i)\x60\x60\x60(?:json)?").replace_all(content, "");
    let Some((start, end)) = text.find('{').zip(text.rfind('}')).filter(|(i, j)| i < j) else {
        return Err(Error::NoResult);
    };
    let data: serde_json::Map<String, Value> =
        serde_json::from_str(&text[start..=end]).map_err(|_| Error::Unparsable)?;
    let field = |k: &str| {
        data.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
    };
    let optional = |k: &str| (!field(k).is_empty()).then(|| field(k).to_owned());
    let currency = field("currency").to_ascii_uppercase();
    let mut draft = TicketDraft {
        title: field("title").into(),
        date: normalize_date(field("date")),
        format: optional("format").unwrap_or_else(|| "2D".into()),
        cinema: field("cinema").into(),
        hall: field("hall").into(),
        seat: field("seat").into(),
        price: data.get("price").and_then(price),
        currency: if SUPPORTED_CURRENCIES.contains(&currency.as_str()) {
            currency
        } else {
            "CNY".into()
        },
        note: optional("note"),
        special: optional("special"),
        city: field("city")
            .strip_suffix('市')
            .unwrap_or_else(|| field("city"))
            .into(),
        uncertain: data
            .get("uncertain")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| {
                serde_json::from_value(Value::String(v.as_str()?.trim().to_ascii_lowercase())).ok()
            })
            .collect(),
    };
    if let Some(parts) = re!(r"^([0-9]{1,2})\.([0-9]{1,2})$").captures(field("date")) {
        let month = parts[1].parse().unwrap();
        let day = parts[2].parse().unwrap();
        draft.date = infer_year(month, day, today).unwrap_or_default();
        if !draft.date.is_empty() {
            draft.uncertain.insert(TicketField::Date);
        }
    }
    Ok(draft)
}
