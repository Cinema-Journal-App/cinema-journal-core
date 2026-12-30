use super::{
    CinemaNote, GroundedTicket, KnownNames, TicketAliases, TicketDraft, TicketField,
    ground_ticket_draft,
};
use crate::models::{MovieRecord, record_change::record_matches, rules::normalize_date};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

type Values = BTreeMap<&'static str, String>;

#[derive(Serialize)]
pub struct Completion<'a> {
    pub original: &'a MovieRecord,
    pub fields: Values,
}

#[derive(Serialize)]
pub struct TicketReview<'a> {
    #[serde(flatten)]
    pub ticket: GroundedTicket,
    pub source: &'static str,
    pub fields: Values,
    pub doubtful: BTreeSet<&'static str>,
    pub completion: Option<Completion<'a>>,
    pub rewatch: usize,
}

fn form_key(field: TicketField) -> &'static str {
    use TicketField::*;
    match field {
        Title => "title",
        Date => "date",
        Cinema => "cinema",
        City => "region",
        Hall => "hall",
        Seat => "seat",
        Format => "format",
        Special => "special",
        Price | Currency => "priceText",
        Note => "note",
    }
}

// 两端表单用同一组字符串。缺项不覆盖手填值，默认的 2D 不算识别结果。
fn form_values(ticket: &GroundedTicket, local: bool) -> Values {
    let d = &ticket.draft;
    let mut fields = Values::new();
    for (key, value) in [
        ("title", &d.title),
        ("date", &d.date),
        ("cinema", &d.cinema),
        ("region", &ticket.region),
        ("hall", &d.hall),
        ("seat", &d.seat),
    ] {
        if !value.is_empty() {
            fields.insert(key, value.clone());
        }
    }
    if !d.format.is_empty()
        && (d.format != "2D" || (local && !d.uncertain.contains(&TicketField::Format)))
    {
        fields.insert("format", d.format.clone());
    }
    if let Some(s) = &d.special {
        fields.insert("special", s.clone());
    }
    if let Some(n) = &d.note {
        fields.insert("note", n.clone());
    }
    if let Some(p) = d.price {
        fields.insert("priceText", p.to_string());
        fields.insert("currency", d.currency.clone());
    }
    fields
}

pub fn resolve_ticket_draft<'a>(
    local: TicketDraft,
    cloud: Option<TicketDraft>,
    records: &'a [MovieRecord],
    aliases: &TicketAliases,
) -> TicketReview<'a> {
    let clean = |mut draft: TicketDraft| {
        let date = normalize_date(&draft.date);
        let day = date.strip_suffix('?').map(|m| format!("{m}01"));
        if chrono::NaiveDate::parse_from_str(day.as_deref().unwrap_or(&date), "%Y.%m.%d").is_ok() {
            draft.date = date;
        } else {
            draft.date.clear();
        }
        draft
    };
    let local = clean(local);
    let (recognized, source) =
        if let Some(mut ai) = cloud.map(clean).filter(TicketDraft::has_content) {
            ai.fill_missing_core_fields(&local);
            (ai, "cloud")
        } else {
            (local, "local")
        };
    let ticket = ground_ticket_draft(recognized, &KnownNames::from_records(records), aliases);
    let fields = form_values(&ticket, source == "local");
    let draft = &ticket.draft;
    let mut doubtful: BTreeSet<_> = draft
        .uncertain
        .iter()
        .copied()
        .map(form_key)
        .filter(|key| fields.contains_key(key))
        .collect();
    if matches!(ticket.cinema_note, Some(CinemaNote::Suggestion(_))) {
        doubtful.insert("cinema");
    }
    let (_, candidate) = record_matches(records, &draft.title, &draft.date, &ticket.region);
    let completion = candidate.map(|original| {
        let changed = draft.apply(&mut original.clone(), &ticket.region, true);
        let mut gaps = Values::new();
        for field in changed {
            let key = form_key(field);
            if let Some(value) = fields.get(key) {
                gaps.insert(key, value.clone());
            }
        }
        if gaps.contains_key("priceText") {
            gaps.insert("currency", draft.currency.clone());
        }
        Completion {
            original,
            fields: gaps,
        }
    });
    let rewatch = if completion.is_none() && !draft.title.is_empty() {
        records
            .iter()
            .filter(|r| r.title.trim() == draft.title)
            .count()
    } else {
        0
    };
    TicketReview {
        ticket,
        source,
        fields,
        doubtful,
        completion,
        rewatch,
    }
}
