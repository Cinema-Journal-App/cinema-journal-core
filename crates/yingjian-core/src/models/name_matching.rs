use super::brands::{cinema_chain, cinema_chain_keyword, is_unknown_cinema, remove_generic_words};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use unicode_normalization::UnicodeNormalization;

pub fn cleaned_name(s: &str) -> String {
    s.replace(
        ['\u{200b}', '\u{200c}', '\u{200d}', '\u{2060}', '\u{feff}'],
        "",
    )
    .trim()
    .into()
}
pub fn comparable_name(s: &str) -> String {
    cleaned_name(s)
        .nfkc()
        .flat_map(char::to_lowercase)
        .filter(|c| !c.is_whitespace())
        .collect()
}
pub fn name_skeleton(s: &str) -> String {
    re!(r"[\p{P}\p{S}]")
        .replace_all(&comparable_name(s), "")
        .into_owned()
}
pub fn simplified_name(s: &str) -> String {
    fast2s::convert(&name_skeleton(s))
}

pub fn cinema_core(name: &str) -> String {
    name_skeleton(&remove_generic_words(&comparable_name(name)))
}
pub fn cinema_branch(name: &str) -> String {
    let core = cinema_core(name);
    if let Some(word) = cinema_chain_keyword(name) {
        core.replace(&name_skeleton(word), "")
    } else {
        core
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "name", rename_all = "camelCase")]
pub enum NameMatch {
    Same(String),
    Likely(String),
    Maybe(String),
    None,
}

pub fn match_cinema(
    name: &str,
    known: &[String],
    city: &str,
    regions: &BTreeMap<String, String>,
) -> NameMatch {
    if is_unknown_cinema(name) {
        return NameMatch::None;
    }
    let candidates = known.iter().filter(|candidate| {
        city.is_empty()
            || regions
                .get(*candidate)
                .is_none_or(|r| r.is_empty() || r == city)
    });
    let key = comparable_name(name);
    if let Some(hit) = candidates.clone().find(|s| comparable_name(s) == key) {
        return NameMatch::Same(hit.clone());
    }
    let key = name_skeleton(name);
    if let Some(hit) = candidates.clone().find(|s| name_skeleton(s) == key) {
        return NameMatch::Same(hit.clone());
    }
    let chain = cinema_chain(name);
    let branch = cinema_branch(name);
    let len = branch.chars().count();
    if chain.is_empty() || len < 2 {
        return NameMatch::None;
    }
    let mut likely = vec![];
    let mut maybe = None;
    let mut best = 0.;
    for candidate in candidates {
        if cinema_chain(candidate) != chain {
            continue;
        }
        let other = cinema_branch(candidate);
        let n = other.chars().count();
        if n < 2 {
            continue;
        }
        let contained = other.contains(&branch) || branch.contains(&other);
        let ratio = len.min(n) as f64 / len.max(n) as f64;
        if contained && ratio >= 0.6 {
            likely.push(candidate);
        } else {
            let score = if contained {
                0.7
            } else {
                bigram_similarity(&branch, &other)
            };
            if score >= 0.6 && score > best {
                maybe = Some(candidate);
                best = score;
            }
        }
    }
    match likely.as_slice() {
        [only] => NameMatch::Likely((*only).clone()),
        [first, ..] => NameMatch::Maybe((*first).clone()),
        [] => maybe.cloned().map_or(NameMatch::None, NameMatch::Maybe),
    }
}

pub fn match_hall(hall: &str, known: &[String]) -> Option<String> {
    fn key(s: &str) -> String {
        name_skeleton(s)
            .replace("影厅", "")
            .replace(['厅', '号'], "")
    }
    fn sorted(s: &str) -> Vec<char> {
        let mut letters: Vec<_> = s.chars().collect();
        letters.sort_unstable();
        letters
    }
    fn digits(s: &str) -> Vec<&str> {
        re!(r"\d+").find_iter(s).map(|m| m.as_str()).collect()
    }
    let k = key(hall);
    if k.is_empty() {
        return None;
    }
    if let Some(hit) = known.iter().find(|s| key(s) == k) {
        return Some(hit.clone());
    }
    let letters = sorted(&k);
    known
        .iter()
        .find(|s| {
            let other = key(s);
            sorted(&other) == letters && digits(&other) == digits(&k)
        })
        .cloned()
}

pub fn match_title(title: &str, known: &[String]) -> Option<String> {
    let key = simplified_name(title);
    if key.is_empty() {
        return None;
    }
    known.iter().find(|s| simplified_name(s) == key).cloned()
}

pub fn bigram_similarity(a: &str, b: &str) -> f64 {
    fn pairs(s: &str) -> Vec<(Option<char>, Option<char>)> {
        let mut iter = s.chars();
        let first = iter.next();
        if iter.clone().next().is_none() {
            return vec![(first, None)];
        }
        s.chars()
            .zip(iter)
            .map(|(l, r)| (Some(l), Some(r)))
            .collect()
    }
    let x = pairs(a);
    let y = pairs(b);
    let total = x.len() + y.len();
    let mut counts = HashMap::new();
    for p in x {
        *counts.entry(p).or_insert(0) += 1;
    }
    let mut shared = 0;
    for p in y {
        if let Some(n) = counts.get_mut(&p)
            && *n > 0
        {
            *n -= 1;
            shared += 1;
        }
    }
    2. * shared as f64 / total as f64
}
