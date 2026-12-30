use super::ticket_price::read_price;
use super::{
    OcrLine, TicketDraft, TicketField,
    ocr_layout::{join_rows, rows},
};
use crate::models::brands::{cinema_chain, cinema_chain_keyword};
use chrono::{Datelike, Days, NaiveDate};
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

fn normalized_text(text: &str) -> String {
    let normalized = text.replace('(', "（").replace(')', "）");
    let text = re!(r"[ \t]+").replace_all(&normalized, " ");
    // 热敏纸和小字号中「杜」易读成「社」。只校正放映技术名称。
    let text = re!("杜?社比(影院|视界|全景声)").replace_all(&text, "杜比$1");
    re!(r"(?i)\bHouse *(\d{1,2})\b")
        .replace_all(&text, "House $1")
        .into_owned()
}

fn parse_ordered(
    text: &str,
    lines: Vec<&OcrLine>,
    regions: &[String],
    today: NaiveDate,
) -> TicketDraft {
    let normalized = normalized_text(text);
    let text = normalized.as_str();
    let mut d = TicketDraft::default();
    if let Some((date, uncertain)) = screening(text, &lines, Some(today)) {
        d.date = date;
        if uncertain {
            d.uncertain.insert(TicketField::Date);
        }
    }
    d.seat = read_seats(text);
    read_price(text, &mut d);
    if lines.is_empty() {
        read_cinema(text.lines(), &mut d);
    } else {
        read_cinema(lines.iter().map(|l| l.text.as_str()), &mut d);
    }
    d.hall = hall_name(text).to_owned();
    // 招牌写着 IMAX 影城，不代表这一场就是 IMAX。
    let screening = re!(r"(?i)IMAX *(?:影城|电影院|影院)").replace_all(text, "");
    let dimension = if re!(r"(?i)(?:^|[^0-9])3d(?:$|[^a-z0-9])").is_match(&screening) {
        "3D"
    } else {
        "2D"
    };
    (d.format, d.special) = format_and_special(&screening, dimension);
    if d.format == "2D" && !re!(r"(?i)(?:^|[^0-9])2d(?:$|[^a-z0-9])").is_match(&screening) {
        d.uncertain.insert(TicketField::Format);
    }
    let notes = [
        "点映",
        "路演",
        "观影团",
        "国语",
        "粤语",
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

fn read_seats(text: &str) -> String {
    let mut seats = Vec::new();
    for m in re!(r"([0-9]{1,2}|[A-Za-z]) *排 *([0-9]{1,3}) *[座号]").captures_iter(text) {
        if text[..m.get(0).unwrap().start()].ends_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let seat = format!("{}排{}座", m[1].to_ascii_uppercase(), &m[2]);
        if !seats.contains(&seat) {
            seats.push(seat);
        }
    }
    if seats.is_empty() {
        for m in re!(r"(?i)(?:座位|座号|Seats?) *[:：]?\s*([A-Z]-?\d{1,2}(?: +[A-Z]-?\d{1,2})*)")
            .captures_iter(text)
        {
            for part in m[1].split_whitespace() {
                let code = part.to_ascii_uppercase().replace('-', "");
                if !seats.contains(&code) {
                    seats.push(code);
                }
            }
        }
    }
    seats.join(" ")
}

// 转正时可能漏掉一整行，原图只补足独立读出的场次信息。
pub(crate) fn fill_from_original(draft: &mut TicketDraft, original: &[String], today: NaiveDate) {
    let text = normalized_text(&original.join("\n"));
    if draft.seat.is_empty() {
        draft.seat = read_seats(&text);
    }
    if draft.hall.is_empty() {
        draft.hall = hall_name(&text).to_owned();
    }
    if draft.date.is_empty()
        && let Some((date, uncertain)) = screening(&text, &[], Some(today))
    {
        draft.date = date;
        if uncertain {
            draft.uncertain.insert(TicketField::Date);
        }
    }
}

fn read_cinema<'a>(blocks: impl Iterator<Item = &'a str>, draft: &mut TicketDraft) {
    let mut english = String::new();
    let mut branch = String::new();
    for block in blocks {
        let line =
            re!(r"^(?:影院名称|电影院|影院|影城|地址)(?: *[:：] *| +)").replace(block.trim(), "");
        if re!(r"(?i)^[A-Z][A-Z0-9 .&'-]+ CINEMAS?(?: [\p{Han}A-Z0-9 ]+)?$").is_match(&line) {
            if line.chars().count() > english.chars().count() {
                english = line.into_owned();
            }
            continue;
        }
        let t = line
            .replace('(', "（")
            .replace([')', '》'], "）")
            .replace(char::is_whitespace, "");
        let t = t
            .strip_prefix(|c: char| c.is_ascii_alphanumeric())
            .filter(|s| cinema_chain_keyword(s).is_some_and(|k| s.starts_with(k)))
            .unwrap_or(&t);
        if re!(r"^(?:影厅|片名|影片|特效厅|\d*号?(?:杜比|杜?社比|球幕|飞行)影院)").is_match(t)
        {
            continue;
        }
        if let Some(name) = re!(r"^[\p{Han}A-Za-z0-9·&+]{1,30}?(?:影城|电影院|影院|戏院|戲院|电影城|電影城|电影中心|電影中心|电影资料馆)(?:（[^）]{1,25}）|[-·]?[\p{Han}A-Za-z0-9]{2,24}店)?").find(t)
            && !re!(r"\d+月\d+日|(?:\d+|[a-zA-Z])排\d+[座号]|(?:杜比|社比|球幕|飞行)影院$").is_match(name.as_str())
            && name.as_str().chars().count() > draft.cinema.chars().count()
        {
            draft.cinema = name.as_str().to_owned();
        } else if let Some(store) = re!(r"（[^）]{1,24}店）$").find(t)
            && cinema_chain_keyword(t).is_some() {
            branch = cinema_chain(t) + store.as_str();
        }
    }
    if draft.cinema.is_empty() {
        if !branch.is_empty() {
            draft.cinema = branch;
            draft.uncertain.insert(TicketField::Cinema);
        } else {
            draft.cinema = english;
        }
    }
}

fn hall_name(text: &str) -> &str {
    // 横版标签后跟厅名，竖版的「影厅 座位」下方才是值；主票和副券可能各印一次。
    let name = re!(
        r"(?i)(?:(?:\d{1,2} *号 *)?(?:CINITY *LED|IMAX *激光|激光 *IMAX|[A-Za-z0-9\p{Han}+·]{1,14}?) *厅|House *\d{1,2}|(?:\d{1,2}号)?(?:杜比|球幕|飞行)影院)"
    );
    let noise = re!(r"影城|电影城|电影中心|戏院|戲院|服务费|检票|候场|大厅|^(?:影|放映|特效) *厅$");
    for label in
        re!(r"(?:影 *厅(?:名称)?|放映厅|厅号) *[:：]? *(?:座位 *)?(?:\n *)?").find_iter(text)
    {
        let following = &text[label.end()..];
        if text[..label.start()].ends_with(|c: char| c == '号' || c.is_ascii_digit())
            || following.starts_with("服务")
        {
            continue;
        }
        if let Some(hall) = name.find(following)
            && hall.start() == 0
            && !noise.is_match(hall.as_str())
        {
            return hall.as_str();
        }
    }
    let mut fallback = "";
    for m in name.find_iter(text) {
        let hall = m.as_str();
        if noise.is_match(hall) || matches!(hall, "杜比影院" | "球幕影院" | "飞行影院")
        {
            continue;
        }
        if re!(r"(?i)^(?:\d{1,2} *(?:号|厅)|House)").is_match(hall) {
            return hall;
        }
        if fallback.is_empty() {
            fallback = hall;
        }
    }
    fallback
}

pub fn screening_date(text: &str) -> Option<String> {
    screening(text, &[], None).map(|(date, _)| date)
}

fn screening(text: &str, lines: &[&OcrLine], today: Option<NaiveDate>) -> Option<(String, bool)> {
    // 八位数也可能是取票码。只读紧跟放映日期标签、或在它正下方的数字。
    if let Some(h) = lines
        .iter()
        .find(|l| re!(r"^(?:放映|观影|场次)日期 *[:：]?$").is_match(&l.text))
    {
        let x = h.x + h.width / 2.;
        if let Some(l) = lines.iter().find(|l| {
            l.mid_y() > h.mid_y()
                && l.y - h.bottom() < h.height
                && l.x <= x
                && x <= l.x + l.width
                && re!(r"^20[0-9]{6}$").is_match(&l.text)
        }) && let Ok(date) = NaiveDate::parse_from_str(&l.text, "%Y%m%d")
        {
            return Some((date.format("%Y.%m.%d").to_string(), false));
        }
    }
    let source =
        re!(r"(?:放映|观影|场次)日期 *[:：]?\s*(20[0-9]{2})([0-9]{2})([0-9]{2})([^0-9]|$)")
            .replace_all(text, "放映日期 $1.$2.$3$4");
    let source = re!(r"(?i)\bDate *[:：]? *(\d{1,2})/(\d{1,2})/(20\d\d)")
        .replace_all(&source, "Date $3.$2.$1");
    let mut first = None;
    let mut timed = None;
    for m in
        re!(r"(20\d{2})\s*[年.\-/]\s*(\d{1,2})\s*[月.\-/]\s*(\d{1,2})|(\d{1,2}) *月 *(\d{1,2}) *日")
            .captures_iter(&source)
    {
        let span = m.get(0).unwrap();
        let before = &source[..span.start()];
        if re!(r"(?:售票|下单|购买|购票|支付|订单|付款|有效期)(?:时间|日期|至)?\s*[:：]?\s*$")
            .is_match(before)
        {
            continue;
        }
        let candidate = if let Some(year) = m.get(1) {
            let day = m[3].parse().unwrap_or_default();
            let Some(date) = NaiveDate::from_ymd_opt(
                year.as_str().parse().unwrap_or_default(),
                m[2].parse().unwrap_or_default(),
                day,
            ) else {
                continue;
            };
            (
                date.format("%Y.%m.%d").to_string(),
                before.ends_with("Date ") && day <= 12,
            )
        } else {
            let Some(date) =
                today.and_then(|day| infer_year(m[4].parse().ok()?, m[5].parse().ok()?, day))
            else {
                continue;
            };
            (date, true)
        };
        if re!(r"(?:放映|观影|场次|开场)(?:时间|日期)?\s*[:：]?\s*$").is_match(before)
        {
            return Some(candidate);
        }
        if timed.is_none()
            && re!(r"^日? *(?:周[一二三四五六日天]|星期|\d{1,2}[:：]\d{2})")
                .is_match(&source[span.end()..])
        {
            timed = Some(candidate.clone());
        }
        first.get_or_insert(candidate);
    }
    timed.or(first)
}

pub fn infer_year(month: u32, day: u32, today: NaiveDate) -> Option<String> {
    // 以预售截止日推算年份，12 月也能识别次年 1 月的场次。
    let cutoff = today.checked_add_days(Days::new(62))?;
    [cutoff.year(), cutoff.year() - 1]
        .into_iter()
        .filter_map(|year| NaiveDate::from_ymd_opt(year, month, day))
        .find(|date| *date <= cutoff)
        .map(|date| date.format("%Y.%m.%d").to_string())
}

pub fn format_and_special(text: &str, dimension: &str) -> (String, Option<String>) {
    let lower = text.to_lowercase();
    let has = |s: &str| lower.contains(s);
    let pair = |format: String, special: &str| (format, Some(special.to_owned()));
    let dim = |name: &str| format!("{name} {dimension}");
    if has("杜比影院") || has("杜比视界") {
        return pair(
            dim("杜比视界"),
            if has("杜比影院") {
                "杜比影院"
            } else {
                "杜比视界·全景声厅"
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
        if let Some(m) = re!(r"imax *(xenon|cola|xt|gt)(?:[^a-z0-9]|$)").captures(&lower) {
            let kind = if &m[1] == "xenon" {
                "Xenon".into()
            } else {
                m[1].to_ascii_uppercase()
            };
            return (dim("IMAX"), Some(format!("IMAX {kind}")));
        }
        if re!(r"imax(?:厅)? *[（(]?(?:激数?光|laser)|(?:激光|laser) *imax").is_match(&lower)
        {
            return pair(dim("IMAX"), "IMAX 激光");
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
    let mut follows_label = false;
    let mut annotated = None;
    let mut best = String::new();
    let mut best_score = f64::NEG_INFINITY;
    for l in lines {
        let raw = l.text.trim().trim_start_matches(['|', '丨']).trim_start();
        let value =
            re!(r"(?i)^(?:(?:片名|影片名称|电影名称) *[:：]? *|Movie *[:：] *)").replace(raw, "");
        let labelled = raw != value || follows_label;
        follows_label = value.is_empty();
        let title =
            re!(r"(?i)^(?:杜比视界|社比视界|IMAX|CINITY)? *[23]D *[-—] *").replace(&value, "");
        let title = re!(
            r"(?i) *[（(] *(?:国语|粤语|英语|原声|配音|[23]D|数字|IMAX|杜比|社比|CINITY|4DX|中国巨幕|[.。…]+$).*"
        )
        .replace(&title, "");
        let t = title.trim();
        let len = t.chars().count();
        if labelled
            && (1..=60).contains(&len)
            && !re!(r"(?i)^(?:日期|影院|影厅|座位|时间|House:|Seat:)").is_match(t)
        {
            return t.to_owned();
        }
        if !(2..=30).contains(&len)
            || re!(r"淘票票|猫眼|取票|订单|票根|二维码|验票|购票|影评|想看|看过|小程序|凭此|检票|入场|副券|售票|票价|服务费|爆米花|旗舰店|团体票|饰 ").is_match(t)
            || re!(r"(?i)^(?:国语|粤语|英语|原声|配音|普通话|[23]D)(?:\s|[）)]|$)").is_match(t)
            || re!(r"(?i)影城|影院|电影城|电影中心|戏院|戲院|厅|排|座|¥|￥|\d{4}\s*[年.\-/]|CINEMAS?$|^(?:IMAX|CINITY|House|Seat|Date|Time)\b").is_match(t)
            || !re!(r"[\p{Han}A-Za-z]").is_match(t)
        { continue; }
        if t != value && annotated.is_none() {
            annotated = Some(t.to_owned());
        }
        if l.y > max_y * 0.5 || l.height < median * 1.1 {
            continue;
        }
        let score = l.height - l.y * 0.02;
        if score > best_score {
            best_score = score;
            best = t.to_owned();
        }
    }
    annotated.unwrap_or(best)
}
