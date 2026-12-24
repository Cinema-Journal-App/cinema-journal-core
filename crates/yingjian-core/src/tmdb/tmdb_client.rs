use super::{FilmInfo, parse_details, query};
use crate::{Error, HttpRequest, HttpTransport, Result, models::PosterMatch};
use serde::{Deserialize, Serialize};

const BASE: &str = "https://api.tmdb.org/3";

pub fn configuration_url(key: &str) -> String {
    format!("{BASE}/configuration?{}", query(&[("api_key", key)]))
}
pub fn search_url(key: &str, title: &str, year: Option<i32>) -> String {
    let mut pairs = vec![("api_key", key), ("query", title)];
    let year = year.map(|y| y.to_string());
    if let Some(y) = year.as_deref() {
        pairs.push(("year", y));
    }
    pairs.push(("language", "zh-CN"));
    format!("{BASE}/search/movie?{}", query(&pairs))
}
pub fn details_url(key: &str, id: i64) -> String {
    format!(
        "{BASE}/movie/{id}?{}",
        query(&[
            ("api_key", key),
            ("language", "zh-CN"),
            ("append_to_response", "credits")
        ])
    )
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TmdbCandidate {
    pub r#match: PosterMatch,
    pub original_title: String,
    pub overview: String,
}

pub fn parse_candidates(
    body: &str,
    fallback_title: &str,
    limit: usize,
) -> Result<Vec<TmdbCandidate>> {
    #[derive(Deserialize)]
    struct Search {
        results: Option<Vec<Entry>>,
    }
    #[derive(Deserialize)]
    struct Entry {
        id: i64,
        title: Option<String>,
        original_title: Option<String>,
        overview: Option<String>,
        poster_path: Option<String>,
        release_date: Option<String>,
    }
    let data: Search = serde_json::from_str(body)?;
    Ok(data
        .results
        .unwrap_or_default()
        .into_iter()
        .take(limit)
        .map(|c| TmdbCandidate {
            r#match: PosterMatch {
                id: c.id,
                poster: c.poster_path,
                title: c.title.unwrap_or_else(|| fallback_title.into()),
                year: c
                    .release_date
                    .and_then(|s| s.chars().take(4).collect::<String>().parse().ok()),
            },
            original_title: c.original_title.unwrap_or_default(),
            overview: c.overview.unwrap_or_default(),
        })
        .collect())
}

pub fn parse_search(body: &str, fallback_title: &str) -> Result<Vec<PosterMatch>> {
    Ok(parse_candidates(body, fallback_title, 8)?
        .into_iter()
        .map(|c| c.r#match)
        .collect())
}

pub fn pick_best_poster(candidates: &[PosterMatch]) -> Option<&PosterMatch> {
    candidates
        .iter()
        .find(|p| p.poster.as_ref().is_some_and(|s| !s.is_empty()))
        .or_else(|| candidates.first())
}

pub struct TmdbClient<'a> {
    pub key: &'a str,
    pub transport: &'a dyn HttpTransport,
}

impl TmdbClient<'_> {
    fn get(&self, url: String) -> Result<String> {
        let response = self.transport.send(HttpRequest::new("GET", url))?;
        match response.status {
            200..=299 => Ok(response.body),
            401 => Err(Error::InvalidApiKey("TMDB")),
            code => Err(Error::HttpStatus(code)),
        }
    }
    pub fn check_key(&self) -> Result<()> {
        self.get(configuration_url(self.key)).map(|_| ())
    }
    pub fn search(&self, title: &str, year: Option<i32>) -> Result<Vec<PosterMatch>> {
        parse_search(&self.get(search_url(self.key, title, year))?, title)
    }
    pub fn candidates(&self, title: &str, year: Option<i32>) -> Result<Vec<TmdbCandidate>> {
        parse_candidates(&self.get(search_url(self.key, title, year))?, title, 20)
    }
    pub fn details(&self, id: i64) -> Result<FilmInfo> {
        parse_details(&self.get(details_url(self.key, id))?)
    }
}
