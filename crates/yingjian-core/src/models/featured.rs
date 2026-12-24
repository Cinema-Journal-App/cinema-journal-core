use super::MovieRecord;
use chrono::{Datelike, NaiveDate};
use serde::Serialize;
use std::collections::HashSet;

#[derive(Serialize)]
pub struct Featured<'a> {
    pub record: &'a MovieRecord,
    pub label: &'static str,
}

fn add<'a>(out: &mut Vec<Featured<'a>>, record: &'a MovieRecord, label: &'static str) {
    if out.len() < 5 && !out.iter().any(|s| s.record.id == record.id) {
        out.push(Featured { record, label });
    }
}

fn shuffle(items: &mut [&MovieRecord]) -> std::io::Result<()> {
    if items.len() > 1 {
        let mut bytes = vec![0; (items.len() - 1) * 4];
        getrandom::fill(&mut bytes).map_err(|e| std::io::Error::other(e.to_string()))?;
        for (i, chunk) in (1..items.len()).rev().zip(bytes.as_chunks::<4>().0) {
            let random = u32::from_ne_bytes(*chunk);
            let j = (u64::from(random) * (i + 1) as u64) >> 32;
            items.swap(i, j as usize);
        }
    }
    Ok(())
}

/// 以闰年为参照，让 2 月 29 日和跨年相邻的放映日期都能参与回顾。
fn distance(date: &str, today: NaiveDate) -> Option<u32> {
    let d = NaiveDate::parse_from_str(&format!("2024{}", date.get(4..)?), "%Y.%m.%d").ok()?;
    let delta = d.ordinal().abs_diff(today.with_year(2024)?.ordinal());
    Some(delta.min(366 - delta))
}

/// records 按观影日期倒序。当天场次与待看优先，其余位置保留给历史回顾。
pub fn featured(records: &[MovieRecord], today: NaiveDate) -> std::io::Result<Vec<Featured<'_>>> {
    let date = today.format("%Y.%m.%d").to_string();
    let mut out = Vec::with_capacity(5);
    let mut next = true;
    for r in records
        .iter()
        .rev()
        .filter(|r| r.date >= date && re!(r"^[0-9]{4}\.[0-9]{2}\.[0-9]{2}$").is_match(&r.date))
    {
        let label = if r.date == date {
            "今日场次"
        } else if next {
            next = false;
            "下一场"
        } else {
            "待看"
        };
        add(&mut out, r, label);
        if out.len() == 5 {
            return Ok(out);
        }
    }

    let mut watched: Vec<_> = records
        .iter()
        .filter(|r| !out.iter().any(|s| s.record.id == r.id))
        .collect();
    let past = watched.iter().copied().filter(|r| r.year < today.year());
    let mut same_day = past
        .clone()
        .filter(|r| r.date.get(5..) == date.get(5..))
        .take(2)
        .peekable();
    if same_day.peek().is_some() {
        for r in same_day {
            add(&mut out, r, "历史上的今天");
        }
    } else if let Some((_, r)) = past
        .clone()
        .filter_map(|r| Some((distance(&r.date, today)?, r)))
        .filter(|(d, _)| *d <= 3)
        .min_by_key(|(d, _)| *d)
    {
        add(&mut out, r, "往年这周");
    } else {
        let mut month: Vec<_> = past
            .filter(|r| r.date.get(5..7) == date.get(5..7))
            .collect();
        shuffle(&mut month)?;
        if let Some(r) = month.first() {
            add(&mut out, r, "往年本月");
        }
    }
    let mut notes: Vec<_> = watched
        .iter()
        .skip(5)
        .copied()
        .filter(|r| {
            !out.iter().any(|s| s.record.id == r.id)
                && r.note.as_deref().is_some_and(|s| !s.trim().is_empty())
        })
        .collect();
    shuffle(&mut notes)?;
    if let Some(r) = notes.first() {
        add(&mut out, r, "观影随笔");
    }
    let n = watched.len().min(6);
    watched.rotate_left(n);
    let split = watched.len() - n;
    let (older, recent) = watched.split_at_mut(split);
    shuffle(older)?;
    shuffle(recent)?;
    let mut years = HashSet::new();
    for r in &watched {
        if !out.iter().any(|s| s.record.id == r.id) && years.insert(r.year) {
            add(&mut out, r, "随机回顾");
        }
        if out.len() == 5 {
            return Ok(out);
        }
    }
    for r in watched {
        add(&mut out, r, "随机回顾");
    }
    Ok(out)
}
