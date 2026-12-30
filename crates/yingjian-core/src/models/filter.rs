use super::{MovieRecord, format::format_category};
use serde::{Deserialize, Serialize};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RecordSort {
    #[default]
    DateDesc,
    DateAsc,
    PriceDesc,
    PriceAsc,
    TitleAsc,
}

impl RecordSort {
    pub fn label(self) -> &'static str {
        match self {
            Self::DateDesc => "最新观影",
            Self::DateAsc => "最早观影",
            Self::PriceDesc => "票价从高到低",
            Self::PriceAsc => "票价从低到高",
            Self::TitleAsc => "片名 A–Z",
        }
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RecordFilter {
    pub query: String,
    pub year: Option<i32>,
    pub region: Option<String>,
    pub format_category: Option<String>,
    pub cinema: Option<String>,
    pub only_with_photo: bool,
    pub sort: RecordSort,
    #[serde(rename = "photoIDs")]
    pub photo_ids: BTreeSet<String>,
    pub poster_titles: BTreeMap<String, String>,
}

pub(super) fn fold(s: &str) -> String {
    s.nfkd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

pub(crate) fn title_cmp(a: &str, b: &str) -> Ordering {
    use icu_collator::{Collator, CollatorBorrowed};
    use icu_locale_core::Locale;
    use std::sync::LazyLock;
    static ZH: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| {
        let locale: Locale = "zh-CN-u-kn-true".parse().unwrap();
        Collator::try_new(locale.into(), Default::default()).unwrap()
    });
    ZH.compare(a, b)
}

impl RecordFilter {
    pub fn active_constraint_count(&self) -> usize {
        [
            self.year.is_some(),
            self.region.is_some(),
            self.format_category.is_some(),
            self.cinema.is_some(),
            self.only_with_photo,
        ]
        .into_iter()
        .filter(|b| *b)
        .count()
    }
    pub fn is_active(&self) -> bool {
        !self.query.trim().is_empty()
            || self.active_constraint_count() > 0
            || self.sort != RecordSort::DateDesc
    }
    pub fn reset_constraints(&mut self) {
        self.year = None;
        self.region = None;
        self.format_category = None;
        self.cinema = None;
        self.only_with_photo = false;
        self.sort = RecordSort::DateDesc;
    }

    pub fn apply<'a>(&self, records: &'a [MovieRecord]) -> Vec<&'a MovieRecord> {
        let tokens: Vec<_> = self.query.split_whitespace().map(fold).collect();
        let mut out: Vec<_> = records
            .iter()
            .filter(|r| {
                if self.year.is_some_and(|y| {
                    r.date
                        .get(..4)
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(r.year)
                        != y
                }) || self.region.as_ref().is_some_and(|s| s != r.region.trim())
                    || self.cinema.as_ref().is_some_and(|s| s != r.cinema.trim())
                    || self
                        .format_category
                        .as_ref()
                        .is_some_and(|s| s != format_category(&r.format, r.special.as_deref()))
                    || (self.only_with_photo && !self.photo_ids.contains(&r.id))
                {
                    return false;
                }
                if tokens.is_empty() {
                    return true;
                }
                let fields = [
                    r.title.as_str(),
                    &r.cinema,
                    &r.region,
                    &r.hall,
                    &r.seat,
                    &r.format,
                    r.special.as_deref().unwrap_or_default(),
                    r.note.as_deref().unwrap_or_default(),
                    &r.date,
                    self.poster_titles.get(&r.id).map_or("", String::as_str),
                ]
                .into_iter()
                .chain(
                    r.custom_fields
                        .iter()
                        .flat_map(|f| [f.name.as_str(), f.value.as_str()]),
                )
                .map(fold)
                .collect::<Vec<_>>();
                tokens.iter().all(|t| fields.iter().any(|s| s.contains(t)))
            })
            .collect();
        out.sort_by(|a, b| {
            use RecordSort::*;
            let newest = || b.date.cmp(&a.date).then_with(|| a.title.cmp(&b.title));
            match self.sort {
                DateDesc => newest(),
                DateAsc => a.date.cmp(&b.date).then_with(|| a.title.cmp(&b.title)),
                PriceAsc | PriceDesc => match (a.approx_cny(), b.approx_cny()) {
                    (Some(x), Some(y)) if x != y => {
                        if self.sort == PriceAsc {
                            x.total_cmp(&y)
                        } else {
                            y.total_cmp(&x)
                        }
                    }
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    _ => newest(),
                },
                TitleAsc => title_cmp(&a.title, &b.title).then_with(|| b.date.cmp(&a.date)),
            }
        });
        out
    }
}
