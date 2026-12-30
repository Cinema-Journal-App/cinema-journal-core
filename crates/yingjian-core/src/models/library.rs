//! 原生片库的只读视图。序号、日期、推荐与分组不进入同步文件。
use super::{
    CinemaCorrection, MovieRecord, PosterEntry, PosterMatch, SyncPayload,
    brands::{
        self, BrandResolution,
        FormatBrand::{self, *},
    },
    format::{format_brand_color, ticket_number},
    library_hero::{Slide, slides},
    record::{CURRENCY_NAMES, SUPPORTED_CURRENCIES, format_price},
    rules::{learn_region_map, normalize_date, ranked_values},
};
use chrono::{Datelike, NaiveDate};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Library<'a> {
    pub items: Vec<LibraryItem<'a>>,
    pub sections: Vec<Section>,
    pub featured: Vec<Slide<'a>>,
    pub can_shuffle: bool,
    pub cinemas: Vec<Cinema<'a>>,
    pub region_by_cinema: std::collections::BTreeMap<String, String>,
    pub regions: Vec<String>,
    pub custom_field_names: Vec<String>,
    pub formats: Vec<String>,
    pub region_count: usize,
    pub cinema_count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cinema<'a> {
    pub key: String,
    pub label: String,
    pub name: &'a str,
    pub region: String,
    pub halls: Vec<String>,
    pub visits: usize,
    pub first_date: &'a str,
    pub last_date: &'a str,
    pub spend: f64,
    pub formats: Vec<String>,
    pub chain: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub year: i32,
    pub start: usize,
    pub count: usize,
    pub spend: f64,
    pub has_foreign_currency: bool,
    pub spend_label: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryItem<'a> {
    pub record: &'a MovieRecord,
    pub ordinal: usize,
    pub year_ordinal: usize,
    pub viewing_year: i32,
    pub month: u32,
    #[serde(skip)]
    pub(super) day: Option<NaiveDate>,
    pub upcoming: bool,
    pub relative_date: Option<String>,
    pub short_date: String,
    pub full_date: String,
    pub spoken_date: String,
    pub spoken_price: String,
    pub short_format: &'static str,
    pub place_line: String,
    pub ticket_number: String,
    pub price_label: String,
    pub price_text: String,
    pub print: TicketPrint,
    pub poster: Option<&'a PosterMatch>,
    pub poster_updated_at: Option<i64>,
    pub poster_caption: String,
    pub poster_text: String,
    pub vertical: bool,
    pub top_color: String,
    pub bottom_color: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TicketPrint {
    pub chain_logo: Option<&'static str>,
    pub film_logo: Option<&'static str>,
    pub sound_logos: Vec<&'static str>,
    pub hall_logo: Option<&'static str>,
    pub primary_logo: Option<&'static str>,
    pub merged: bool,
    pub list_tint: String,
    pub summary_sounds: Vec<&'static str>,
    pub dimension: Option<&'static str>,
    pub extra: Option<String>,
    pub variant: Option<String>,
    pub category: &'static str,
    pub tint: String,
    pub film_color: String,
    pub hall_color: String,
    #[serde(skip)]
    short: &'static str,
}

fn dolby(b: Option<FormatBrand>) -> bool {
    matches!(b, Some(DolbyCinema | DolbyVisionAtmos | DolbyVision))
}
fn dolby_name(b: FormatBrand) -> &'static str {
    match b {
        DolbyVisionAtmos => "杜比视界+全景声",
        _ => b.spoken_name(),
    }
}
fn short_format(b: &BrandResolution) -> &'static str {
    let film = &b.film;
    let hall = b.hall.as_ref().and_then(|h| h.brand);
    let atmos = film.sound.contains(&DolbyAtmos);
    match b.category {
        "CINITY"
            if film
                .extra
                .iter()
                .chain(b.hall.iter().filter_map(|h| h.variant.as_ref()))
                .any(|v| v.to_ascii_uppercase().contains("LED")) =>
        {
            "CINITY LED"
        }
        "杜比视界" if dolby(film.brand) && dolby(hall) => dolby_name(hall.unwrap()),
        "杜比视界" if dolby(film.brand) => dolby_name(film.brand.unwrap()),
        "杜比视界" if atmos => "杜比全景声",
        "杜比视界" => film
            .dimension
            .or_else(|| hall.map(dolby_name))
            .unwrap_or("杜比视界"),
        "中国巨幕" => "巨幕",
        "LUXE 巨幕" => "LUXE",
        "Onyx LED" => "Onyx",
        "普通 2D" | "普通 3D" | "其他" if hall == Some(DolbyAtmos) || atmos => "杜比全景声",
        "普通 2D" => "2D",
        "普通 3D" => "3D",
        "其他" => "",
        label => label,
    }
}

