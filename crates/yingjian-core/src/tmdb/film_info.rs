use super::query;
use crate::{Error, HttpRequest, HttpTransport, Result, models::name_matching::cleaned_name};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilmInfo {
    #[serde(rename = "tmdbID")]
    pub tmdb_id: i64,
    pub title: String,
    pub original_title: String,
    pub overview: String,
    pub tagline: String,
    pub release_date: String,
    pub runtime: Option<i32>,
    pub genres: Vec<String>,
    pub countries: Vec<String>,
    pub vote_average: Option<f64>,
    pub vote_count: i64,
    #[serde(rename = "imdbID")]
    pub imdb_id: Option<String>,
    pub directors: Vec<String>,
    pub cast: Vec<String>,
}
impl FilmInfo {
    pub fn release_year(&self) -> Option<i32> {
        self.release_date.get(..4)?.parse().ok()
    }
}

pub fn parse_details(body: &str) -> Result<FilmInfo> {
    #[derive(Deserialize)]
    struct Named {
        name: Option<String>,
    }
    #[derive(Deserialize)]
    struct Country {
        iso_3166_1: Option<String>,
    }
    #[derive(Deserialize)]
    struct Person {
        name: Option<String>,
        job: Option<String>,
        order: Option<i32>,
    }
    #[derive(Default, Deserialize)]
    struct Credits {
        cast: Option<Vec<Person>>,
        crew: Option<Vec<Person>>,
    }
    #[derive(Deserialize)]
    struct Response {
        id: i64,
        title: Option<String>,
        original_title: Option<String>,
        overview: Option<String>,
        tagline: Option<String>,
        release_date: Option<String>,
        runtime: Option<i32>,
        genres: Option<Vec<Named>>,
        production_countries: Option<Vec<Country>>,
        vote_average: Option<f64>,
        vote_count: Option<i64>,
        imdb_id: Option<String>,
        credits: Option<Credits>,
    }
    let d: Response = serde_json::from_str(body)?;
    let credits = d.credits.unwrap_or_default();
    let mut cast = credits.cast.unwrap_or_default();
    cast.sort_by_key(|p| p.order.unwrap_or(i32::MAX));
    let mut directors = vec![];
    for person in credits.crew.unwrap_or_default() {
        if person.job.as_deref() == Some("Director")
            && let Some(name) = person.name
            && !directors.contains(&name)
        {
            directors.push(name);
        }
    }
    let vote_count = d.vote_count.unwrap_or_default();
    Ok(FilmInfo {
        tmdb_id: d.id,
        title: cleaned_name(d.title.as_deref().unwrap_or_default()),
        original_title: d.original_title.unwrap_or_default(),
        overview: d.overview.unwrap_or_default().trim().into(),
        tagline: d.tagline.unwrap_or_default().trim().into(),
        release_date: d.release_date.unwrap_or_default(),
        runtime: d.runtime.filter(|&m| m > 0),
        genres: d
            .genres
            .unwrap_or_default()
            .into_iter()
            .filter_map(|v| v.name)
            .collect(),
        countries: d
            .production_countries
            .unwrap_or_default()
            .into_iter()
            .filter_map(|v| v.iso_3166_1)
            .collect(),
        vote_average: d.vote_average.filter(|_| vote_count > 0),
        vote_count,
        imdb_id: d.imdb_id.filter(|s| s.starts_with("tt")),
        directors,
        cast: cast.into_iter().filter_map(|p| p.name).take(6).collect(),
    })
}

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalRatings {
    pub imdb: Option<String>,
    pub imdb_votes: Option<String>,
    pub rotten_tomatoes: Option<String>,
    pub metacritic: Option<String>,
}
impl ExternalRatings {
    pub fn is_empty(&self) -> bool {
        self.imdb.is_none() && self.rotten_tomatoes.is_none() && self.metacritic.is_none()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Rating {
    source: String,
    value: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct OmdbResponse {
    response: Option<String>,
    error: Option<String>,
    #[serde(rename = "imdbRating")]
    imdb_rating: Option<String>,
    #[serde(rename = "imdbVotes")]
    imdb_votes: Option<String>,
    metascore: Option<String>,
    ratings: Option<Vec<Rating>>,
}

pub fn parse_ratings(data: &str) -> Result<ExternalRatings> {
    fn present(v: Option<String>) -> Option<String> {
        v.filter(|s| !s.is_empty() && s != "N/A")
    }
    let r: OmdbResponse = serde_json::from_str(data)?;
    if r.response.as_deref() == Some("False") {
        let msg = r.error.unwrap_or_default().to_lowercase();
        if msg.contains("api key") {
            return Err(Error::InvalidApiKey("OMDb"));
        }
        if msg.contains("limit") {
            return Err(Error::LimitReached);
        }
        return Ok(ExternalRatings::default());
    }
    let ratings = r.ratings.unwrap_or_default();
    let source = |name: &str| {
        present(
            ratings
                .iter()
                .find(|r| r.source == name)
                .map(|r| r.value.clone()),
        )
    };
    Ok(ExternalRatings {
        imdb: present(r.imdb_rating),
        imdb_votes: present(r.imdb_votes),
        rotten_tomatoes: source("Rotten Tomatoes"),
        metacritic: present(r.metascore)
            .or_else(|| source("Metacritic")?.split('/').next().map(str::to_owned)),
    })
}

pub fn omdb_url(key: &str, imdb_id: &str) -> String {
    format!(
        "https://www.omdbapi.com/?{}",
        query(&[("i", imdb_id), ("apikey", key)])
    )
}

pub fn omdb_ratings(
    key: &str,
    imdb_id: &str,
    transport: &dyn HttpTransport,
) -> Result<ExternalRatings> {
    let res = transport.send(HttpRequest::new("GET", omdb_url(key, imdb_id)))?;
    match parse_ratings(&res.body) {
        Err(e @ (Error::InvalidApiKey(_) | Error::LimitReached)) => Err(e),
        Ok(r) if (200..300).contains(&res.status) => Ok(r),
        _ if res.status == 401 => Err(Error::InvalidApiKey("OMDb")),
        _ => Err(Error::HttpStatus(res.status)),
    }
}

pub fn douban_link(imdb_id: Option<&str>, title: &str) -> String {
    format!(
        "https://search.douban.com/movie/subject_search?{}",
        query(&[("search_text", imdb_id.unwrap_or(title)), ("cat", "1002")])
    )
}
pub fn imdb_link(id: &str) -> String {
    format!("https://www.imdb.com/title/{id}/")
}
pub fn tmdb_link(id: i64) -> String {
    format!("https://www.themoviedb.org/movie/{id}?language=zh-CN")
}

/// Web 首页展示的评分列表。外部评分不可用时保留 TMDB 结果。
pub fn film_ratings(
    id: i64,
    key: &str,
    omdb_key: Option<&str>,
    transport: &dyn HttpTransport,
) -> Vec<String> {
    #[derive(Deserialize)]
    struct Summary {
        vote_count: Option<i64>,
        vote_average: Option<f64>,
        imdb_id: Option<String>,
    }
    let mut labels = Vec::new();
    if key.is_empty() {
        return labels;
    }
    let url = format!(
        "https://api.tmdb.org/3/movie/{id}?{}",
        query(&[("api_key", key)])
    );
    let fetch = |url| {
        transport
            .send(HttpRequest::new("GET", url))
            .ok()
            .filter(|res| (200..300).contains(&res.status))
            .map(|r| r.body)
    };
    let Some(info) = fetch(url).and_then(|body| serde_json::from_str::<Summary>(&body).ok()) else {
        return labels;
    };
    if let Some(score) = info
        .vote_average
        .filter(|_| info.vote_count.unwrap_or_default() > 0)
    {
        labels.push(format!("TMDB {score:.1}/10"));
    }
    if let Some(key) = omdb_key.filter(|s| !s.is_empty())
        && let Some(imdb) = info.imdb_id.filter(|s| !s.is_empty())
        && let Some(body) = fetch(format!(
            "https://www.omdbapi.com/?{}",
            query(&[("apikey", key), ("i", &imdb)])
        ))
        && let Ok(response) = serde_json::from_str::<OmdbResponse>(&body)
        && response.response.as_deref() != Some("False")
    {
        for r in response.ratings.unwrap_or_default() {
            let name = match r.source.as_str() {
                "Internet Movie Database" => "IMDb",
                "Rotten Tomatoes" => "烂番茄",
                source => source,
            };
            labels.push(format!("{name} {}", r.value));
        }
    }
    labels
}
