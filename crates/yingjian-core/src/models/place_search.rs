use super::{CinemaLocation, geo::Coordinate};
use crate::{Error, HttpRequest, HttpTransport, Result};
use serde::Deserialize;
use url::Url;

#[derive(Deserialize)]
struct SearchResult {
    features: Vec<Feature>,
}
#[derive(Deserialize)]
struct Feature {
    properties: Properties,
    geometry: Geometry,
}
#[derive(Deserialize)]
struct Geometry {
    coordinates: [f64; 2],
}
#[derive(Deserialize)]
struct Properties {
    name: Option<String>,
    country: Option<String>,
    state: Option<String>,
    city: Option<String>,
    street: Option<String>,
    housenumber: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
}

pub fn search_places(
    query: &str,
    center: Option<Coordinate>,
    cities_only: bool,
    transport: &dyn HttpTransport,
) -> Result<Vec<CinemaLocation>> {
    let mut url = Url::parse("https://photon.komoot.io/api/").unwrap();
    url.query_pairs_mut()
        .append_pair("q", query)
        .append_pair("limit", "8");
    if let Some(center) = center {
        url.query_pairs_mut()
            .append_pair("lat", &center.latitude.to_string())
            .append_pair("lon", &center.longitude.to_string());
    }
    let result = transport.send(HttpRequest::new("GET", url))?;
    if !(200..300).contains(&result.status) {
        return Err(Error::HttpStatus(result.status));
    }
    let result: SearchResult = serde_json::from_str(&result.body)?;
    let mut places = Vec::new();
    for feature in result.features {
        let p = feature.properties;
        let Some(name) = p.name.filter(|n| !n.is_empty()) else {
            continue;
        };
        if cities_only
            && !matches!(
                p.kind.as_deref(),
                Some("city" | "district" | "county" | "state" | "locality")
            )
        {
            continue;
        }
        let mut parts = Vec::new();
        for part in [p.country, p.state, p.city, p.street, p.housenumber]
            .into_iter()
            .flatten()
        {
            if !part.is_empty() && !parts.contains(&part) {
                parts.push(part);
            }
        }
        let [longitude, latitude] = feature.geometry.coordinates;
        places.push(CinemaLocation {
            name,
            address: parts.join(" "),
            latitude,
            longitude,
        });
    }
    Ok(places)
}