pub(super) fn hall_caption(hall: Option<FormatBrand>, variant: String) -> String {
    if hall != Some(Imax) {
        return variant;
    }
    match variant.trim().to_ascii_lowercase().as_str() {
        "xenon" => "氙灯",
        "cola" | "commercial laser" => "商业激光",
        "xt" => "XT 激光",
        "gt" => "GT 激光",
        "laser" => "激光",
        "gt 胶片" | "gt film" | "gt 70mm" | "gt 15/70" | "15/70" => "GT 胶片",
        "70mm" => "70mm 胶片",
        "胶片" | "film" => "胶片",
        "dome" | "omnimax" | "球幕" => "球幕",
        _ => return variant,
    }
    .to_owned()
}

fn print_for(r: &MovieRecord) -> TicketPrint {
    let b = brands::resolve_brands_and_format(
        &r.cinema,
        &r.format,
        r.special.as_deref(),
        Some(&r.date),
    );
    let short = short_format(&b);
    let hall = b.hall.as_ref().and_then(|h| h.brand);
    let merged = match (hall, b.film.brand) {
        (Some(h), Some(f)) => h == f || dolby(hall) && dolby(b.film.brand),
        (None, None) => b
            .hall
            .as_ref()
            .and_then(|h| h.variant.as_ref())
            .zip(b.film.extra.as_ref())
            .is_some_and(|(variant, extra)| {
                !extra.is_empty() && variant.to_lowercase().contains(&extra.to_lowercase())
            }),
        _ => false,
    };
    let primary_logo = if merged && b.film.brand == Some(Cinity) && short == "CINITY LED" {
        Some("format-cinity-led")
    } else if merged {
        b.hall_logo
    } else {
        b.film_logo
    };
    let tint = if short.starts_with("杜比") {
        "杜比视界"
    } else {
        b.category
    };
    let summary_sounds = b
        .film
        .sound
        .iter()
        .zip(&b.sound_logos)
        .filter(|&(brand, _)| {
            Some(*brand) != hall
                && !(merged
                    && matches!(hall, Some(DolbyCinema | DolbyVisionAtmos))
                    && *brand == DolbyAtmos)
        })
        .map(|(_, logo)| *logo)
        .collect();
    let list_tint =
        if b.film.brand == Some(Imax) && !matches!(b.category, "IMAX 胶片" | "IMAX 球幕") {
            format_brand_color("IMAX 氙灯")
        } else if merged {
            b.hall_color.unwrap_or(b.film_color)
        } else {
            b.film_color
        };
    TicketPrint {
        merged,
        summary_sounds,
        list_tint: format!("#{list_tint:06X}"),
        chain_logo: b.chain_logo,
        film_logo: b.film_logo,
        sound_logos: b.sound_logos,
        hall_logo: b.hall_logo,
        primary_logo,
        dimension: b.film.dimension,
        extra: b.film.extra,
        variant: b
            .hall
            .and_then(|h| h.variant)
            .map(|variant| hall_caption(hall, variant)),
        category: b.category,
        tint: format!("#{:06X}", format_brand_color(tint)),
        film_color: format!("#{:06X}", b.film_color),
        hall_color: format!("#{:06X}", b.hall_color.unwrap_or(b.film_color)),
        short,
    }
}

pub(super) fn weekday(date: NaiveDate) -> &'static str {
    ["周一", "周二", "周三", "周四", "周五", "周六", "周日"]
        [date.weekday().num_days_from_monday() as usize]
}

fn spoken_price(r: &MovieRecord) -> String {
    let Some(price) = r.price else {
        return "未记录".into();
    };
    let unit = if r.currency == "CNY" {
        "元"
    } else {
        SUPPORTED_CURRENCIES
            .iter()
            .position(|&c| c == r.currency)
            .and_then(|i| CURRENCY_NAMES[i].split_once(' '))
            .map_or(r.currency.as_str(), |(name, _)| name)
    };
    let digits = if price.fract() == 0.0 { 0 } else { 2 };
    format!("{price:.digits$}{unit}")
}

fn color(hue: u32, s: f64, v: f64) -> String {
    let channel = |phase: f64| {
        let k = (phase + f64::from(hue) / 60.) % 6.;
        (255. * v * (1. - s * k.min(4. - k).clamp(0., 1.))).round() as u8
    };
    format!("#{:02X}{:02X}{:02X}", channel(5.), channel(3.), channel(1.))
}

