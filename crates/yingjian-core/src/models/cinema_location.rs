use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CinemaLocation {
    pub name: String,
    pub address: String,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CinemaCorrection {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<CinemaLocation>,
    pub updated_at: i64,
}
impl CinemaCorrection {
    pub fn key(city: &str, cinema: &str) -> String {
        format!("{city}\n{cinema}")
    }
}
pub type CinemaCorrections = BTreeMap<String, CinemaCorrection>;

use super::name_matching::{NameMatch, match_cinema};
use std::sync::LazyLock;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub const CITY_ALIAS_GROUPS: &[&[&str]] = &[
    &[
        "香港",
        "Hong Kong",
        "中国香港",
        "中國香港",
        "香港特别行政区",
        "香港特別行政區",
    ],
    &[
        "澳门",
        "澳門",
        "Macau",
        "Macao",
        "澳门特别行政区",
        "澳門特別行政區",
    ],
    &["台北", "臺北", "Taipei"],
    &["新北", "New Taipei"],
    &["桃园", "桃園", "Taoyuan"],
    &["台中", "臺中", "Taichung"],
    &["台南", "臺南", "Tainan"],
    &["高雄", "Kaohsiung"],
    &["新竹", "Hsinchu"],
    &["花莲", "花蓮", "Hualien"],
    &["东京", "東京", "东京都", "東京都", "Tokyo"],
    &["大阪", "Osaka"],
    &["京都", "Kyoto"],
    &["横滨", "橫濱", "Yokohama"],
    &["名古屋", "Nagoya"],
    &["札幌", "Sapporo"],
    &["福冈", "福岡", "Fukuoka"],
    &["首尔", "首爾", "서울", "Seoul"],
    &["釜山", "Busan"],
    &["新加坡", "Singapore"],
    &["曼谷", "Bangkok"],
    &["清迈", "清邁", "Chiang Mai"],
    &["吉隆坡", "Kuala Lumpur"],
    &["槟城", "檳城", "Penang"],
    &["悉尼", "雪梨", "Sydney"],
    &["墨尔本", "墨爾本", "Melbourne"],
    &["布里斯班", "Brisbane"],
    &["奥克兰", "奧克蘭", "Auckland"],
    &["伦敦", "倫敦", "London"],
    &["巴黎", "Paris"],
    &["柏林", "Berlin"],
    &["罗马", "羅馬", "Rome"],
    &["马德里", "馬德里", "Madrid"],
    &["巴塞罗那", "巴塞隆納", "Barcelona"],
    &["纽约", "紐約", "New York", "New York City"],
    &["洛杉矶", "洛杉磯", "Los Angeles"],
    &["旧金山", "舊金山", "三藩市", "San Francisco"],
    &["芝加哥", "Chicago"],
    &["西雅图", "西雅圖", "Seattle"],
    &["波士顿", "波士頓", "Boston"],
    &["华盛顿", "華盛頓", "Washington"],
    &["温哥华", "溫哥華", "Vancouver"],
    &["多伦多", "多倫多", "Toronto"],
    &["蒙特利尔", "蒙特婁", "Montreal"],
    &["迪拜", "杜拜", "Dubai"],
    &["北京", "Beijing"],
    &["上海", "Shanghai"],
    &["广州", "廣州", "Guangzhou", "Canton"],
    &["深圳", "Shenzhen"],
    &["成都", "Chengdu"],
    &["杭州", "Hangzhou"],
    &["南京", "Nanjing"],
    &["武汉", "武漢", "Wuhan"],
    &["西安", "Xi'an", "Xian"],
    &["重庆", "重慶", "Chongqing"],
    &["天津", "Tianjin"],
    &["苏州", "蘇州", "Suzhou"],
    &["厦门", "廈門", "Xiamen"],
    &["青岛", "青島", "Qingdao"],
    &["大连", "大連", "Dalian"],
    &["长沙", "長沙", "Changsha"],
    &["昆明", "Kunming"],
    &["哈尔滨", "哈爾濱", "Harbin"],
    &["沈阳", "瀋陽", "Shenyang"],
    &["郑州", "鄭州", "Zhengzhou"],
    &["济南", "濟南", "Jinan"],
    &["合肥", "Hefei"],
    &["福州", "Fuzhou"],
    &["海口", "Haikou"],
    &["三亚", "三亞", "Sanya"],
    &["贵阳", "貴陽", "Guiyang"],
    &["南宁", "南寧", "Nanning"],
    &["南昌", "Nanchang"],
    &["宁波", "寧波", "Ningbo"],
    &["无锡", "無錫", "Wuxi"],
    &["佛山", "Foshan"],
    &["珠海", "Zhuhai"],
    &["东莞", "東莞", "Dongguan"],
    &["中山", "Zhongshan"],
    &["惠州", "Huizhou"],
    &["泉州", "Quanzhou"],
    &["温州", "溫州", "Wenzhou"],
    &["常州", "Changzhou"],
    &["徐州", "Xuzhou"],
    &["烟台", "煙台", "煙臺", "Yantai"],
    &["洛阳", "洛陽", "Luoyang"],
    &["太原", "Taiyuan"],
    &["石家庄", "石家莊", "Shijiazhuang"],
    &["长春", "長春", "Changchun"],
    &["兰州", "蘭州", "Lanzhou"],
    &["乌鲁木齐", "烏魯木齊", "Urumqi"],
];

fn region_text(name: &str) -> String {
    name.nfkd()
        .flat_map(char::to_lowercase)
        .filter(|c| !c.is_whitespace() && !is_combining_mark(*c))
        .collect()
}
static ALIASES: LazyLock<Vec<Vec<String>>> = LazyLock::new(|| {
    CITY_ALIAS_GROUPS
        .iter()
        .map(|g| g.iter().map(|s| region_text(s)).collect())
        .collect()
});

pub fn region_aliases(city: &str) -> Vec<String> {
    let mut name = city.trim();
    for suffix in ["特别行政区", "特別行政區", "市"] {
        if let Some(s) = name.strip_suffix(suffix).filter(|s| !s.is_empty()) {
            name = s;
        }
    }
    let key = region_text(name);
    if key.is_empty() {
        return vec![];
    }
    if let Some(g) = ALIASES.iter().find(|g| g.contains(&key)) {
        return g.clone();
    }
    if key.chars().count() >= 2 {
        // 优先整段地名，例如 New Taipei City 不能先命中 Taipei。
        if let Some((_, group)) = ALIASES
            .iter()
            .flat_map(|group| {
                group
                    .iter()
                    .filter(|s| key.contains(*s))
                    .map(move |s| (s.chars().count(), group))
            })
            .max_by_key(|(len, _)| *len)
        {
            return group.clone();
        }
        if let Some(group) = ALIASES.iter().find(|g| g.iter().any(|s| s.contains(&key))) {
            return group.clone();
        }
    }
    vec![key]
}

fn names_region(address: &str, aliases: &[String]) -> bool {
    if aliases.is_empty() {
        return true;
    }
    aliases.iter().any(|name| {
        if !address.contains(name) {
            return false;
        }
        // 只屏蔽被其他城市名包含的那次出现，如「東京都」中的「京都」。
        let mut rest = std::borrow::Cow::Borrowed(address);
        for longer in ALIASES.iter().flatten().filter(|s| {
            s.len() > name.len() && s.contains(name) && !aliases.contains(s) && address.contains(*s)
        }) {
            rest = std::borrow::Cow::Owned(rest.replace(longer, " "));
        }
        rest.contains(name)
    })
}

fn other_region(address: &str, target: &[String]) -> bool {
    ALIASES.iter().any(|g| {
        g.iter()
            .any(|a| a.chars().count() >= 2 && address.contains(a))
            && g.iter().any(|a| !target.contains(a))
    }) || [
        "省",
        "市",
        "自治区",
        "自治州",
        "地区",
        "特别行政区",
        "特別行政區",
    ]
    .iter()
    .any(|s| address.contains(s))
}

/// 同城优先精确匹配。地址不含城市时只允许唯一同名且未标明异地的候选。
pub fn match_cinema_location<'a>(
    city: &str,
    cinema: &str,
    candidates: &'a [CinemaLocation],
) -> Option<&'a CinemaLocation> {
    let aliases = region_aliases(city);
    let matches = |c: &CinemaLocation| {
        match_cinema(cinema, std::slice::from_ref(&c.name), "", &BTreeMap::new())
    };
    let mut local = false;
    let mut exact = vec![];
    let mut likely = vec![];
    for c in candidates {
        let address = region_text(&c.address);
        if !names_region(&address, &aliases) {
            continue;
        }
        local = true;
        match matches(c) {
            NameMatch::Same(_) => exact.push(c),
            NameMatch::Likely(_) => likely.push(c),
            _ => {}
        }
    }
    if local {
        return match if exact.is_empty() {
            &likely[..]
        } else {
            &exact[..]
        } {
            [hit] => Some(*hit),
            _ => None,
        };
    }
    let mut same = candidates
        .iter()
        .filter(|c| matches!(matches(c), NameMatch::Same(_)));
    let candidate = same.next()?;
    if same.next().is_some() || other_region(&region_text(&candidate.address), &aliases) {
        None
    } else {
        Some(candidate)
    }
}
