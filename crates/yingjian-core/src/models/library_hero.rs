use chrono::{Datelike, NaiveDate};
use serde::Serialize;
use std::collections::HashSet;

use super::library::LibraryItem;

#[derive(Serialize)]
pub struct Slide<'a> {
    pub id: &'a str,
    pub label: &'static str,
    pub caption: String,
}

// 和 iOS Library 的每日种子、SplitMix64 与从前向后的 shuffle 保持一致。
struct Shuffle(u64);
impl Shuffle {
    fn new(day: NaiveDate, seed: u64) -> Self {
        let key = day.year() as u64 * 1000 + day.month() as u64 * 32 + day.day() as u64;
        let seed = key.wrapping_mul(0x517C_C1B7_2722_0A95) ^ seed;
        Self(if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        })
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn shuffle<T>(&mut self, entries: &mut [T]) {
        for i in 0..entries.len().saturating_sub(1) {
            let remaining = entries.len() - i;
            let j = ((self.next() as u128 * remaining as u128) >> 64) as usize;
            entries.swap(i, i + j);
        }
    }
}

struct Carousel<'a>(Vec<Slide<'a>>);
impl<'a> Carousel<'a> {
    fn contains(&self, entry: &LibraryItem<'_>) -> bool {
        self.0.iter().any(|v| v.id == entry.record.id)
    }
    fn add(&mut self, item: &LibraryItem<'a>, label: &'static str, caption: String) {
        if self.0.len() < 5 && !self.contains(item) {
            self.0.push(Slide {
                id: &item.record.id,
                label,
                caption,
            });
        }
    }
}

pub fn slides<'a>(items: &[LibraryItem<'a>], today: NaiveDate, seed: u64) -> Vec<Slide<'a>> {
    let mut show = Carousel(Vec::new());
    let mut rng = Shuffle::new(today, seed);
    for entry in items.iter().filter(|r| r.day == Some(today)) {
        show.add(entry, "今日场次", "今日场次".into());
    }
    let mut future: Vec<_> = items.iter().filter(|r| r.upcoming).collect();
    future.sort_by_key(|r| r.day);
    for (idx, entry) in future.iter().take(5).enumerate() {
        let label = if idx == 0 { "下一场" } else { "待看" };
        let relative = entry.relative_date.as_deref().unwrap();
        show.add(entry, label, format!("{label} · {relative}"));
    }
    if show.0.len() == 5 {
        return show.0;
    }

    let mut same_month = Vec::new();
    let mut near = Vec::new();
    let mut anniversaries = Vec::new();
    let reference = today.with_year(2024).unwrap();
    let watched: Vec<_> = items.iter().filter(|r| !r.upcoming).collect();
    for &entry in &watched {
        if entry.viewing_year >= today.year() {
            continue;
        }
        if entry.month == today.month() {
            same_month.push(entry);
        }
        if let Some(day) = entry.day {
            let delta = (day.with_year(2024).unwrap() - reference).num_days().abs();
            match delta.min(366 - delta) {
                0 => anniversaries.push(entry),
                d @ 1..=3 => near.push((d, entry, day)),
                _ => {}
            }
        }
    }
    if !anniversaries.is_empty() {
        for entry in anniversaries.into_iter().take(2) {
            show.add(
                entry,
                "历史上的今天",
                format!("历史上的今天 · {} 年前", today.year() - entry.viewing_year),
            );
        }
    } else if let Some((_, entry, day)) = near
        .into_iter()
        .min_by_key(|(d, r, _)| (*d, std::cmp::Reverse(r.viewing_year)))
    {
        show.add(
            entry,
            "历史上的这周",
            format!(
                "{} 年前的这周 · {}月{}日 {}",
                today.year() - entry.viewing_year,
                day.month(),
                day.day(),
                super::library::weekday(day)
            ),
        );
    } else {
        rng.shuffle(&mut same_month);
        if let Some(entry) = same_month.first() {
            show.add(
                entry,
                "历史上的这个月",
                format!(
                    "{} 年前的 {} 月",
                    today.year() - entry.viewing_year,
                    today.month()
                ),
            );
        }
    }
    let mut notes: Vec<_> = watched
        .iter()
        .skip(5)
        .copied()
        .filter(|r| {
            !show.contains(r) && r.record.note.as_ref().is_some_and(|s| !s.trim().is_empty())
        })
        .collect();
    rng.shuffle(&mut notes);
    if let Some(entry) = notes.first() {
        show.add(
            entry,
            "观影随笔",
            format!("观影随笔 · {} 年", entry.viewing_year),
        );
    }
    if show.0.len() < 5 {
        let mut recent = Vec::new();
        let mut earlier = Vec::new();
        for (i, entry) in watched.into_iter().enumerate() {
            if !show.contains(entry) {
                if i < 6 {
                    recent.push(entry);
                } else {
                    earlier.push(entry);
                }
            }
        }
        rng.shuffle(&mut earlier);
        rng.shuffle(&mut recent);
        earlier.extend(recent);
        let mut years = HashSet::new();
        for unique in [true, false] {
            for &entry in &earlier {
                if show.0.len() == 5 {
                    return show.0;
                }
                if !unique || years.insert(entry.viewing_year) {
                    let label = if entry.ordinal == 1 && items.len() >= 10 {
                        "银幕起点"
                    } else {
                        "随机回顾"
                    };
                    show.add(entry, label, format!("{label} · {} 年", entry.viewing_year));
                }
            }
        }
    }
    show.0
}