fn make_item<'a>(
    r: &'a MovieRecord,
    today: NaiveDate,
    ordinal: usize,
    print: TicketPrint,
    entry: Option<&'a PosterEntry>,
) -> LibraryItem<'a> {
    let poster = entry.and_then(|e| e.r#match.as_ref());
    let date = normalize_date(&r.date);
    let viewing_year = date.get(..4).and_then(|s| s.parse().ok()).unwrap_or(r.year);
    let month = date.get(5..7).and_then(|s| s.parse().ok()).unwrap_or(0);
    let day = NaiveDate::parse_from_str(&date, "%Y.%m.%d").ok();
    let (short_date, full_date) = if let Some(d) = day {
        (
            d.format("%m.%d").to_string(),
            format!("{} {}", date, weekday(d)),
        )
    } else {
        (
            if month > 0 {
                format!("{month} 月")
            } else {
                date.clone()
            },
            date.replace('?', "？"),
        )
    };
    let chars: Vec<_> = r.title.chars().filter(|c| !c.is_whitespace()).collect();
    let vertical = (1..=6).contains(&chars.len())
        && chars
            .iter()
            .all(|c| c.is_numeric() || matches!(c,'\u{3400}'..='\u{4dbf}'|'\u{4e00}'..='\u{9fff}'));
    let poster_text = if vertical {
        chars
            .iter()
            .map(char::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        r.title.clone()
    };
    let hue = ticket_number(&r.title) % 360;
    LibraryItem {
        record: r,
        ordinal,
        year_ordinal: 0,
        viewing_year,
        month,
        day,
        upcoming: day.is_some_and(|d| d > today),
        relative_date: day
            .filter(|d| *d > today)
            .map(|d| match (d - today).num_days() {
                1 => "明天".into(),
                days => format!("{days} 天后"),
            }),
        short_date,
        full_date,
        spoken_date: match day {
            Some(d) => format!("{}年{}月{}日，{}", d.year(), d.month(), d.day(), weekday(d)),
            None if month > 0 && date.ends_with(".?") => {
                format!("{viewing_year}年{month}月，日期未记录")
            }
            None => date,
        },
        spoken_price: spoken_price(r),
        short_format: print.short,
        place_line: [r.region.as_str(), &r.hall, &r.seat]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
        ticket_number: format!("{:08}", ticket_number(&r.id)),
        price_label: format_price(r.price, &r.currency),
        price_text: r.price.map(|v| v.to_string()).unwrap_or_default(),
        print,
        poster,
        poster_updated_at: entry.map(|e| e.updated_at),
        poster_caption: poster
            .map(|m| {
                let mut parts = Vec::new();
                if m.title != r.title {
                    parts.push(m.title.clone());
                }
                if let Some(y) = m.year {
                    parts.push(format!("{y} 年上映"));
                }
                parts.join(" · ")
            })
            .unwrap_or_default(),
        poster_text,
        vertical,
        top_color: color(hue, 0.36, 0.44),
        bottom_color: color(hue, 0.46, 0.16),
    }
}

pub(super) fn year_spend(amount: f64, foreign: bool) -> String {
    if amount <= 0. {
        return String::new();
    }
    let mut result = if foreign { "约 ¥" } else { "¥" }.to_owned();
    let number = format!("{}", amount.round() as i64);
    for (i, ch) in number.chars().enumerate() {
        if i > 0 && (number.len() - i).is_multiple_of(3) {
            result.push(',');
        }
        result.push(ch);
    }
    result
}

fn cinemas<'a>(records: &'a [MovieRecord], items: &[LibraryItem<'a>]) -> Vec<Cinema<'a>> {
    let mut groups = HashMap::new();
    for r in items
        .iter()
        .filter(|r| !brands::is_unknown_cinema(&r.record.cinema))
    {
        groups
            .entry(r.record.cinema_id())
            .or_insert_with(Vec::new)
            .push(r);
    }
    // 同频时沿用录入顺序，首末日期和制式沿用浏览顺序。
    let mut order = Vec::new();
    let mut halls = HashMap::new();
    let mut branches = HashMap::new();
    for r in records
        .iter()
        .filter(|r| !brands::is_unknown_cinema(&r.cinema))
    {
        let id = r.cinema_id();
        halls
            .entry(id)
            .or_insert_with(|| {
                order.push(id);
                *branches.entry(id.1).or_insert(0) += 1;
                Vec::new()
            })
            .push(r.hall.as_str());
    }
    order.sort_by_key(|id| std::cmp::Reverse(groups[id].len()));
    order
        .into_iter()
        .map(|id @ (city, name)| {
            let rows = &groups[&id];
            Cinema {
                key: CinemaCorrection::key(city, name),
                label: if branches[name] > 1 {
                    format!(
                        "{} · {name}",
                        if city.is_empty() {
                            "未填城市"
                        } else {
                            city
                        }
                    )
                } else {
                    name.to_owned()
                },
                name,
                region: city.to_owned(),
                halls: ranked_values(halls[&id].iter().copied()),
                visits: rows.len(),
                first_date: &rows.last().unwrap().record.date,
                last_date: &rows[0].record.date,
                spend: rows.iter().filter_map(|r| r.record.approx_cny()).sum(),
                formats: ranked_values(
                    rows.iter()
                        .map(|r| r.print.category)
                        .filter(|s| *s != "其他"),
                ),
                chain: brands::cinema_chain(name),
            }
        })
        .collect()
}

pub(super) fn ordered_records(records: &[MovieRecord]) -> Vec<&MovieRecord> {
    let mut ordered: Vec<_> = records.iter().collect();
    ordered.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.title.cmp(&b.title)));
    ordered
}

