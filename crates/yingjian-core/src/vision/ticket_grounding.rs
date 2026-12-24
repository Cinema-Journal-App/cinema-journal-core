use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketAliases {
    pub titles: BTreeMap<String, String>,
    pub cinemas: BTreeMap<String, String>,
    pub halls: BTreeMap<String, String>,
}

use super::{TicketDraft, TicketField};
use crate::models::{
    MovieRecord,
    brands::is_unknown_cinema,
    name_matching::*,
    rules::{learn_region_map, ranked_values},
};

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KnownNames {
    pub titles: Vec<String>,
    pub cinemas: Vec<String>,
    pub region_by_cinema: BTreeMap<String, String>,
    pub halls_by_cinema: BTreeMap<String, Vec<String>>,
    pub special_by_hall: BTreeMap<String, String>,
}

fn hall_key(cinema: &str, hall: &str) -> String {
    format!("{cinema}|{hall}")
}

impl KnownNames {
    pub fn from_records(records: &[MovieRecord]) -> Self {
        let mut halls = BTreeMap::<String, Vec<&str>>::new();
        let mut specials = BTreeMap::<String, Vec<&str>>::new();
        for r in records
            .iter()
            .filter(|r| !r.cinema.is_empty() && !r.hall.is_empty())
        {
            halls.entry(r.cinema.clone()).or_default().push(&r.hall);
            specials
                .entry(hall_key(&r.cinema, &r.hall))
                .or_default()
                .push(r.special.as_deref().unwrap_or(""));
        }
        Self {
            titles: ranked_values(records.iter().map(|r| r.title.as_str())),
            cinemas: ranked_values(
                records
                    .iter()
                    .map(|r| r.cinema.as_str())
                    .filter(|c| !is_unknown_cinema(c)),
            ),
            region_by_cinema: learn_region_map(records).into_iter().collect(),
            halls_by_cinema: halls
                .into_iter()
                .map(|(k, v)| (k, ranked_values(v)))
                .collect(),
            special_by_hall: specials
                .into_iter()
                .filter_map(|(k, values)| {
                    let top = ranked_values(values.iter().copied()).into_iter().next()?;
                    let count = |s: &str| values.iter().filter(|t| **t == s).count();
                    (count(&top) > count("")).then_some((k, top))
                })
                .collect(),
        }
    }
}

impl TicketAliases {
    pub fn learn(&mut self, recognized: &TicketDraft, saved: &MovieRecord) -> bool {
        fn remember(table: &mut BTreeMap<String, String>, recognized: &str, saved: &str) -> bool {
            let key = comparable_name(recognized);
            if key.is_empty() {
                return false;
            }
            if saved.is_empty() || key == comparable_name(saved) {
                return table.remove(&key).is_some();
            }
            let changed = table.insert(key.clone(), saved.into()).as_deref() != Some(saved);
            if table.len() > 300
                && let Some(drop) = table.keys().find(|k| k != &&key).cloned()
            {
                table.remove(&drop);
            }
            changed
        }
        let a = name_skeleton(&recognized.title);
        let b = name_skeleton(&saved.title);
        let misread = a.contains(&b) || b.contains(&a) || bigram_similarity(&a, &b) >= 0.5;
        let mut changed = remember(
            &mut self.titles,
            &recognized.title,
            if misread { &saved.title } else { "" },
        );
        changed |= remember(&mut self.cinemas, &recognized.cinema, &saved.cinema);
        if !saved.cinema.is_empty() && !recognized.hall.is_empty() {
            let hall = comparable_name(&recognized.hall);
            let key = hall_key(&saved.cinema, &hall);
            changed |= if saved.hall.is_empty() || comparable_name(&saved.hall) == hall {
                self.halls.remove(&key).is_some()
            } else {
                self.halls.insert(key, saved.hall.clone()).as_ref() != Some(&saved.hall)
            };
        }
        changed
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "name", rename_all = "camelCase")]
pub enum CinemaNote {
    Replaced(String),
    Remembered(String),
    Suggestion(String),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroundedTicket {
    pub draft: TicketDraft,
    pub recognized: TicketDraft,
    pub cinema_note: Option<CinemaNote>,
    pub remembered_special: bool,
    pub region: String,
}

pub fn ground_ticket_draft(
    recognized: TicketDraft,
    known: &KnownNames,
    aliases: &TicketAliases,
) -> GroundedTicket {
    let mut d = recognized.clone();
    let mut cinema_note = None;
    if !d.title.is_empty()
        && let Some(name) = aliases
            .titles
            .get(&comparable_name(&d.title))
            .cloned()
            .or_else(|| match_title(&d.title, &known.titles))
    {
        d.title = name;
        d.uncertain.remove(&TicketField::Title);
    }
    if !d.cinema.is_empty() {
        let key = comparable_name(&d.cinema);
        if let Some(alias) = aliases.cinemas.get(&key) {
            if comparable_name(alias) != key {
                cinema_note = Some(CinemaNote::Remembered(d.cinema));
            }
            d.cinema = alias.clone();
            d.uncertain.remove(&TicketField::Cinema);
        } else {
            match match_cinema(&d.cinema, &known.cinemas, &d.city, &known.region_by_cinema) {
                NameMatch::Same(name) => {
                    d.cinema = name;
                    d.uncertain.remove(&TicketField::Cinema);
                }
                NameMatch::Likely(name) => {
                    cinema_note = Some(CinemaNote::Replaced(d.cinema));
                    d.cinema = name;
                }
                NameMatch::Maybe(name) => cinema_note = Some(CinemaNote::Suggestion(name)),
                NameMatch::None => {}
            }
        }
    }
    let mut remembered_special = false;
    if !d.hall.is_empty() && !d.cinema.is_empty() {
        if let Some(hall) = aliases
            .halls
            .get(&hall_key(&d.cinema, &comparable_name(&d.hall)))
            .cloned()
            .or_else(|| match_hall(&d.hall, known.halls_by_cinema.get(&d.cinema)?))
        {
            d.hall = hall;
        }
        if d.special.is_none()
            && let Some(special) = known.special_by_hall.get(&hall_key(&d.cinema, &d.hall))
        {
            d.special = Some(special.clone());
            d.uncertain.insert(TicketField::Special);
            remembered_special = true;
        }
    }
    let region = known
        .region_by_cinema
        .get(&d.cinema)
        .unwrap_or(&d.city)
        .clone();
    GroundedTicket {
        draft: d,
        recognized,
        cinema_note,
        remembered_special,
        region,
    }
}
