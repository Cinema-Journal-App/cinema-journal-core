//! 详情卡由本机的两份独立缓存组成。评分缺失不阻塞影片资料，未匹配也能按原片名跳转。
use super::{ExternalRatings, FilmInfo, douban_link, imdb_link, tmdb_link};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct Details {
    pub info: FilmInfo,
}

#[derive(Serialize)]
pub struct FilmCard {
    facts: String,
    countries: Vec<String>,
    directors: String,
    cast: String,
    #[serde(rename = "originalTitle")]
    original_title: String,
    tagline: String,
    overview: String,
    ratings: Vec<Rating>,
    douban: String,
    imdb: Option<String>,
    tmdb: Option<String>,
}

#[derive(Serialize)]
struct Rating {
    source: &'static str,
    value: String,
    detail: String,
}

fn people(n: i64) -> String {
    match n {
        ..10000 => format!("{n} 人评分"),
        10000..100000 => format!("{:.1} 万人评分", n as f64 / 10000.),
        _ => format!("{:.0} 万人评分", n as f64 / 10000.),
    }
}

fn names(list: &[String], n: usize) -> String {
    list[..list.len().min(n)].join(" / ")
}

pub fn film_card(
    title: &str,
    id: i64,
    details: Option<Details>,
    extra: Option<ExternalRatings>,
) -> FilmCard {
    let info = details.map(|d| d.info).filter(|i| i.tmdb_id == id);
    let imdb_id = info.as_ref().and_then(|i| i.imdb_id.as_deref());
    let mut card = FilmCard {
        facts: String::new(),
        countries: Vec::new(),
        directors: String::new(),
        cast: String::new(),
        original_title: String::new(),
        tagline: String::new(),
        overview: String::new(),
        ratings: Vec::new(),
        douban: douban_link(imdb_id, title),
        imdb: imdb_id.map(imdb_link),
        tmdb: (id > 0).then(|| tmdb_link(id)),
    };
    let Some(i) = info else { return card };
    let mut facts = Vec::new();
    if let Some(year) = i.release_year() {
        facts.push(year.to_string());
    }
    if !i.genres.is_empty() {
        facts.push(names(&i.genres, 3));
    }
    if let Some(min) = i.runtime {
        facts.push(if min >= 60 {
            format!("{} 小时 {} 分", min / 60, min % 60)
        } else {
            format!("{min} 分钟")
        });
    }
    card.facts = facts.join(" · ");
    card.countries = i.countries.into_iter().take(3).collect();
    card.directors = names(&i.directors, 3);
    card.cast = names(&i.cast, 5);
    if i.original_title != i.title && i.original_title != title {
        card.original_title = i.original_title;
    }
    card.tagline = i.tagline;
    card.overview = i.overview;
    if let Some(score) = i.vote_average
        && i.vote_count >= 10
    {
        card.ratings.push(Rating {
            source: "TMDB",
            value: format!("{score:.1}"),
            detail: people(i.vote_count),
        });
    }
    if let Some(extra) = extra
        && i.imdb_id.is_some()
    {
        if let Some(value) = extra.imdb {
            let detail = extra
                .imdb_votes
                .and_then(|s| s.replace(',', "").parse().ok())
                .map(people)
                .unwrap_or_default();
            card.ratings.push(Rating {
                source: "IMDb",
                value,
                detail,
            });
        }
        if let Some(value) = extra.rotten_tomatoes {
            card.ratings.push(Rating {
                source: "烂番茄",
                value,
                detail: "影评人新鲜度".into(),
            });
        }
        if let Some(value) = extra.metacritic {
            card.ratings.push(Rating {
                source: "Metacritic",
                value,
                detail: "媒体综合".into(),
            });
        }
    }
    card
}
