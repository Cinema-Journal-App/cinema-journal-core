//! 影院按实际所在城市区分。名称建议、到访统计与已保存的校正使用同一把键。
use super::{
    CinemaCorrection, CinemaLocation, MovieRecord, SyncPayload,
    brands::{self, is_unknown_cinema},
    cinema_location::CITY_ALIAS_GROUPS,
    cleanup::{self, CinemaMerge},
    filter::title_cmp,
    geo::Coordinate,
    library::{hall_caption, ordered_records, year_spend},
    name_matching::{cleaned_name, comparable_name},
    rules::ranked_values,
    viewing_city::viewing_map,
};
use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashMap, HashSet},
    sync::LazyLock,
};

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct CinemaFilter {
    query: String,
    region: Option<String>,
    chain: Option<String>,
    sort: String,
}

#[derive(Serialize)]
struct SoundMark {
    logo: &'static str,
    tint: String,
}

#[derive(Default, Serialize)]
pub struct Frequency {
    label: String,
    count: usize,
    logo: Option<&'static str>,
    caption: Option<String>,
    tint: Option<String>,
    sounds: Vec<SoundMark>,
}

impl Frequency {
    fn set_brand(&mut self, logo: Option<&'static str>, color: u32, mut caption: String) {
        if logo == Some("format-cinity-led")
            && let Some(start) = caption.to_ascii_lowercase().find("led")
        {
            caption.replace_range(start..start + 3, "");
            caption = caption.trim_matches([' ', '·', '•', '/']).to_owned();
        }
        self.logo = logo;
        self.tint = Some(format!("#{color:06X}"));
        if !caption.is_empty() || logo.is_some() || !self.sounds.is_empty() {
            self.caption = Some(caption);
        }
    }
}

fn counted<'a>(
    values: impl Iterator<Item = &'a str>,
    decorate: impl Fn(&mut Frequency),
) -> Vec<Frequency> {
    let values: Vec<_> = values.map(str::trim).filter(|s| !s.is_empty()).collect();
    let mut counts = HashMap::new();
    for &v in &values {
        *counts.entry(v).or_insert(0) += 1;
    }
    ranked_values(values)
        .into_iter()
        .map(|label| {
            let mut item = Frequency {
                count: counts[label.as_str()],
                label,
                ..Default::default()
            };
            decorate(&mut item);
            item
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Venue<'a> {
    key: String,
    name: &'a str,
    region: &'a str,
    unknown: bool,
    chain: String,
    logo: Option<&'static str>,
    ids: Vec<&'a str>,
    first_date: &'a str,
    last_date: &'a str,
    spend: String,
    specials: Vec<Frequency>,
    formats: Vec<Frequency>,
    halls: Vec<Frequency>,
    correction: Option<&'a CinemaLocation>,
}

fn venue<'a>(
    city: &'a str,
    name: &'a str,
    visits: Vec<&'a MovieRecord>,
    p: &'a SyncPayload,
) -> Venue<'a> {
    let key = CinemaCorrection::key(city, name);
    let chain = brands::cinema_chain(name);
    let last_date = visits[0].date.as_str();
    let amount = visits.iter().filter_map(|r| r.approx_cny()).sum();
    let foreign = visits
        .iter()
        .any(|r| r.price.is_some() && r.currency != "CNY");
    Venue {
        correction: p
            .cinema_corrections
            .get(&key)
            .and_then(|x| x.location.as_ref()),
        key,
        name,
        region: city,
        unknown: is_unknown_cinema(name),
        logo: brands::chain_logo_name(&chain, Some(last_date)),
        chain,
        ids: visits.iter().map(|r| r.id.as_str()).collect(),
        first_date: &visits.last().unwrap().date,
        last_date,
        spend: year_spend(amount, foreign),
        specials: counted(visits.iter().filter_map(|r| r.special.as_deref()), |item| {
            if let Some(hall) = brands::special_hall(Some(&item.label)) {
                item.set_brand(
                    hall.logo_name(Some(last_date)),
                    hall.color_hex(),
                    hall_caption(hall.brand, hall.variant.unwrap_or_default()),
                );
            }
        }),
        formats: counted(visits.iter().map(|r| r.format.as_str()), |item| {
            let film = brands::film_format(&item.label);
            item.sounds = film
                .sound
                .iter()
                .map(|&brand| SoundMark {
                    logo: brands::format_logo_name(brand, Some(last_date)),
                    tint: format!("#{:06X}", brand.color_hex()),
                })
                .collect();
            item.set_brand(
                film.logo_name(Some(last_date)),
                film.color_hex(),
                film.caption(),
            );
        }),
        halls: counted(visits.iter().map(|r| r.hall.as_str()), |_| {}),
    }
}

