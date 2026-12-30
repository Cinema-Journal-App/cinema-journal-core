use super::rules::normalize_date;
use chrono::{Datelike, Local};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;
use std::collections::HashSet;
use uuid::Uuid;

pub const SUPPORTED_CURRENCIES: [&str; 8] =
    ["CNY", "HKD", "MOP", "TWD", "USD", "EUR", "JPY", "KRW"];
pub const CURRENCY_NAMES: [&str; 8] = [
    "人民币 ¥",
    "港币 HK$",
    "澳门币 MOP$",
    "新台币 NT$",
    "美元 US$",
    "欧元 €",
    "日元 JP¥",
    "韩元 ₩",
];
pub const APPROX_CNY_RATES: [f64; 8] = [1., 0.92, 0.89, 0.22, 7.1, 7.7, 0.047, 0.0052];

fn cny() -> String {
    "CNY".into()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordCustomField {
    pub name: String,
    pub value: String,
}

pub(crate) fn clean_custom_fields(
    fields: Vec<RecordCustomField>,
) -> crate::Result<Vec<RecordCustomField>> {
    let mut rows = Vec::with_capacity(fields.len());
    for field in fields {
        let name = field.name.trim();
        let value = field.value.trim();
        if name.is_empty() && value.is_empty() {
            continue;
        }
        if name.is_empty() || value.is_empty() {
            return Err(crate::Error::InvalidFormat);
        }
        rows.push(RecordCustomField {
            name: name.to_owned(),
            value: value.to_owned(),
        });
    }
    Ok(rows)
}

// 与 Web sanitizeRecord 的字段顺序一致；同步平局比较使用这个顺序。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovieRecord {
    pub id: String,
    pub title: String,
    pub date: String,
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub cinema: String,
    #[serde(default)]
    pub hall: String,
    #[serde(default)]
    pub seat: String,
    #[serde(default, serialize_with = "price_number")]
    pub price: Option<f64>,
    #[serde(default = "cny")]
    pub currency: String,
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_fields: Vec<RecordCustomField>,
    pub special: Option<String>,
    #[serde(default)]
    pub region: String,
    pub year: i32,
    #[serde(default)]
    pub updated_at: i64,
}

fn price_number<S: Serializer>(price: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    match *price {
        Some(n) if n.fract() == 0. && n.abs() < i64::MAX as f64 => s.serialize_i64(n as i64),
        _ => price.serialize(s),
    }
}

impl MovieRecord {
    pub fn new(title: impl Into<String>, date: impl Into<String>) -> Self {
        let date = date.into();
        Self {
            id: Uuid::new_v4().to_string(),
            title: title.into(),
            year: derive_year(&date),
            date,
            format: String::new(),
            cinema: String::new(),
            hall: String::new(),
            seat: String::new(),
            price: None,
            currency: cny(),
            note: None,
            custom_fields: vec![],
            special: None,
            region: String::new(),
            updated_at: 0,
        }
    }

    pub fn cinema_id(&self) -> (&str, &str) {
        (self.region.trim(), self.cinema.trim())
    }

    pub fn approx_cny(&self) -> Option<f64> {
        approx_cny(self.price, &self.currency)
    }
}

pub fn derive_year(date: &str) -> i32 {
    date.trim()
        .get(..4)
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| Local::now().year())
}

pub fn currency_symbol(code: &str) -> String {
    SUPPORTED_CURRENCIES
        .iter()
        .position(|&s| s == code)
        .map(|i| CURRENCY_NAMES[i].split_once(' ').unwrap().1.to_owned())
        .unwrap_or_else(|| format!("{code} "))
}

pub fn format_price(price: Option<f64>, currency: &str) -> String {
    let Some(n) = price else { return "—".into() };
    let digits = if n.fract() == 0. { 0 } else { 2 };
    format!("{}{n:.digits$}", currency_symbol(currency))
}

pub fn approx_cny(price: Option<f64>, currency: &str) -> Option<f64> {
    let index = SUPPORTED_CURRENCIES
        .iter()
        .position(|&s| s == currency)
        .unwrap_or(0);
    price.map(|n| n * APPROX_CNY_RATES[index])
}

#[derive(Clone, Copy)]
pub(crate) enum RecordSource {
    Transfer,
    LegacySnapshot,
}
fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_owned(),
        Value::Number(n) => n.as_f64().map(|x| x.to_string()).unwrap_or_default(),
        _ => String::new(),
    }
}

pub(crate) fn nonempty(s: String) -> Option<String> {
    (!s.is_empty()).then_some(s)
}

pub(crate) fn number(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str()?.trim().parse().ok())
        .filter(|n| n.is_finite())
}

pub(crate) fn currency(value: &str) -> String {
    let upper = value.to_ascii_uppercase();
    if SUPPORTED_CURRENCIES.contains(&upper.as_str()) {
        upper
    } else {
        "CNY".into()
    }
}

fn sanitize(row: &Value, source: RecordSource) -> Option<MovieRecord> {
    let title = nonempty(text(&row["title"]))?;
    let date = normalize_date(&text(&row["date"]));
    let year = number(&row["year"])
        .filter(|n| n.fract() == 0.)
        .map(|n| n as i32)
        .unwrap_or_else(|| derive_year(&date));
    let mut id = match source {
        RecordSource::Transfer => text(&row["id"]),
        // Web v1 的数字 ID 只在单台设备内唯一。
        RecordSource::LegacySnapshot => row["id"].as_str().unwrap_or_default().trim().into(),
    };
    if id.is_empty() || id.chars().count() > 64 {
        id = Uuid::new_v4().to_string();
    }
    Some(MovieRecord {
        id,
        title,
        date,
        year,
        format: text(&row["format"]),
        cinema: text(&row["cinema"]),
        hall: text(&row["hall"]),
        seat: text(&row["seat"]),
        price: number(&row["price"]),
        currency: currency(&text(&row["currency"])),
        note: nonempty(text(&row["note"])),
        custom_fields: vec![],
        special: nonempty(text(&row["special"])),
        region: text(&row["region"]),
        updated_at: number(&row["updatedAt"]).unwrap_or_default().max(0.) as i64,
    })
}

pub(crate) fn sanitize_records(
    rows: &[Value],
    source: RecordSource,
) -> crate::Result<Vec<MovieRecord>> {
    let mut out = Vec::with_capacity(rows.len());
    let mut ids = HashSet::new();
    for row in rows {
        let Some(mut record) = sanitize(row, source) else {
            continue;
        };
        if !row["customFields"].is_null() {
            record.custom_fields =
                clean_custom_fields(serde_json::from_value(row["customFields"].clone())?)?;
        }
        if !ids.insert(record.id.clone()) {
            record.id = Uuid::new_v4().to_string();
            ids.insert(record.id.clone());
        }
        out.push(record);
    }
    Ok(out)
}
