use super::{
    format::{format_brand_color, format_category},
    name_matching::cleaned_name,
    rules::normalize_date,
};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

pub const WANDA_REBRAND_DATE: &str = "2026.04.20";
pub const DOLBY_REBRAND_DATE: &str = "2019.11.15";

pub const CINEMA_CHAINS: &[(&str, &str)] = &[
    ("万达", "万达"),
    ("万象", "万象"),
    ("cgv", "CGV"),
    ("卢米埃", "卢米埃"),
    ("博纳", "博纳"),
    ("奥斯卡", "奥斯卡"),
    ("幸福蓝海", "幸福蓝海"),
    ("沃美", "沃美"),
    ("寰映", "寰映"),
    ("上影", "上影"),
    ("sfc", "上影"),
    ("横店", "横店"),
    ("中影", "中影"),
    ("英皇", "英皇"),
    ("ume", "UME"),
    ("金逸", "金逸"),
    ("大地", "大地"),
    ("耀莱", "耀莱成龙"),
    ("星轶", "星轶"),
    ("华夏", "华夏"),
    ("保利", "保利"),
    ("百老汇", "百老汇"),
    ("嘉禾", "嘉禾"),
    ("mcl", "MCL"),
    ("星美", "星美"),
    ("太平洋", "太平洋"),
    ("苏宁", "苏宁"),
    ("文投", "文投"),
    ("喜满客", "喜满客"),
    ("海岸", "海岸"),
    ("宝能", "宝能"),
    ("银兴", "银兴"),
    ("新天地", "新天地"),
    ("嘉华", "嘉华"),
    ("百丽宫", "百丽宫"),
    ("飞扬", "飞扬"),
    ("cinema city", "Cinema City"),
    ("amc", "AMC"),
    ("cinemark", "Cinemark"),
];