#[derive(Serialize)]
pub struct VenueGroup {
    label: String,
    visits: usize,
    keys: Vec<String>,
}

#[derive(Serialize)]
pub struct Footprint {
    name: String,
    visits: usize,
    keys: Vec<String>,
    center: Option<Coordinate>,
}

#[derive(Serialize)]
pub struct Proposal<'a> {
    region: &'a str,
    #[serde(flatten)]
    item: CinemaMerge,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CinemaDesk<'a> {
    venues: Vec<Venue<'a>>,
    count: usize,
    cities: Vec<Footprint>,
    unassigned: usize,
    chain_count: usize,
    chains: Vec<Frequency>,
    groups: Vec<VenueGroup>,
    proposals: Vec<Proposal<'a>>,
}

fn center(name: &str) -> Option<Coordinate> {
    static POINTS: LazyLock<HashMap<String, [f64; 2]>> =
        LazyLock::new(|| serde_json::from_str(include_str!("../../data/cities.json")).unwrap());
    let name = name.strip_suffix('市').unwrap_or(name);
    let key = comparable_name(name);
    // 城市气泡只接受完整别名，避免同名片段在错误城市落点。
    let [latitude, longitude] = *POINTS.get(&key).or_else(|| {
        CITY_ALIAS_GROUPS
            .iter()
            .find(|group| group.iter().any(|s| comparable_name(s) == key))
            .and_then(|group| group.iter().find_map(|s| POINTS.get(&comparable_name(s))))
    })?;
    Some(Coordinate {
        latitude,
        longitude,
    })
}

