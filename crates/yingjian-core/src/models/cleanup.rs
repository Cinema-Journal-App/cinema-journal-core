use super::{
    brands::{cinema_chain, is_unknown_cinema},
    name_matching::*,
    *,
};
use pinyin::ToPinyin;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum CinemaReason {
    SameName,
    SimilarName,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct CinemaMerge {
    pub region: String,
    pub reason: CinemaReason,
    pub names: Vec<String>,
    pub id: String,
}

impl CinemaMerge {
    fn new(region: &str, reason: CinemaReason, names: &[&str]) -> Self {
        let mut sorted = names.to_vec();
        sorted.sort_unstable();
        Self {
            reason,
            region: region.to_owned(),
            id: CinemaCorrection::key(region, &sorted.join("\u{1f}")),
            names: names.iter().map(|s| s.to_string()).collect(),
        }
    }
}

pub fn cinema_merge_suggestions(records: &[MovieRecord]) -> Vec<CinemaMerge> {
    let mut cities = BTreeMap::<&str, HashMap<&str, usize>>::new();
    for r in records.iter().filter(|r| !is_unknown_cinema(&r.cinema)) {
        *cities
            .entry(r.region.trim())
            .or_default()
            .entry(r.cinema.trim())
            .or_default() += 1;
    }
    let mut out = Vec::new();
    for (&city, counts) in &cities {
        out.extend(merge_groups(city, counts));
    }
    let visits = |m: &CinemaMerge| cities[m.region.as_str()][m.names[0].as_str()];
    out.sort_by(|a, b| {
        a.reason
            .cmp(&b.reason)
            .then_with(|| visits(b).cmp(&visits(a)))
            .then_with(|| a.id.cmp(&b.id))
    });
    out
}

fn merge_groups(city: &str, counts: &HashMap<&str, usize>) -> Vec<CinemaMerge> {
    let mut names: Vec<_> = counts.keys().copied().collect();
    names.sort_by_key(|s| (Reverse(counts[s]), *s));
    let mut groups = HashMap::<String, Vec<&str>>::new();
    let mut buckets = HashMap::<String, Vec<(&str, String)>>::new();
    let mut out = vec![];
    for name in names {
        let group = groups.entry(comparable_name(name)).or_default();
        group.push(name);
        if group.len() > 1 {
            continue;
        }
        let core = cinema_core(name);
        if core.chars().count() < 2 {
            continue;
        }
        let bucket = buckets.entry(cinema_chain(name)).or_default();
        for (other, key) in bucket.iter() {
            if core.contains(key) || key.contains(&core) {
                out.push(CinemaMerge::new(
                    city,
                    CinemaReason::SimilarName,
                    &[other, name],
                ));
            }
        }
        bucket.push((name, core));
    }
    out.extend(
        groups
            .values()
            .filter(|g| g.len() > 1)
            .map(|g| CinemaMerge::new(city, CinemaReason::SameName, g)),
    );
    out
}

pub(super) fn change_venues(
    p: &mut SyncPayload,
    now: i64,
    mut change: impl FnMut(&mut MovieRecord),
) -> usize {
    let mut changed = 0;
    for r in &mut p.records {
        let old = CinemaCorrection::key(r.region.trim(), r.cinema.trim());
        change(r);
        let new = CinemaCorrection::key(r.region.trim(), r.cinema.trim());
        if old == new {
            continue;
        }
        r.updated_at = now;
        changed += 1;
        if let Some(location) = p
            .cinema_corrections
            .get(&old)
            .and_then(|c| c.location.clone())
        {
            if p.cinema_corrections
                .get(&new)
                .is_none_or(|c| c.location.is_none())
            {
                p.cinema_corrections.insert(
                    new,
                    CinemaCorrection {
                        location: Some(location),
                        updated_at: now,
                    },
                );
            }
            p.cinema_corrections.insert(
                old,
                CinemaCorrection {
                    location: None,
                    updated_at: now,
                },
            );
        }
    }
    changed
}

// 旧调用可省略来源城市，但不能把歧义解释为“所有城市”。
fn edit_cinemas(
    p: &mut SyncPayload,
    city: Option<String>,
    names: Vec<String>,
    target: String,
    region: Option<String>,
    now: i64,
) -> crate::Result<usize> {
    let city = match city {
        Some(city) => city,
        None => {
            let mut cities = p
                .records
                .iter()
                .filter(|r| names.iter().any(|name| name.trim() == r.cinema.trim()))
                .map(|r| r.region.trim());
            let city = cities.next().unwrap_or_default();
            if cities.any(|other| other != city) {
                return Err(crate::Error::InvalidFormat);
            }
            city.to_owned()
        }
    };
    Ok(venues::CinemaEdit {
        region: region.unwrap_or_else(|| city.clone()),
        city,
        names,
        target,
    }
    .apply(p, now))
}

pub fn rename_cinemas(p: &mut SyncPayload, names: &[String], target: &str, now: i64) -> usize {
    edit_cinemas(p, None, names.to_vec(), target.into(), None, now).unwrap_or(0)
}

pub fn set_region(p: &mut SyncPayload, cinema: &str, region: &str, now: i64) -> usize {
    edit_cinemas(
        p,
        None,
        vec![cinema.into()],
        cinema.into(),
        Some(region.into()),
        now,
    )
    .unwrap_or(0)
}

fn poster_year(key: &str, title: &str) -> Option<i32> {
    let (name, y) = key.rsplit_once('|')?;
    if name != title {
        return None;
    }
    y.parse().ok()
}

pub fn find_poster_entry<'a>(
    posters: &'a PosterEntries,
    title: &str,
    year: i32,
) -> Option<&'a PosterEntry> {
    posters.get(&poster_cache_key(title, year)).or_else(|| {
        posters
            .iter()
            .filter_map(|(k, v)| poster_year(k, title).map(|y| (y, v)))
            .min_by_key(|(y, _)| (y.abs_diff(year), *y))
            .map(|(_, v)| v)
    })
}