pub fn chain_logo_name(chain: &str, date: Option<&str>) -> Option<&'static str> {
    Some(match chain {
        "万达" if before(date, WANDA_REBRAND_DATE) => "chain-wanda",
        "万达" => "chain-wanda-rtime",
        "万象" => "chain-mixc",
        "CGV" => "chain-cgv",
        "卢米埃" => "chain-lumiere",
        "博纳" => "chain-bona",
        "幸福蓝海" => "chain-omnijoi",
        "沃美" => "chain-wome",
        "寰映" => "chain-huanying",
        "上影" => "chain-sfc",
        "横店" => "chain-hengdian",
        "中影" => "chain-chinafilm",
        "英皇" => "chain-emperor",
        "UME" => "chain-ume",
        "金逸" => "chain-jinyi",
        "大地" => "chain-dadi",
        "耀莱成龙" => "chain-yaolai",
        "星轶" => "chain-xingyi",
        "保利" => "chain-poly",
        "百老汇" => "chain-broadway",
        "嘉禾" => "chain-goldenharvest",
        "MCL" => "chain-mcl",
        "星美" => "chain-stellar",
        "太平洋" => "chain-pacific",
        "喜满客" => "chain-ximanke",
        "宝能" => "chain-baoneng",
        "新天地" => "chain-xintiandi",
        "百丽宫" => "chain-palace",
        "Cinema City" => "chain-cinemacity",
        "AMC" => "chain-amc",
        "Cinemark" => "chain-cinemark",
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FormatBrand {
    Imax,
    DolbyCinema,
    DolbyVisionAtmos,
    DolbyVision,
    DolbyAtmos,
    Cinity,
    Cled,
    Onyx,
    Cgs,
    DtsX,
    FourDX,
    ScreenX,
    Mx4d,
    Luxe,
}
use FormatBrand::*;
impl FormatBrand {
    pub const ALL: &[Self] = &[
        Imax,
        DolbyCinema,
        DolbyVisionAtmos,
        DolbyVision,
        DolbyAtmos,
        Cinity,
        Cled,
        Onyx,
        Cgs,
        DtsX,
        FourDX,
        ScreenX,
        Mx4d,
        Luxe,
    ];
    pub fn logo_name(self) -> &'static str {
        match self {
            Imax => "format-imax",
            DolbyCinema => "format-dolby-cinema",
            DolbyVisionAtmos => "format-dolby-vision-atmos",
            DolbyVision => "format-dolby-vision",
            DolbyAtmos => "format-dolby-atmos",
            Cinity => "format-cinity",
            Cled => "format-cled",
            Onyx => "format-onyx",
            Cgs => "format-cgs",
            DtsX => "format-dtsx",
            FourDX => "format-4dx",
            ScreenX => "format-screenx",
            Mx4d => "format-mx4d",
            Luxe => "format-luxe",
        }
    }
    pub fn wordmark(self) -> &'static str {
        match self {
            Imax => "IMAX",
            DolbyCinema => "Dolby Cinema",
            DolbyVisionAtmos => "Dolby Vision + Atmos",
            DolbyVision => "Dolby Vision",
            DolbyAtmos => "Dolby Atmos",
            Cinity => "CINITY",
            Cled => "CLED",
            Onyx => "ONYX",
            Cgs => "中国巨幕",
            DtsX => "DTS:X",
            FourDX => "4DX",
            ScreenX => "ScreenX",
            Mx4d => "MX4D",
            Luxe => "LUXE",
        }
    }
    pub fn words(self) -> &'static [&'static str] {
        match self {
            Imax => &["imax"],
            DolbyCinema => &["杜比影院", "dolby cinema"],
            DolbyVisionAtmos => &[
                "杜比视界·杜比全景声",
                "杜比视界+杜比全景声",
                "杜比视界 + 杜比全景声",
                "杜比视界·全景声",
                "杜比视界+全景声",
                "杜比视界 + 全景声",
                "杜比视界 · 全景声",
                "杜比视界/全景声",
                "杜比视界 / 全景声",
                "杜比视界全景声",
                "dolby vision + dolby atmos",
                "dolby vision + atmos",
                "dolby vision+atmos",
                "dolby vision and atmos",
                "dolby vision·atmos",
                "vision + atmos",
            ],
            DolbyVision => &["杜比视界", "dolby vision"],
            DolbyAtmos => &["杜比全景声", "dolby atmos", "全景声", "atmos"],
            Cinity => &["cinity"],
            Cled => &["cled"],
            Onyx => &["onyx"],
            Cgs => &["中国巨幕", "cgs"],
            DtsX => &["dts:x", "dts-x", "dtsx"],
            FourDX => &["4dx"],
            ScreenX => &["screenx"],
            Mx4d => &["mx4d"],
            Luxe => &["luxe 巨幕", "luxe巨幕", "luxe"],
        }
    }

    pub fn spoken_name(self) -> &'static str {
        match self {
            DolbyCinema => "杜比影院",
            DolbyVisionAtmos => "杜比视界加全景声",
            DolbyVision => "杜比视界",
            DolbyAtmos => "杜比全景声",
            _ => self.wordmark(),
        }
    }

    pub fn color_hex(self) -> u32 {
        format_brand_color(match self {
            Imax => "IMAX 氙灯",
            DolbyVision | DolbyCinema | DolbyVisionAtmos | DolbyAtmos => "杜比视界",
            Cinity | Cled => "CINITY",
            Cgs => "中国巨幕",
            Luxe => "LUXE 巨幕",
            Onyx => "Onyx LED",
            FourDX => "4DX",
            Mx4d => "MX4D",
            ScreenX => "ScreenX",
            DtsX => "",
        })
    }

    fn mentioned(self, lower: &str) -> bool {
        self.words().iter().any(|&w| lower.contains(w))
    }
}

fn before(date: Option<&str>, threshold: &str) -> bool {
    date.map(str::trim)
        .filter(|s| !s.is_empty())
        .is_some_and(|s| normalize_date(&s.replace('-', ".")).as_str() < threshold)
}

