use crate::models::{MovieRecord, brands::is_unknown_cinema};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TicketField {
    Cinema,
    City,
    Currency,
    Date,
    Format,
    Hall,
    Note,
    Price,
    Seat,
    Special,
    Title,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketDraft {
    pub title: String,
    pub date: String,
    pub format: String,
    pub cinema: String,
    pub hall: String,
    pub seat: String,
    pub price: Option<f64>,
    pub currency: String,
    pub note: Option<String>,
    pub special: Option<String>,
    pub city: String,
    pub uncertain: BTreeSet<TicketField>,
}

impl Default for TicketDraft {
    fn default() -> Self {
        Self {
            title: String::new(),
            date: String::new(),
            format: String::new(),
            cinema: String::new(),
            hall: String::new(),
            seat: String::new(),
            price: None,
            currency: "CNY".into(),
            note: None,
            special: None,
            city: String::new(),
            uncertain: BTreeSet::new(),
        }
    }
}

impl TicketDraft {
    pub fn has_content(&self) -> bool {
        !self.title.is_empty() || !self.date.is_empty() || !self.cinema.is_empty()
    }

    pub fn filled_fields(&self) -> Vec<&'static str> {
        [
            ("片名", !self.title.is_empty()),
            ("日期", !self.date.is_empty()),
            ("影院", !self.cinema.is_empty()),
            ("影厅", !self.hall.is_empty()),
            ("座位", !self.seat.is_empty()),
            ("票价", self.price.is_some()),
            ("特效厅", self.special.is_some()),
            ("备注", self.note.is_some()),
        ]
        .into_iter()
        .filter_map(|(s, v)| v.then_some(s))
        .collect()
    }

    pub fn fill_missing_core_fields(&mut self, local: &Self) {
        use TicketField::*;
        for (dest, src, field) in [
            (&mut self.title, &local.title, Title),
            (&mut self.date, &local.date, Date),
            (&mut self.cinema, &local.cinema, Cinema),
        ] {
            if dest.is_empty() && !src.is_empty() {
                dest.clone_from(src);
                self.uncertain.insert(field);
            }
        }
    }

    pub fn fill_gaps(&mut self, local: &Self) {
        use TicketField::*;
        self.fill_missing_core_fields(local);
        for (dest, src, field) in [
            (&mut self.hall, &local.hall, Hall),
            (&mut self.seat, &local.seat, Seat),
            (&mut self.city, &local.city, City),
        ] {
            if dest.is_empty() && !src.is_empty() {
                dest.clone_from(src);
                self.uncertain.insert(field);
            }
        }
        if self.price.is_none() && local.price.is_some() {
            self.price = local.price;
            self.currency.clone_from(&local.currency);
            self.uncertain.insert(Price);
        }
    }

    pub fn apply(
        &self,
        r: &mut MovieRecord,
        region: &str,
        filling_gaps: bool,
    ) -> BTreeSet<TicketField> {
        use TicketField::*;
        let mut changed = BTreeSet::new();
        for (dest, src, field) in [
            (&mut r.title, self.title.as_str(), Title),
            (&mut r.cinema, &self.cinema, Cinema),
            (&mut r.hall, &self.hall, Hall),
            (&mut r.seat, &self.seat, Seat),
            (&mut r.region, region, City),
            (&mut r.date, &self.date, Date),
            (&mut r.format, &self.format, Format),
        ] {
            let value = if matches!(field, Date | Format) {
                dest.as_str()
            } else {
                dest.trim()
            };
            let blank = value.is_empty()
                || match field {
                    Cinema => is_unknown_cinema(value),
                    City => value == "未知",
                    Date => value.ends_with('?'),
                    Format => value == "2D",
                    _ => false,
                };
            let inferred_format =
                field == Format && src == "2D" && self.uncertain.contains(&Format);
            if !src.is_empty() && src != value && (blank || (!filling_gaps && !inferred_format)) {
                *dest = src.into();
                changed.insert(field);
            }
        }
        if self.price.is_some() && (!filling_gaps || r.price.is_none()) {
            if self.price != r.price {
                r.price = self.price;
                changed.insert(Price);
            }
            if self.currency != r.currency {
                r.currency.clone_from(&self.currency);
                changed.insert(Currency);
            }
        } else if !filling_gaps
            && self.price.is_none()
            && r.price.is_none()
            && r.currency == "CNY"
            && self.currency != r.currency
        {
            r.currency.clone_from(&self.currency);
            changed.insert(Currency);
        }
        for (dest, src, field) in [
            (&mut r.special, &self.special, Special),
            (&mut r.note, &self.note, Note),
        ] {
            if src.is_some() && src != dest && (!filling_gaps || dest.is_none()) {
                dest.clone_from(src);
                changed.insert(field);
            }
        }
        changed
    }
}
