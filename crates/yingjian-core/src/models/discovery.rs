//! 原生搜索、片名纠错共用片库顺序。结果只引用场次 ID，票面始终从最新片库读取。
use super::{
    MovieRecord, SyncPayload,
    brands::is_unknown_cinema,
    cleanup::{TitleReport, title_report},
    filter::{RecordFilter, fold},
    library::{ordered_records, poster_index},
    name_matching::{cleaned_name, comparable_name},
};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Serialize)]
pub struct Results<'a> {
    pub ids: Vec<&'a str>,
    pub cinemas: Vec<CinemaHit<'a>>,
}

#[derive(Serialize)]
pub struct CinemaHit<'a> {
    pub name: &'a str,
    pub region: String,
    pub visits: usize,
    pub id: &'a str,
}

pub fn search(p: &SyncPayload, mut filter: RecordFilter) -> Results<'_> {
    let tokens: Vec<_> = filter.query.split_whitespace().map(fold).collect();
    if !tokens.is_empty() {
        let poster = poster_index(p);
        filter.poster_titles = p
            .records
            .iter()
            .filter_map(|r| {
                poster(r)?
                    .r#match
                    .as_ref()
                    .map(|m| (r.id.clone(), m.title.clone()))
            })
            .collect();
    }
    let ids = filter
        .apply(&p.records)
        .into_iter()
        .map(|r| r.id.as_str())
        .collect();
    let mut cinemas = Vec::new();
    if !tokens.is_empty() && filter.active_constraint_count() == 0 {
        let mut grouped = HashMap::<(&str, &str), Vec<&MovieRecord>>::new();
        for r in ordered_records(&p.records) {
            if !is_unknown_cinema(&r.cinema) {
                grouped
                    .entry((r.cinema.trim(), r.region.trim()))
                    .or_default()
                    .push(r);
            }
        }
        let mut groups: Vec<_> = grouped.into_iter().collect();
        groups.sort_by(|(a, l), (b, r)| {
            r.len()
                .cmp(&l.len())
                .then_with(|| r[0].date.cmp(&l[0].date))
                .then_with(|| a.cmp(b))
        });
        for ((name, region), visits) in groups {
            let fields = [fold(name), fold(region)];
            if tokens.iter().all(|t| fields.iter().any(|s| s.contains(t))) {
                cinemas.push(CinemaHit {
                    name,
                    region: region.into(),
                    id: &visits[0].id,
                    visits: visits.len(),
                });
                if cinemas.len() == 6 {
                    break;
                }
            }
        }
    }
    Results { ids, cinemas }
}

#[derive(Serialize)]
pub struct TitleSummary<'a> {
    pub title: &'a str,
    pub count: usize,
    pub id: &'a str,
}

#[derive(Serialize)]
pub struct TitleDesk<'a> {
    pub titles: Vec<TitleSummary<'a>>,
    #[serde(flatten)]
    pub report: TitleReport,
}

pub fn title_desk<'a>(p: &'a SyncPayload, query: &str) -> TitleDesk<'a> {
    let search = comparable_name(query);
    let report = if search.is_empty() {
        title_report(&p.records, &p.posters)
    } else {
        TitleReport::default()
    };
    let mut groups = HashMap::<&str, usize>::new();
    let mut titles = Vec::<TitleSummary>::new();
    for r in ordered_records(&p.records) {
        if let Some(index) = groups.get(r.title.as_str()) {
            let summary = &mut titles[*index];
            summary.count += 1;
            summary.id = &r.id;
        } else if search.is_empty()
            || (titles.len() < 60 && comparable_name(&r.title).contains(&search))
        {
            groups.insert(&r.title, titles.len());
            titles.push(TitleSummary {
                title: &r.title,
                count: 1,
                id: &r.id,
            });
        }
    }
    TitleDesk { titles, report }
}

#[derive(Serialize)]
pub struct TitleChange {
    pub target: String,
    pub affected: usize,
    pub existing: usize,
    pub total: usize,
}

pub fn title_change(p: &SyncPayload, titles: &[String], target: &str) -> TitleChange {
    let target = cleaned_name(target);
    let mut existing = 0;
    let mut affected = 0;
    if !target.is_empty() {
        for r in &p.records {
            if r.title == target {
                existing += 1;
            } else if titles.contains(&r.title) {
                affected += 1;
            }
        }
    }
    TitleChange {
        target,
        existing,
        affected,
        total: existing + affected,
    }
}
