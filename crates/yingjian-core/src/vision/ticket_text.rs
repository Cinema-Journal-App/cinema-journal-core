use super::{
    OcrLine, TicketDraft, TicketField,
    ocr_layout::{join_rows, rows},
};
use crate::models::rules::normalize_date;
use chrono::{Datelike, NaiveDate};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedTicket<'a> {
    pub rows: Vec<Vec<&'a OcrLine>>,
    pub full_text: String,
    pub draft: TicketDraft,
}

pub fn parse_ticket_ocr<'a>(
    lines: &'a [OcrLine],
    regions: &[String],
    today: NaiveDate,
) -> ParsedTicket<'a> {
    let rows = rows(lines);
    let full_text = join_rows(&rows);
    let draft = parse_ordered(
        &full_text,
        rows.iter().flatten().copied().collect(),
        regions,
        today,
    );
    ParsedTicket {
        rows,
        full_text,
        draft,
    }
}

pub fn parse_ticket_text(
    text: &str,
    lines: &[OcrLine],
    regions: &[String],
    today: NaiveDate,
) -> TicketDraft {
    parse_ordered(text, lines.iter().collect(), regions, today)
}

fn parse_ordered(
    text: &str,
    lines: Vec<&OcrLine>,
    regions: &[String],
    today: NaiveDate,
) -> TicketDraft {
    let normalized = text.replace('(', "（").replace(')', "）");
    let text = re!(r"[ \t]+").replace_all(&normalized, " ");
    let text = text.as_ref();
    let mut d = TicketDraft::default();
    if let Some(date) = screening_date(text) {
        d.date = date;
    } else if let Some(m) = re!(r"(\d{1,2})\s*月\s*(\d{1,2})\s*日").captures(text)
        && let Some(date) = infer_year(m[1].parse().unwrap_or(0), m[2].parse().unwrap_or(0), today)
    {
        d.date = date;
        d.uncertain.insert(TicketField::Date);
    }

    let mut seats = Vec::new();
    for m in re!(r"(\d{1,2})\s*排\s*(\d{1,2})\s*座").captures_iter(text) {
        let seat = format!("{}排{}座", &m[1], &m[2]);
        if !seats.contains(&seat) {
            seats.push(seat);
        }
    }
    if seats.is_empty() {
        seats.extend(
            re!(r"座位[:：]?\s*([A-Z]\d{1,2}(?:\s+[A-Z]\d{1,2})*)")
                .captures_iter(text)
                .map(|m| m[1].into()),
        );
    }
    d.seat = seats.join(" ");

    let labelled=re!(r"(?i)(?:实付|总价|合计|应付|金额)[^0-9]{0,8}(?:[¥￥]|HK\$|US\$|NT\$|MOP\$?)?\s*(\d+(?:\.\d{1,2})?)").captures(text)
        .or_else(||re!(r"(?i)票价[^0-9]{0,8}(?:[¥￥]|HK\$|US\$|NT\$|MOP\$?)?\s*(\d+(?:\.\d{1,2})?)").captures(text));
    let loose = labelled.is_none();
    let price = labelled
        .or_else(|| {
            re!(r"(?i)(?:[¥￥]|HK\$|US\$|NT\$|MOP\$?)\s*(\d+(?:\.\d{1,2})?)").captures(text)
        })
        .or_else(|| re!(r"(\d+(?:\.\d{1,2})?)\s*元").captures(text));
    d.price = price
        .and_then(|m| m[1].parse::<f64>().ok())
        .filter(|n| *n > 0. && *n < 20000.);
    if loose && d.price.is_some() {
        d.uncertain.insert(TicketField::Price);
    }
    d.currency = if re!(r"(?i)HK\$|HKD|港币|港幣").is_match(text) {
        "HKD"
    } else if re!(r"(?i)MOP|澳门币|澳門幣").is_match(text) {
        "MOP"
    } else if re!(r"(?i)NT\$|TWD|新台币|新台幣").is_match(text) {
        "TWD"
    } else if re!(r"(?i)US\$|USD|美元").is_match(text) {
        "USD"
    } else {
        "CNY"
    }
    .into();

    for line in &lines {
        let s = line
            .text
            .replace('(', "（")
            .replace(')', "）")
            .replace(char::is_whitespace, "");
        let s = re!(r"^(?:影院|影城|电影院|影院名称|地址)[:：]").replace(&s, "");
        if let Some(m) =
            re!(r"[^\s，,、]{2,30}(?:影城|影院|戏院|戲院|电影城|电影中心)(?:（[^）]{2,25}）)?")
                .find(&s)
            && m.as_str().chars().count() > d.cinema.chars().count()
        {
            d.cinema = m.as_str().into();
        }
    }
    d.hall=re!(r"(?:\d{1,2}号)?[A-Za-z一-龥+·]{0,12}?(?:激光|巨幕|杜比|全景声|IMAX|CINITY|LED|DTS|球幕|天象|环幕|飞行)?厅")
        .find(text).filter(|m|!re!("影城|影院").is_match(m.as_str()))
        .or_else(||re!(r"(?i)House\s*\d+").find(text)).map(|m|m.as_str().to_owned()).unwrap_or_default();
    let dimension = if re!(r"(?i)(?:^|[^0-9])3d(?:$|[^a-z0-9])").is_match(text) {
        "3D"
    } else {
        "2D"
    };
    (d.format, d.special) = format_and_special(text, dimension);
    let notes = [
        "点映",
        "路演",
        "观影团",
        "国语",
        "配音",
        "首映",
        "零点场",
        "包场",
    ]
    .into_iter()
    .filter(|s| text.contains(s))
    .collect::<Vec<_>>();
    if !notes.is_empty() {
        d.note = Some(notes.join(" "));
    }
    d.title = guess_title(&lines);
    if !d.title.is_empty() {
        d.uncertain.insert(TicketField::Title);
    }
    d.city = regions
        .iter()
        .rev()
        .filter(|s| s.chars().count() >= 2 && text.contains(*s))
        .max_by_key(|s| s.chars().count())
        .cloned()
        .unwrap_or_default();
    d
}