fn select_groups(venues: &[Venue], filter: &CinemaFilter) -> Vec<VenueGroup> {
    let query = comparable_name(&filter.query);
    let mut shown: Vec<_> = venues
        .iter()
        .filter(|v| {
            filter
                .region
                .as_ref()
                .is_none_or(|r| !v.unknown && r == v.region)
                && filter
                    .chain
                    .as_ref()
                    .is_none_or(|c| !v.unknown && c == &v.chain)
                && (query.is_empty()
                    || comparable_name(v.name).contains(&query)
                    || comparable_name(v.region).contains(&query))
        })
        .collect();
    match filter.sort.as_str() {
        "recent" => shown.sort_by_key(|v| Reverse(v.last_date)),
        "name" => shown.sort_by(|a, b| title_cmp(a.name, b.name)),
        _ => {}
    }
    if shown.is_empty() {
        return Vec::new();
    }
    let group = filter.region.is_none()
        && query.is_empty()
        && !matches!(filter.sort.as_str(), "name" | "recent");
    if !group {
        return vec![VenueGroup {
            label: format!("{} 家影院", shown.len()),
            visits: shown.iter().map(|v| v.ids.len()).sum(),
            keys: shown.iter().map(|v| v.key.clone()).collect(),
        }];
    }
    let mut groups = BTreeMap::new();
    for v in shown {
        let (order, label) = if v.unknown {
            (2, "没填影院")
        } else if v.region.is_empty() {
            (1, "没填城市")
        } else {
            (0, v.region)
        };
        let list = groups.entry((order, label)).or_insert_with(|| VenueGroup {
            label: label.to_owned(),
            visits: 0,
            keys: Vec::new(),
        });
        list.visits += v.ids.len();
        list.keys.push(v.key.clone());
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by(|((a, _), x), ((b, _), y)| {
        a.cmp(b)
            .then_with(|| y.visits.cmp(&x.visits))
            .then_with(|| title_cmp(&x.label, &y.label))
    });
    groups.into_iter().map(|(_, v)| v).collect()
}

pub fn desk(p: &SyncPayload, filter: CinemaFilter) -> CinemaDesk<'_> {
    let mut records = BTreeMap::new();
    for r in ordered_records(&p.records) {
        records
            .entry((r.region.trim(), r.cinema.trim()))
            .or_insert_with(Vec::new)
            .push(r);
    }
    let mut venues: Vec<_> = records
        .into_iter()
        .map(|((city, name), rows)| venue(city, name, rows, p))
        .collect();
    venues.sort_by(|a, b| {
        a.unknown
            .cmp(&b.unknown)
            .then_with(|| b.ids.len().cmp(&a.ids.len()))
            .then_with(|| b.last_date.cmp(a.last_date))
            .then_with(|| title_cmp(a.name, b.name))
    });
    let known = &venues[..venues.iter().take_while(|v| !v.unknown).count()];
    let all_chains: HashSet<_> = known.iter().map(|v| &v.chain).collect();
    let mut counts = BTreeMap::<String, (usize, usize)>::new();
    for v in known
        .iter()
        .filter(|v| filter.region.as_deref().is_none_or(|r| v.region == r))
    {
        let (count, visits) = counts.entry(v.chain.clone()).or_default();
        *count += 1;
        *visits += v.ids.len();
    }
    let mut chains: Vec<_> = counts.into_iter().collect();
    chains.sort_by_key(|(_, (_, visits))| Reverse(*visits));
    let cities = viewing_map(&p.records)
        .into_iter()
        .map(|c| Footprint {
            name: c.name.into(),
            visits: c.visits,
            keys: c.cinemas.into_iter().map(|v| v.key).collect(),
            center: center(c.name),
        })
        .collect();
    let proposals = cleanup::city_merges(&p.records)
        .into_iter()
        .map(|(region, mut item)| {
            item.id = format!("{region}\n{}", item.id);
            Proposal { region, item }
        })
        .collect();
    CinemaDesk {
        groups: select_groups(&venues, &filter),
        count: known.len(),
        cities,
        unassigned: known.iter().filter(|v| v.region.is_empty()).count(),
        chain_count: all_chains.len(),
        chains: chains
            .into_iter()
            .map(|(label, (count, _))| Frequency {
                label,
                count,
                ..Default::default()
            })
            .collect(),
        proposals,
        venues,
    }
}

#[derive(Debug, Deserialize)]
pub struct CinemaEdit {
    city: String,
    names: Vec<String>,
    region: String,
    target: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    key: String,
    target: String,
    region: String,
    ids: Vec<String>,
    existing: usize,
    total: usize,
    moves_location: bool,
    keeps_location: bool,
}

impl CinemaEdit {
    fn includes(&self, r: &MovieRecord) -> bool {
        r.region.trim() == self.city && self.names.iter().any(|n| n == r.cinema.trim())
    }

    pub fn preview(&self, p: &SyncPayload) -> Preview {
        let target = cleaned_name(&self.target);
        let region = self.region.trim().to_owned();
        let key = CinemaCorrection::key(&region, &target);
        let mut ids = vec![];
        let mut existing = 0;
        let located = |k: &str| {
            p.cinema_corrections
                .get(k)
                .is_some_and(|c| c.location.is_some())
        };
        let mut moves_location = false;
        if !is_unknown_cinema(&target) {
            for r in ordered_records(&p.records) {
                if r.cinema.trim() == target && r.region.trim() == region {
                    existing += 1;
                } else if self.includes(r) {
                    ids.push(r.id.clone());
                    moves_location |= located(&CinemaCorrection::key(&self.city, r.cinema.trim()));
                }
            }
        }
        Preview {
            keeps_location: located(&key),
            key,
            target,
            region,
            total: ids.len() + existing,
            existing,
            ids,
            moves_location,
        }
    }

    pub(super) fn apply(self, p: &mut SyncPayload, now: i64) {
        let target = cleaned_name(&self.target);
        if is_unknown_cinema(&target) {
            return;
        }
        let region = self.region.trim();
        cleanup::change_venues(p, now, |r| {
            if self.includes(r) && (r.cinema.trim() != target || r.region.trim() != region) {
                r.cinema.clone_from(&target);
                r.region = region.into();
            }
        });
    }
}