pub(super) fn poster_index<'a>(
    payload: &'a SyncPayload,
) -> impl Fn(&MovieRecord) -> Option<&'a PosterEntry> {
    let mut posters = HashMap::<&str, Vec<(i32, &PosterEntry)>>::new();
    for (key, entry) in &payload.posters {
        if let Some((title, year)) = key.rsplit_once('|') {
            posters
                .entry(title)
                .or_default()
                .push((year.parse().unwrap_or(0), entry));
        }
    }
    move |r| {
        posters
            .get(r.title.as_str())
            .and_then(|years| {
                years
                    .iter()
                    .min_by_key(|(year, _)| (year.abs_diff(r.year), *year))
            })
            .map(|(_, entry)| *entry)
    }
}

pub fn build_library(payload: &SyncPayload, today: NaiveDate, seed: u64) -> Library<'_> {
    let ordered = ordered_records(&payload.records);
    let poster_for = poster_index(payload);
    let mut prints = HashMap::new();
    let mut items = Vec::with_capacity(ordered.len());
    for (i, r) in ordered.into_iter().enumerate() {
        let key = (
            &r.cinema,
            &r.format,
            &r.special,
            r.date.as_str() < brands::WANDA_REBRAND_DATE,
            r.date.as_str() < brands::DOLBY_REBRAND_DATE,
        );
        let print = prints.entry(key).or_insert_with(|| print_for(r)).clone();
        let poster = poster_for(r);
        items.push(make_item(
            r,
            today,
            payload.records.len() - i,
            print,
            poster,
        ));
    }
    let mut sections = Vec::new();
    let mut start = 0;
    for rows in items.chunk_by_mut(|a, b| a.viewing_year == b.viewing_year) {
        let count = rows.len();
        let mut spend = 0.;
        let mut has_foreign_currency = false;
        for (i, item) in rows.iter_mut().enumerate() {
            item.year_ordinal = count - i;
            if let Some(price) = item.record.approx_cny() {
                spend += price;
                has_foreign_currency |= item.record.currency != "CNY";
            }
        }
        sections.push(Section {
            year: rows[0].viewing_year,
            start,
            count,
            spend,
            has_foreign_currency,
            spend_label: year_spend(spend, has_foreign_currency),
        });
        start += count;
    }
    let cinemas = cinemas(&payload.records, &items);
    Library {
        sections,
        featured: slides(&items, today, seed),
        can_shuffle: items.iter().filter(|r| !r.upcoming).take(2).count() > 1,
        cinema_count: cinemas.len(),
        region_by_cinema: learn_region_map(&payload.records).into_iter().collect(),
        cinemas,
        formats: ranked_values(items.iter().map(|it| it.print.category)),
        regions: ranked_values(payload.records.iter().map(|r| r.region.as_str())),
        custom_field_names: ranked_values(
            payload
                .records
                .iter()
                .flat_map(|r| r.custom_fields.iter().map(|f| f.name.as_str())),
        ),
        region_count: payload
            .records
            .iter()
            .filter(|r| !brands::is_unknown_cinema(&r.cinema) && !r.region.trim().is_empty())
            .map(|r| r.region.trim())
            .collect::<HashSet<_>>()
            .len(),
        items,
    }
}