pub fn format_logo_name(brand: FormatBrand, date: Option<&str>) -> &'static str {
    if before(date, DOLBY_REBRAND_DATE) {
        match brand {
            DolbyCinema => return "format-dolby-cinema-legacy",
            DolbyVision => return "format-dolby-vision-legacy",
            DolbyAtmos => return "format-dolby-atmos-legacy",
            _ => {}
        }
    }
    brand.logo_name()
}

fn logo(brand: FormatBrand, caption: Option<&str>, date: Option<&str>) -> &'static str {
    if brand == Cinity && caption.is_some_and(|s| s.to_ascii_lowercase().contains("led")) {
        "format-cinity-led"
    } else {
        format_logo_name(brand, date)
    }
}

const SCREEN: &[FormatBrand] = &[
    DolbyVisionAtmos,
    DolbyCinema,
    Cinity,
    Cled,
    Imax,
    Cgs,
    Onyx,
    Mx4d,
    FourDX,
    ScreenX,
    Luxe,
    DolbyVision,
];
const SOUND: &[FormatBrand] = &[DolbyAtmos, DtsX];

fn leftover(text: &str) -> Option<String> {
    static KNOWN: LazyLock<Regex> = LazyLock::new(|| {
        let mut words: Vec<_> = FormatBrand::ALL
            .iter()
            .flat_map(|b| b.words().iter().copied())
            .chain(["2d", "3d", "影厅", "厅"])
            .collect();
        words.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
        Regex::new(&format!(
            "(?i){}",
            words
                .into_iter()
                .map(regex::escape)
                .collect::<Vec<_>>()
                .join("|")
        ))
        .unwrap()
    });
    let stripped = KNOWN.replace_all(text, " ");
    let rest = stripped
        .split(|c: char| c.is_whitespace() || "/／·•,，、+＋|｜()（）".contains(c))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (!rest.is_empty()).then_some(rest)
}

fn label_color(brand: Option<FormatBrand>, extra: Option<&str>, fallback: &str) -> u32 {
    let text = extra.unwrap_or_default().to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    let category = match brand {
        Some(Imax) if has(&["胶片", "film", "70mm", "15/70"]) => "IMAX 胶片",
        Some(Imax) if has(&["球幕", "dome", "omnimax"]) => "IMAX 球幕",
        Some(Imax) if has(&["激光", "laser", "cola", "xt", "gt"]) => "IMAX 激光",
        Some(b) => return b.color_hex(),
        None if has(&["球幕", "天象", "dome", "planetarium"]) => "球幕",
        None if has(&["飞行", "环幕", "弧幕", "穹幕"]) => "环幕 / 飞行",
        None if has(&["动感", "4d"]) => "4D 动感",
        None if has(&["胶片", "film", "70mm", "35mm", "16mm"]) => "胶片",
        None => fallback,
    };
    format_brand_color(category)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct FilmFormat {
    pub brand: Option<FormatBrand>,
    pub dimension: Option<&'static str>,
    pub sound: Vec<FormatBrand>,
    pub extra: Option<String>,
}

impl FilmFormat {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn caption(&self) -> String {
        self.dimension
            .into_iter()
            .chain(self.extra.as_deref())
            .collect::<Vec<_>>()
            .join(" · ")
    }
    pub fn color_hex(&self) -> u32 {
        label_color(
            self.brand,
            self.extra.as_deref(),
            if self.dimension == Some("3D") {
                "普通 3D"
            } else {
                "普通 2D"
            },
        )
    }
    pub fn logo_name(&self, date: Option<&str>) -> Option<&'static str> {
        self.brand.map(|b| logo(b, self.extra.as_deref(), date))
    }
}