pub fn rename_title(p: &mut SyncPayload, old: &str, new: &str, now: i64) -> usize {
    let target = cleaned_name(new);
    if target.is_empty() || target == old {
        return 0;
    }
    let mut count = 0;
    let mut first = i32::MAX;
    for r in p.records.iter_mut().filter(|r| r.title == old) {
        r.title.clone_from(&target);
        r.updated_at = now;
        first = first.min(r.year);
        count += 1;
    }
    if count > 0
        && !p.posters.keys().any(|k| poster_year(k, &target).is_some())
        && let Some(m) = find_poster_entry(&p.posters, old, first).and_then(|v| v.r#match.clone())
    {
        p.posters.insert(
            poster_cache_key(&target, first),
            PosterEntry {
                r#match: Some(m),
                updated_at: now,
            },
        );
    }
    count
}

pub fn set_poster(p: &mut SyncPayload, title: &str, matched: Option<PosterMatch>, now: i64) {
    let Some(year) = p
        .records
        .iter()
        .filter(|r| r.title == title)
        .map(|r| r.year)
        .min()
    else {
        return;
    };
    let entry = PosterEntry {
        r#match: matched,
        updated_at: now,
    };
    for (k, v) in &mut p.posters {
        if poster_year(k, title).is_some() {
            v.clone_from(&entry);
        }
    }
    p.posters.insert(poster_cache_key(title, year), entry);
}

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum CleanupAction {
    ChangeCinema(venues::CinemaEdit),
    RenameCinemas {
        city: Option<String>,
        names: Vec<String>,
        target: String,
    },
    SetRegion {
        city: Option<String>,
        cinema: String,
        region: String,
    },
    RenameTitle {
        old: String,
        target: String,
    },
    UnifyTitles {
        titles: Vec<String>,
        target: String,
    },
    MatchMissing {
        matches: posters::PosterCache,
    },
    SetPoster {
        title: String,
        r#match: Option<PosterMatch>,
    },
}
impl CleanupAction {
    pub fn apply(self, p: &mut SyncPayload, now: i64) -> crate::Result<()> {
        match self {
            Self::ChangeCinema(edit) => {
                edit.apply(p, now);
            }
            Self::RenameCinemas {
                city,
                names,
                target,
            } => {
                edit_cinemas(p, city, names, target, None, now)?;
            }
            Self::SetRegion {
                city,
                cinema,
                region,
            } => {
                edit_cinemas(p, city, vec![cinema.clone()], cinema, Some(region), now)?;
            }
            Self::RenameTitle { old, target } => {
                rename_title(p, &old, &target, now);
            }
            Self::UnifyTitles { titles, target } => {
                for name in titles {
                    rename_title(p, &name, &target, now);
                }
            }
            Self::MatchMissing { mut matches } => {
                // 网络返回时重新核对最早年份、现有匹配与文字海报，丢弃已改名或已删场次的结果。
                for job in rules::posters_to_match(&p.records, &p.posters) {
                    if let Some(matched) = matches.remove(&job.key) {
                        p.posters.insert(
                            job.key,
                            PosterEntry {
                                r#match: matched,
                                updated_at: 0,
                            },
                        );
                    }
                }
            }
            Self::SetPoster { title, r#match } => set_poster(p, &title, r#match, now),
        }
        Ok(())
    }
}

struct TitleForms {
    key: String,
    letters: Vec<char>,
}

impl TitleForms {
    fn new(title: &str) -> Self {
        let s = name_skeleton(title);
        Self {
            key: fast2s::convert(&s),
            letters: s.chars().collect(),
        }
    }
    fn likely_typo(&self, other: &Self) -> bool {
        if self.letters.len() < 2
            || self.letters.len() != other.letters.len()
            || self.key == other.key
        {
            return false;
        }
        let mut edits = 0;
        for (&a, &b) in self.letters.iter().zip(&other.letters) {
            if a == b {
                continue;
            }
            let (Some(x), Some(y)) = (a.to_pinyin(), b.to_pinyin()) else {
                return false;
            };
            edits += edit_distance(x.plain(), y.plain());
            if edits > 1 {
                return false;
            }
        }
        true
    }
}

pub fn is_likely_typo(a: &str, b: &str) -> bool {
    TitleForms::new(a).likely_typo(&TitleForms::new(b))
}

pub(crate) fn edit_distance(a: &str, b: &str) -> usize {
    let chars: Vec<_> = b.chars().collect();
    let mut row: Vec<_> = (0..=chars.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, &y) in chars.iter().enumerate() {
            let old = row[j + 1];
            row[j + 1] = if x == y {
                prev
            } else {
                prev.min(old).min(row[j]) + 1
            };
            prev = old;
        }
    }
    row[chars.len()]
}

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum TitleReason {
    Typo,
    Variant,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct TitleFix {
    pub reason: TitleReason,
    pub titles: Vec<String>,
    pub suggested: String,
    pub id: String,
}
impl TitleFix {
    fn new(reason: TitleReason, titles: &[&str], to: &str) -> Self {
        Self {
            reason,
            titles: titles.iter().map(|s| s.to_string()).collect(),
            suggested: to.into(),
            id: format!("{to}\u{1f}{}", titles.join("\u{1f}")),
        }
    }
}
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct MatchReview {
    pub title: String,
    pub r#match: PosterMatch,
    pub related: bool,
    pub id: String,
}
#[derive(Default, Debug, Serialize, PartialEq, Eq)]
pub struct TitleReport {
    pub fixes: Vec<TitleFix>,
    pub reviews: Vec<MatchReview>,
}

struct MatchedTitle<'a> {
    title: String,
    forms: TitleForms,
    manual: bool,
    matched: &'a PosterMatch,
}

pub fn title_report(records: &[MovieRecord], posters: &PosterEntries) -> TitleReport {
    let mut info = HashMap::<&str, (usize, i32)>::new();
    for r in records {
        let (count, year) = info.entry(&r.title).or_insert((0, r.year));
        *count += 1;
        *year = (*year).min(r.year);
    }
    let mut titles: Vec<_> = info.keys().copied().collect();
    titles.sort_by_key(|s| (Reverse(info[s].0), *s));
    let mut forms = HashMap::new();
    let mut tmdb = HashMap::new();
    let mut groups = BTreeMap::<String, Vec<&str>>::new();
    let mut buckets = HashMap::<usize, Vec<&str>>::new();
    for &t in &titles {
        let f = TitleForms::new(t);
        let group = groups.entry(f.key.clone()).or_default();
        if group.is_empty() {
            buckets.entry(f.letters.len()).or_default().push(t);
        }
        group.push(t);
        forms.insert(t, f);
        if let Some(e) = find_poster_entry(posters, t, info[t].1)
            && let Some(matched) = &e.r#match
        {
            let title = cleaned_name(&matched.title);
            if !title.is_empty() {
                tmdb.insert(
                    t,
                    MatchedTitle {
                        forms: TitleForms::new(&title),
                        title,
                        manual: e.updated_at != 0,
                        matched,
                    },
                );
            }
        }
    }
    let agrees = |t: &str| tmdb.get(t).is_some_and(|m| m.forms.key == forms[t].key);
    let mut report = TitleReport::default();
    let mut covered = HashSet::<&str>::new();
    for group in groups.values().filter(|g| g.len() > 1) {
        let first = group[0];
        let chosen = group
            .iter()
            .copied()
            .find(|&t| {
                info[t].0 == info[first].0
                    && tmdb
                        .get(t)
                        .is_some_and(|m| comparable_name(&m.title) == comparable_name(t))
            })
            .unwrap_or(first);
        report
            .fixes
            .push(TitleFix::new(TitleReason::Variant, group, chosen));
        covered.extend(group);
    }
    for bucket in buckets.values() {
        for (i, &a) in bucket.iter().enumerate() {
            for &b in &bucket[i + 1..] {
                if forms[a].likely_typo(&forms[b]) {
                    let chosen = if !agrees(a) && agrees(b) { b } else { a };
                    report
                        .fixes
                        .push(TitleFix::new(TitleReason::Typo, &[a, b], chosen));
                    covered.extend([a, b]);
                }
            }
        }
    }
    for t in titles {
        let Some(other) = tmdb.get(t) else {
            continue;
        };
        if covered.contains(t) || agrees(t) {
            continue;
        }
        if forms[t].likely_typo(&other.forms) {
            report
                .fixes
                .push(TitleFix::new(TitleReason::Typo, &[t], &other.title));
        } else if !other.manual {
            let (a, b) = (&forms[t].key, &other.forms.key);
            let related = !a.is_empty() && !b.is_empty() && (a.contains(b) || b.contains(a));
            report.reviews.push(MatchReview {
                title: t.into(),
                r#match: other.matched.clone(),
                related,
                id: format!("{t}\u{1f}{}", other.matched.id),
            });
        }
    }
    report
        .fixes
        .sort_by(|a, b| (a.reason, &a.id).cmp(&(b.reason, &b.id)));
    report
        .reviews
        .sort_by(|a, b| (a.related, &a.title).cmp(&(b.related, &b.title)));
    report
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupReport {
    pub cinema_merges: Vec<CinemaMerge>,
    pub titles: TitleReport,
}

pub fn build_cleanup_report(p: &SyncPayload) -> CleanupReport {
    CleanupReport {
        cinema_merges: cinema_merge_suggestions(&p.records),
        titles: title_report(&p.records, &p.posters),
    }
}
