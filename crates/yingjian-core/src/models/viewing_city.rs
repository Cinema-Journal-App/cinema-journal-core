use super::{MovieRecord, brands::is_unknown_cinema};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CinemaVisits {
    pub name: String,
    pub visits: usize,
    pub last_date: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ViewingCity {
    pub name: String,
    pub visits: usize,
    pub cinemas: Vec<CinemaVisits>,
}

pub fn viewing_cities(records: &[MovieRecord]) -> Vec<ViewingCity> {
    let mut cities = BTreeMap::<&str, BTreeMap<&str, CinemaVisits>>::new();
    for r in records
        .iter()
        .filter(|r| !is_unknown_cinema(&r.cinema) && !r.region.is_empty())
    {
        let c = cities
            .entry(&r.region)
            .or_default()
            .entry(&r.cinema)
            .or_insert_with(|| CinemaVisits {
                name: r.cinema.clone(),
                visits: 0,
                last_date: String::new(),
            });
        c.visits += 1;
        if r.date > c.last_date {
            c.last_date.clone_from(&r.date);
        }
    }
    let mut out: Vec<_> = cities
        .into_iter()
        .map(|(name, map)| {
            let mut cinemas: Vec<_> = map.into_values().collect();
            cinemas.sort_by_key(|c| std::cmp::Reverse(c.visits));
            ViewingCity {
                name: name.into(),
                visits: cinemas.iter().map(|c| c.visits).sum(),
                cinemas,
            }
        })
        .collect();
    out.sort_by_key(|c| std::cmp::Reverse(c.visits));
    out
}

#[derive(Serialize)]
pub struct Site<'a> {
    pub key: String,
    pub name: &'a str,
    pub records: Vec<&'a MovieRecord>,
}

#[derive(Serialize)]
pub struct MapCity<'a> {
    pub name: &'a str,
    pub visits: usize,
    pub cinemas: Vec<Site<'a>>,
}

/// 地图下钻需要每家影院的完整场次，按最近观影排序。
pub fn viewing_map(records: &[MovieRecord]) -> Vec<MapCity<'_>> {
    use super::filter::title_cmp;
    use std::cmp::Reverse;
    let mut cities = BTreeMap::<&str, BTreeMap<&str, Vec<&MovieRecord>>>::new();
    for r in records {
        let (city, cinema) = (r.region.trim(), r.cinema.trim());
        if !city.is_empty() && !is_unknown_cinema(cinema) {
            cities
                .entry(city)
                .or_default()
                .entry(cinema)
                .or_default()
                .push(r);
        }
    }
    let mut result = Vec::new();
    for (city, sites) in cities {
        let mut cinemas: Vec<Site<'_>> = sites
            .into_iter()
            .map(|(name, mut records)| {
                records.sort_by_key(|r| Reverse(&r.date));
                Site {
                    key: super::CinemaCorrection::key(city, name),
                    name,
                    records,
                }
            })
            .collect();
        cinemas.sort_by(|a, b| {
            b.records
                .len()
                .cmp(&a.records.len())
                .then_with(|| title_cmp(a.name, b.name))
        });
        let visits = cinemas.iter().map(|site| site.records.len()).sum();
        result.push(MapCity {
            name: city,
            visits,
            cinemas,
        });
    }
    result.sort_by(|a, b| {
        b.visits
            .cmp(&a.visits)
            .then_with(|| title_cmp(a.name, b.name))
    });
    result
}
