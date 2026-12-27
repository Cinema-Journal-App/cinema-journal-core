use super::{TicketDraft, TicketField};

fn currency(text: &str) -> &'static str {
    for (symbol, code) in [
        (re!(r"(?i)HK\$|HKD|港币|港幣"), "HKD"),
        (re!(r"(?i)MOP\$?|澳门币|澳門幣"), "MOP"),
        (re!(r"(?i)NT\$|TWD|新台币|新台幣"), "TWD"),
        (re!(r"(?i)US\$|USD|美元"), "USD"),
        (re!(r"(?i)JP[¥￥]|JPY|日元"), "JPY"),
        (re!(r"(?i)€|EUR|欧元"), "EUR"),
        (re!(r"(?i)₩|KRW|韩元"), "KRW"),
    ] {
        if symbol.is_match(text) {
            return code;
        }
    }
    "CNY"
}

pub(super) fn read_price(text: &str, draft: &mut TicketDraft) {
    // 纸票可能同时印有票价、实际支付金额和多笔服务费，按标签区分。
    let joined = re!(r"(\d)\. +(\d{1,2})").replace_all(text, "$1.$2");
    // 主票的小数点褪色时，用副券上重复的金额确认，不能把两笔费用相加。
    let checked = re!(r"(票 *价 *[:：]? *)([0-9]{1,4}) +([0-9]{2}) *元").replace_all(
        &joined,
        |parts: &regex::Captures| {
            let amount = format!("{}.{}元", &parts[2], &parts[3]);
            if joined.contains(&amount) {
                format!("{}{amount}", &parts[1])
            } else {
                "票价 —".to_owned()
            }
        },
    );
    let text = checked.as_ref();
    let default_currency = currency(text);
    let money = re!(
        r"(?i)(?:(HK\$|HKD|港币|港幣|MOP\$?|澳门币|澳門幣|NT\$|TWD|新台币|新台幣|US\$|USD|美元|JP[¥￥]|JPY|日元|€|EUR|欧元|₩|KRW|韩元|[¥￥]|CNY|人民币) *)?([0-9]{1,3}(?:[,，][0-9]{3})+|[0-9]+)(\.[0-9]{1,2})?"
    );
    let mut paid = Vec::new();
    let mut totals = Vec::new();
    let mut fares = Vec::new();
    let mut mixed_fees = false;
    let mut loose = None;
    let mut beside_seat = None;
    for m in money.captures_iter(text) {
        let span = m.get(0).unwrap();
        let after = &text[span.end()..];
        if after.starts_with(|c: char| c.is_ascii_digit() || ".排号座年月日厅:/：-".contains(c))
        {
            continue;
        }
        let before = text[..span.start()]
            .trim_end()
            .trim_end_matches(['Y', 'y', '\\', '|'])
            .trim_end()
            .trim_end_matches([':', '：'])
            .trim_end();
        if re!(r"(?:服务费|服务費|手续费|优惠(?:券|金额)?|立减|抵扣|平台券)$").is_match(before)
        {
            continue;
        }
        let unit = m.get(1).map_or(default_currency, |s| currency(s.as_str()));
        let number = &text[m.get(2).unwrap().start()..span.end()];
        let Ok(value) = number.replace([',', '，'], "").parse::<f64>() else {
            continue;
        };
        let price = (value, unit);
        if re!("(?:实付(?:金额)?|实际支付)$").is_match(before) {
            paid.push(price);
        } else if re!("(?:应付|合计|总价|金额)$").is_match(before) {
            totals.push(price);
        } else if re!(r"(?i)(?:票 *价|price)$").is_match(before) {
            // 副券上中英标签可能错行，服务费与票价混在一起时不猜金额。
            mixed_fees |= re!(r"(?:服务费|手续费)[^\d\n]*$").is_match(before);
            fares.push(price);
        } else if value > 0.
            && (m.get(1).is_some() || after.trim_start_matches(' ').starts_with('元'))
        {
            loose.get_or_insert(price);
        } else if value > 0.
            && re!(r"排 *\d{1,3}[座号]$").is_match(before)
            && re!(r"^\d{1,4}\.\d\d$").is_match(number)
        {
            beside_seat.get_or_insert(price);
        }
    }
    if paid.is_empty() && totals.is_empty() && mixed_fees {
        return;
    }
    let labelled = [paid, totals, fares]
        .into_iter()
        .find(|values| !values.is_empty());
    let uncertain = labelled.is_none();
    let (value, code) = if let Some(values) = labelled {
        if values.iter().any(|v| *v != values[0]) {
            return;
        }
        values[0]
    } else if let Some(price) = loose.or(beside_seat) {
        price
    } else {
        return;
    };
    let limit = if code == "KRW" { 200000. } else { 20000. };
    if value < limit {
        draft.price = Some(value);
        draft.currency = code.into();
        if uncertain {
            draft.uncertain.insert(TicketField::Price);
        }
    }
}
