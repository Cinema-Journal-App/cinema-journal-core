//! 影院地址的经纬度转换。范围使用 Natural Earth 1:10m v5.1.1 的 CHN 多边形。
use serde::{Deserialize, Serialize};
use std::{f64::consts::PI, sync::LazyLock};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Coordinate {
    pub latitude: f64,
    pub longitude: f64,
}

pub fn in_mainland(p: Coordinate) -> bool {
    static RINGS: LazyLock<Vec<Vec<[f64; 2]>>> =
        LazyLock::new(|| serde_json::from_str(include_str!("../../data/mainland.json")).unwrap());
    let (x, y) = (p.longitude, p.latitude);
    if !(73.0..=135.0).contains(&x) || !(15.0..=54.0).contains(&y) {
        return false;
    }
    let mut inside = false;
    for ring in RINGS.iter() {
        for edge in ring.windows(2) {
            let [x1, y1] = edge[0];
            let [x2, y2] = edge[1];
            if (y1 > y) != (y2 > y) && x < x1 + (y - y1) * (x2 - x1) / (y2 - y1) {
                inside = !inside;
            }
        }
    }
    inside
}

fn offset(p: Coordinate) -> (f64, f64) {
    const A: f64 = 6_378_245.;
    const E2: f64 = 0.006_693_421_622_965_943;
    let (x, y) = (p.longitude - 105., p.latitude - 35.);
    let wave = |n: f64| (PI * n).sin();
    let base = 20. * (wave(6. * x) + wave(2. * x));
    let lat = -100.
        + 2. * x
        + 3. * y
        + 0.2 * y * y
        + 0.1 * x * y
        + 0.2 * x.abs().sqrt()
        + (base + 20. * wave(y) + 40. * wave(y / 3.) + 160. * wave(y / 12.) + 320. * wave(y / 30.))
            * 2.
            / 3.;
    let lon = 300.
        + x
        + 2. * y
        + 0.1 * x * x
        + 0.1 * x * y
        + 0.1 * x.abs().sqrt()
        + (base + 20. * wave(x) + 40. * wave(x / 3.) + 150. * wave(x / 12.) + 300. * wave(x / 30.))
            * 2.
            / 3.;
    let phi = p.latitude.to_radians();
    let q = 1. - E2 * phi.sin().powi(2);
    let n = A / q.sqrt();
    (
        (lat * q / (n * (1. - E2))).to_degrees(),
        (lon / (n * phi.cos())).to_degrees(),
    )
}

pub fn wgs84_to_gcj02(p: Coordinate) -> Coordinate {
    if !in_mainland(p) {
        return p;
    }
    let (lat, lon) = offset(p);
    Coordinate {
        latitude: p.latitude + lat,
        longitude: p.longitude + lon,
    }
}

pub fn gcj02_to_wgs84(p: Coordinate) -> Coordinate {
    if !in_mainland(p) {
        return p;
    }
    let mut guess = p;
    for _ in 0..5 {
        let (lat, lon) = offset(guess);
        guess = Coordinate {
            latitude: p.latitude - lat,
            longitude: p.longitude - lon,
        };
    }
    guess
}