pub fn film_format(format: &str) -> FilmFormat {
    let text: String = format.nfkc().collect();
    let lower = text.to_lowercase();
    let brand = SCREEN.iter().copied().find(|b| b.mentioned(&lower));
    let sound = SOUND
        .iter()
        .copied()
        .filter(|b| {
            b.mentioned(&lower)
                && !(*b == DolbyAtmos && matches!(brand, Some(DolbyCinema | DolbyVisionAtmos)))
        })
        .collect();
    let dimension = if lower.contains("3d") {
        Some("3D")
    } else if lower.contains("2d") {
        Some("2D")
    } else {
        None
    };
    FilmFormat {
        brand,
        dimension,
        sound,
        extra: leftover(&text),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SpecialHall {
    pub brand: Option<FormatBrand>,
    pub variant: Option<String>,
}

impl SpecialHall {
    pub fn color_hex(&self) -> u32 {
        label_color(self.brand, self.variant.as_deref(), "")
    }
    pub fn logo_name(&self, date: Option<&str>) -> Option<&'static str> {
        self.brand.map(|b| logo(b, self.variant.as_deref(), date))
    }
}

pub fn special_hall(special: Option<&str>) -> Option<SpecialHall> {
    let text: String = special?.nfkc().collect();
    let lower = text.trim().to_lowercase();
    if lower.is_empty() {
        return None;
    }
    let mut brand = SCREEN
        .iter()
        .chain(SOUND)
        .copied()
        .find(|b| b.mentioned(&lower));
    if matches!(brand, None | Some(DolbyVision | DolbyAtmos))
        && !DolbyCinema.mentioned(&lower)
        && DolbyVision.mentioned(&lower)
        && DolbyAtmos.mentioned(&lower)
    {
        brand = Some(DolbyVisionAtmos);
    }
    Some(SpecialHall {
        brand,
        variant: leftover(&text),
    })
}

pub fn is_unknown_cinema(name: &str) -> bool {
    matches!(name.trim(), "" | "?" | "？")
}

pub(crate) fn remove_generic_words(name: &str) -> String {
    static GENERIC: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        "(?i)国际影城|电影城堡|电影中心|电影城|电影院|大戏院|大戲院|影城|影院|戏院|戲院|影都|国际|國際|艺术|藝術|imax|cinity|dolby|杜比|激光|巨幕|全景声|led|4dx|screenx|cgs|旗舰|店|厅").unwrap()
    });
    GENERIC.replace_all(name, "").into_owned()
}

fn chain_head(name: &str) -> String {
    cleaned_name(name)
        .nfkc()
        .take_while(|&c| c != '(')
        .collect()
}

fn known_chain(head: &str) -> Option<(&'static str, &'static str)> {
    let lower = head.to_lowercase();
    CINEMA_CHAINS
        .iter()
        .copied()
        .find(|(keyword, _)| lower.contains(keyword))
}

pub fn cinema_chain_keyword(name: &str) -> Option<&'static str> {
    known_chain(&chain_head(name)).map(|(keyword, _)| keyword)
}

pub fn cinema_chain(name: &str) -> String {
    if is_unknown_cinema(name) {
        return String::new();
    }
    let head = chain_head(name);
    if let Some((_, name)) = known_chain(&head) {
        return name.into();
    }
    let rest = remove_generic_words(&head);
    if rest.trim().is_empty() {
        head.trim().into()
    } else {
        rest.trim().into()
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrandResolution {
    pub chain: String,
    pub chain_logo: Option<&'static str>,
    pub category: &'static str,
    pub film: FilmFormat,
    pub film_logo: Option<&'static str>,
    pub film_color: u32,
    pub sound_logos: Vec<&'static str>,
    pub hall: Option<SpecialHall>,
    pub hall_logo: Option<&'static str>,
    pub hall_color: Option<u32>,
}

pub fn resolve_brands_and_format(
    cinema: &str,
    format: &str,
    special: Option<&str>,
    date: Option<&str>,
) -> BrandResolution {
    let chain = cinema_chain(cinema);
    let film = film_format(format);
    let hall = special_hall(special);
    BrandResolution {
        chain_logo: chain_logo_name(&chain, date),
        chain,
        category: format_category(format, special),
        film_logo: film.logo_name(date),
        film_color: film.color_hex(),
        sound_logos: film
            .sound
            .iter()
            .map(|&b| format_logo_name(b, date))
            .collect(),
        film,
        hall_logo: hall.as_ref().and_then(|h| h.logo_name(date)),
        hall_color: hall.as_ref().map(SpecialHall::color_hex),
        hall,
    }
}