pub fn screening_date(text: &str) -> Option<String> {
    let mut best = None;
    for m in re!(r"(20\d{2})\s*[年.\-/]\s*(\d{1,2})\s*[月.\-/]\s*(\d{1,2})").captures_iter(text) {
        let month = m[2].parse::<u32>().unwrap_or_default();
        let day = m[3].parse::<u32>().unwrap_or_default();
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            continue;
        }
        let span = m.get(0).unwrap();
        let after: String = text[span.end()..].chars().take(16).collect();
        let prefix = &text[..span.start()];
        let before = &prefix[prefix.char_indices().rev().nth(7).map_or(0, |x| x.0)..];
        let score = i32::from(re!(r"周[一二三四五六日天]|星期|\d{1,2}:\d{2}").is_match(&after))
            - 2 * i32::from(re!("下单|购买|购票|支付|订单|付款|有效期").is_match(before));
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, normalize_date(&format!("{}.{month}.{day}", &m[1]))));
        }
    }
    best.map(|v| v.1)
}

pub fn infer_year(month: u32, day: u32, today: NaiveDate) -> Option<String> {
    let date = NaiveDate::from_ymd_opt(today.year(), month, day)?;
    let year = today.year() - i32::from((date - today).num_days() > 62);
    Some(format!("{year}.{month:02}.{day:02}"))
}

pub fn format_and_special(text: &str, dimension: &str) -> (String, Option<String>) {
    let lower = text.to_lowercase();
    let has = |s: &str| lower.contains(s);
    let pair = |format: String, special: &str| (format, Some(special.to_owned()));
    let dim = |name: &str| format!("{name} {dimension}");
    if has("杜比影院") || has("杜比视界") {
        return pair(
            dim("杜比视界"),
            if has("杜比视界") {
                "杜比视界·全景声厅"
            } else {
                "杜比影院"
            },
        );
    }
    if re!(r"cinity\s*led").is_match(&lower) {
        return pair(dim("CINITY LED"), "CINITY LED");
    }
    if has("cinity") {
        return pair(dim("CINITY"), "CINITY");
    }
    if has("中国巨幕") || has("cgs") {
        return pair(dim("中国巨幕 CGS"), "中国巨幕 CGS");
    }
    if has("mx4d") {
        return pair(dim("MX4D"), "MX4D");
    }
    if has("4dx") {
        return pair(dim("4DX"), "4DX");
    }
    if has("luxe") {
        return pair(dimension.into(), "LUXE 巨幕");
    }
    if has("screenx") {
        return pair("ScreenX".into(), "ScreenX");
    }
    if has("onyx") {
        return pair(dimension.into(), "Onyx LED");
    }
    if has("imax") {
        if re!(r"胶片|15/70|70\s*mm").is_match(&lower) {
            return pair("IMAX 70mm 胶片".into(), "IMAX GT 胶片");
        }
        if has("球幕") || has("omnimax") || has("dome") {
            return pair(dim("IMAX"), "IMAX 球幕");
        }
        return (dim("IMAX"), None);
    }
    if re!(r"全景声|dolby\s*atmos").is_match(&lower) {
        return pair(dimension.into(), "杜比全景声厅");
    }
    if has("球幕") || has("dome") {
        return pair(dim("球幕"), "球幕影院");
    }
    if has("天象") {
        return pair(dimension.into(), "天象厅");
    }
    if has("飞行影院") {
        return pair(dimension.into(), "飞行影院");
    }
    if has("环幕") || has("弧幕") || has("穹幕") {
        return pair(dimension.into(), "360° 环幕");
    }
    for (pattern, label) in [
        (re!(r"70\s*mm"), "70mm 胶片"),
        (re!(r"35\s*mm"), "35mm 胶片"),
        (re!(r"16\s*mm"), "16mm 胶片"),
    ] {
        if pattern.is_match(&lower) {
            return (label.into(), None);
        }
    }
    (dimension.into(), None)
}

pub fn guess_title(lines: &[&OcrLine]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let max_y = lines.iter().map(|l| l.bottom()).fold(1., f64::max);
    let mut heights: Vec<_> = lines.iter().map(|l| l.height).collect();
    heights.sort_by(f64::total_cmp);
    let median = heights[heights.len() / 2];
    let median = if median > 0. { median } else { 1. };
    let mut best = String::new();
    let mut best_score = f64::NEG_INFINITY;
    for l in lines {
        if l.y > max_y * 0.5 || l.height < median * 1.1 {
            continue;
        }
        let text = l.text.replace(char::is_whitespace, "");
        if !(2..=30).contains(&text.chars().count())
            || re!(r"淘票票|猫眼|取票|订单|票根|二维码|验票|购票|影评|想看|看过|小程序|凭此|检票|入场|副券|影城|影院|戏院|戲院|排|座|¥|￥|\d{4}\s*[年.\-/]").is_match(&text)
            || !re!(r"[\p{Han}A-Za-z]").is_match(&text) { continue; }
        let score = l.height - l.y * 0.02;
        if score > best_score {
            best_score = score;
            best = text;
        }
    }
    best
}
