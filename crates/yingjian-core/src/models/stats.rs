use super::{
    MovieRecord,
    brands::{cinema_chain, is_unknown_cinema},
    filter::title_cmp,
    format::{format_brand_color, format_category},
    record::approx_cny,
    rules::ranked_values,
};
use serde::Serialize;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashSet},
};

#[derive(Debug, Serialize)]
pub struct CurrencySpend {
    pub currency: String,
    pub total: f64,
    pub count: usize,
    pub average: f64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearTrendPoint {
    pub year: i32,
    pub count: usize,
    pub cny_spend: f64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthTrendPoint {
    pub month: u8,
    pub count: usize,
    pub cny_spend: f64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatSlice {
    pub category: &'static str,
    pub count: usize,
    pub share: f64,
    pub color_hex: u32,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CinemaRank {
    pub name: String,
    pub chain: String,
    pub region: String,
    pub count: usize,
    pub latest_date: String,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RewatchRank {
    pub title: String,
    pub count: usize,
    #[serde(rename = "recordIDs")]
    pub record_ids: Vec<String>,
    pub latest_date: String,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearOverYear {
    pub previous_year: i32,
    pub max_month: u8,
    pub count: usize,
    pub previous_count: usize,
    pub cny_spend: f64,
    #[serde(rename = "previousCNYSpend")]
    pub previous_cny_spend: f64,
    pub count_delta: i64,
    pub count_percent: Option<i64>,
    pub spend_delta: i64,
    pub spend_percent: Option<i64>,
}
#[derive(Debug, Serialize)]
pub struct BusiestDay {
    pub month: u8,
    pub day: u8,
    pub count: usize,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MovieStats {
    pub selected_year: Option<i32>,
    pub available_years: Vec<i32>,
    pub total_screenings: usize,
    pub unique_films: usize,
    pub unique_cinemas: usize,
    pub unique_regions: usize,
    pub spending: Vec<CurrencySpend>,
    pub has_foreign_currency: bool,
    pub yearly_trend: Vec<YearTrendPoint>,
    pub monthly_trend: Vec<MonthTrendPoint>,
    pub formats: Vec<FormatSlice>,
    pub top_cinemas: Vec<CinemaRank>,
    pub rewatched: Vec<RewatchRank>,
    pub yoy: Option<YearOverYear>,
    pub day_counts: BTreeMap<String, usize>,
    pub day_records: BTreeMap<String, Vec<String>>,
    pub active_days: usize,
    pub busiest_day: Option<BusiestDay>,
}

pub fn viewing_year(r: &MovieRecord) -> i32 {
    r.date
        .get(..4)
        .and_then(|s| s.parse().ok())
        .unwrap_or(r.year)
}
fn month(date: &str) -> Option<u8> {
    let mut pieces = date.split('.');
    let year = pieces.next()?;
    if year.len() != 4 || year.parse::<i32>().is_err() {
        return None;
    }
    pieces.next()?.parse().ok().filter(|m| (1..=12).contains(m))
}
fn day_key(date: &str, year: i32) -> Option<(u8, u8)> {
    let mut pieces = date.split('.');
    if pieces.next()?.parse::<i32>().ok()? != year {
        return None;
    }
    let m = pieces.next()?.parse().ok()?;
    let d = pieces.next()?.parse().ok()?;
    ((1..=12).contains(&m) && (1..=31).contains(&d) && pieces.next().is_none()).then_some((m, d))
}
fn normalized_currency(r: &MovieRecord) -> String {
    match r.currency.trim() {
        "" => "CNY".into(),
        s => s.to_uppercase(),
    }
}
fn cny_spend(r: &MovieRecord) -> f64 {
    if normalized_currency(r) == "CNY" {
        r.price.unwrap_or_default()
    } else {
        0.
    }
}

fn year_over_year(
    year: i32,
    records: &[MovieRecord],
    selected: &[&MovieRecord],
) -> Option<YearOverYear> {
    let previous_year = year.checked_sub(1)?;
    let prev: Vec<_> = records
        .iter()
        .filter(|r| viewing_year(r) == previous_year)
        .collect();
    if selected.is_empty() || prev.is_empty() {
        return None;
    }
    let max_month = selected
        .iter()
        .filter_map(|r| month(&r.date))
        .max()
        .unwrap_or(12);
    let mut previous_count = 0;
    let mut previous_cny_spend = 0.;
    for r in prev
        .into_iter()
        .filter(|r| month(&r.date).is_none_or(|m| m <= max_month))
    {
        previous_count += 1;
        previous_cny_spend += cny_spend(r);
    }
    let count = selected.len();
    let cny_spend: f64 = selected.iter().map(|r| cny_spend(r)).sum();
    let count_delta = count as i64 - previous_count as i64;
    let prev_spend = previous_cny_spend.round() as i64;
    let spend_delta = (cny_spend.round() as i64).saturating_sub(prev_spend);
    let percent = |delta: i64, base: i64| {
        (base > 0).then(|| (delta as f64 / base as f64 * 100.).round() as i64)
    };
    Some(YearOverYear {
        previous_year,
        max_month,
        count,
        previous_count,
        cny_spend,
        previous_cny_spend,
        count_delta,
        count_percent: percent(count_delta, previous_count as i64),
        spend_delta,
        spend_percent: percent(spend_delta, prev_spend),
    })
}

pub fn compute_stats(records: &[MovieRecord], year: Option<i32>) -> MovieStats {
    MovieStats::new(records, year, 10, 10)
}

impl MovieStats {
    pub fn new(
        records: &[MovieRecord],
        year: Option<i32>,
        cinema_limit: usize,
        rewatch_limit: usize,
    ) -> Self {
        let mut years = BTreeMap::<i32, YearTrendPoint>::new();
        let mut selected = vec![];
        for r in records {
            let y = viewing_year(r);
            let point = years.entry(y).or_insert(YearTrendPoint {
                year: y,
                count: 0,
                cny_spend: 0.,
            });
            point.count += 1;
            point.cny_spend += cny_spend(r);
            if year.is_none_or(|q| q == y) {
                selected.push(r);
            }
        }
        let total_screenings = selected.len();
        let mut monthly_trend: Vec<_> = (1..=12)
            .map(|month| MonthTrendPoint {
                month,
                count: 0,
                cny_spend: 0.,
            })
            .collect();
        let mut spend = BTreeMap::<String, (f64, usize)>::new();
        let mut by_cinema = BTreeMap::<&str, Vec<&MovieRecord>>::new();
        let mut by_title = BTreeMap::<&str, Vec<&MovieRecord>>::new();
        let mut regions = HashSet::new();
        let mut categories = BTreeMap::<&str, usize>::new();
        let mut days = BTreeMap::<(u8, u8), Vec<&MovieRecord>>::new();
        for &r in &selected {
            if let Some(price) = r.price {
                let (total, count) = spend.entry(normalized_currency(r)).or_default();
                *total += price;
                *count += 1;
            }
            if let Some(m) = month(&r.date) {
                let point = &mut monthly_trend[m as usize - 1];
                point.count += 1;
                point.cny_spend += cny_spend(r);
            }
            if let Some(day) = year.and_then(|y| day_key(&r.date, y)) {
                days.entry(day).or_default().push(r);
            }
            *categories
                .entry(format_category(&r.format, r.special.as_deref()))
                .or_default() += 1;
            let title = r.title.trim();
            if !title.is_empty() {
                by_title.entry(title).or_default().push(r);
            }
            if !is_unknown_cinema(&r.cinema) {
                by_cinema.entry(&r.cinema).or_default().push(r);
                let region = r.region.trim();
                if !region.is_empty() {
                    regions.insert(region);
                }
            }
        }
        let mut spending: Vec<_> = spend
            .into_iter()
            .map(|(currency, (total, count))| CurrencySpend {
                currency,
                total,
                count,
                average: total / count as f64,
            })
            .collect();
        spending.sort_by(|a, b| {
            let cny =
                |s: &CurrencySpend| approx_cny(Some(s.total), &s.currency).unwrap_or_default();
            cny(b)
                .total_cmp(&cny(a))
                .then_with(|| (b.currency == "CNY").cmp(&(a.currency == "CNY")))
                .then_with(|| a.currency.cmp(&b.currency))
        });
        let mut formats: Vec<_> = categories
            .into_iter()
            .map(|(category, count)| FormatSlice {
                category,
                count,
                share: count as f64 / total_screenings as f64,
                color_hex: format_brand_color(category),
            })
            .collect();
        formats.sort_by_key(|p| Reverse(p.count));
        let unique_cinemas = by_cinema.len();
        let mut top_cinemas: Vec<_> = by_cinema
            .into_iter()
            .map(|(name, visits)| CinemaRank {
                name: name.into(),
                chain: cinema_chain(name),
                count: visits.len(),
                region: ranked_values(visits.iter().map(|r| r.region.as_str()))
                    .into_iter()
                    .next()
                    .unwrap_or_default(),
                latest_date: visits
                    .iter()
                    .map(|r| &r.date)
                    .max()
                    .cloned()
                    .unwrap_or_default(),
            })
            .collect();
        top_cinemas.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| title_cmp(&a.name, &b.name))
        });
        top_cinemas.truncate(cinema_limit);
        let unique_films = by_title.len();
        let mut rewatched: Vec<_> = by_title
            .into_iter()
            .filter(|(_, v)| v.len() > 1)
            .map(|(title, mut group)| {
                group.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.id.cmp(&b.id)));
                RewatchRank {
                    title: title.into(),
                    count: group.len(),
                    latest_date: group[0].date.clone(),
                    record_ids: group.iter().map(|r| r.id.clone()).collect(),
                }
            })
            .collect();
        rewatched.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| b.latest_date.cmp(&a.latest_date))
                .then_with(|| title_cmp(&a.title, &b.title))
        });
        rewatched.truncate(rewatch_limit);
        let busiest_day = days
            .iter()
            .max_by_key(|(day, group)| (group.len(), *day))
            .map(|(&(month, day), rows)| BusiestDay {
                month,
                day,
                count: rows.len(),
            });
        let active_days = days.len();
        let mut day_counts = BTreeMap::new();
        let mut day_records = BTreeMap::new();
        for ((m, d), mut group) in days {
            let key = format!("{m}-{d}");
            day_counts.insert(key.clone(), group.len());
            group.sort_by_key(|r| &r.id);
            day_records.insert(key, group.into_iter().map(|r| r.title.clone()).collect());
        }
        Self {
            selected_year: year,
            available_years: years.keys().rev().copied().collect(),
            total_screenings,
            unique_films,
            unique_cinemas,
            unique_regions: regions.len(),
            has_foreign_currency: spending.iter().any(|c| c.currency != "CNY"),
            spending,
            yearly_trend: years.into_values().collect(),
            monthly_trend,
            formats,
            top_cinemas,
            rewatched,
            yoy: year.and_then(|y| year_over_year(y, records, &selected)),
            day_counts,
            day_records,
            active_days,
            busiest_day,
        }
    }
}
