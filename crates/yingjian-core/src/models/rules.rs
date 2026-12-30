use super::{MovieRecord, PosterEntries, brands::is_unknown_cinema, poster_cache_key};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

pub const FORMAT_OPTIONS: &[&str] = &[
    "2D",
    "3D",
    "IMAX 2D",
    "IMAX 3D",
    "杜比视界 2D",
    "杜比视界 3D",
    "CINITY 2D",
    "CINITY 3D",
    "CINITY LED 2D",
    "CINITY LED 3D",
    "中国巨幕 CGS 2D",
    "中国巨幕 CGS 3D",
    "4DX 2D",
    "4DX 3D",
    "MX4D 2D",
    "MX4D 3D",
    "ScreenX",
    "IMAX 70mm 胶片",
    "70mm 胶片",
    "35mm 胶片",
    "16mm 胶片",
    "球幕 2D",
    "球幕 3D",
];

pub const SPECIAL_HALL_OPTIONS: &[&str] = &[
    "IMAX Xenon",
    "IMAX COLA",
    "IMAX XT",
    "IMAX GT",
    "IMAX GT 胶片",
    "IMAX 球幕",
    "杜比影院",
    "杜比视界·全景声厅",
    "杜比全景声厅",
    "CINITY",
    "CINITY LED",
    "中国巨幕 CGS",
    "LUXE 巨幕",
    "Onyx LED",
    "4DX",
    "MX4D",
    "ScreenX",
    "球幕影院",
    "天象厅",
    "360° 环幕",
    "飞行影院",
    "4D 动感",
];

pub fn normalize_date(date: &str) -> String {
    fn digits(s: &str) -> bool {
        !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
    }
    let date = date.trim();
    let mut parts = date.split('.');
    if let (Some(y), Some(m), Some(d), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
        && y.len() == 4
        && digits(y)
        && m.len() <= 2
        && digits(m)
    {
        if d.len() <= 2 && digits(d) {
            return format!("{y}.{m:0>2}.{d:0>2}");
        }
        if matches!(d, "?" | "？") {
            return format!("{y}.{m:0>2}.?");
        }
    }
    date.into()
}

pub fn norm_seat(seat: &str) -> String {
    seat.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn dedup_base(r: &MovieRecord) -> String {
    format!(
        "{}|{}|{}|{}",
        norm_seat(&r.title),
        normalize_date(&r.date),
        norm_seat(&r.cinema),
        r.region.trim()
    )
}

pub fn ranked_values<'a>(values: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut counts = HashMap::new();
    let mut order = Vec::new();
    for v in values.into_iter().filter(|s| !s.is_empty()) {
        *counts.entry(v).or_insert_with(|| {
            order.push(v);
            0usize
        }) += 1;
    }
    order.sort_by_key(|v| std::cmp::Reverse(counts[v]));
    order.into_iter().map(str::to_owned).collect()
}

/// 只有一个已知城市的影院才可自动补全地区。
pub fn learn_region_map<'a>(
    records: impl IntoIterator<Item = &'a MovieRecord>,
) -> HashMap<String, String> {
    let mut cities = HashMap::new();
    for r in records {
        let (city, name) = r.cinema_id();
        if city.is_empty() || is_unknown_cinema(name) {
            continue;
        }
        let entry = cities.entry(name).or_insert(Some(city));
        if *entry != Some(city) {
            *entry = None;
        }
    }
    cities
        .into_iter()
        .filter_map(|(name, city)| Some((name.to_owned(), city?.to_owned())))
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PosterJob {
    pub key: String,
    pub title: String,
    pub year: i32,
}

pub fn posters_to_match(records: &[MovieRecord], posters: &PosterEntries) -> Vec<PosterJob> {
    let known: HashSet<_> = posters
        .keys()
        .filter_map(|k| k.rsplit_once('|').map(|x| x.0))
        .collect();
    let mut first = HashMap::<&str, i32>::new();
    let mut order = Vec::new();
    for r in records.iter().filter(|r| !known.contains(r.title.as_str())) {
        first
            .entry(&r.title)
            .and_modify(|y| *y = (*y).min(r.year))
            .or_insert_with(|| {
                order.push(r.title.as_str());
                r.year
            });
    }
    order
        .into_iter()
        .map(|title| {
            let year = first[title];
            PosterJob {
                key: poster_cache_key(title, year),
                title: title.into(),
                year,
            }
        })
        .collect()
}
