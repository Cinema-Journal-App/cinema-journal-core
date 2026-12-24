pub fn format_category(format: &str, special: Option<&str>) -> &'static str {
    let hall = special.unwrap_or_default();
    let either = |s: &str| format.contains(s) || hall.contains(s);
    if either("杜比影院") || either("杜比视界") {
        return "杜比视界";
    }
    if either("CINITY") {
        return "CINITY";
    }
    let lower = format!("{}\n{}", format.to_lowercase(), hall.to_lowercase());
    let any = |words: &[&str]| words.iter().any(|&s| lower.contains(s));
    if either("IMAX") {
        if any(&["胶片", "70mm", "15/70", "film"]) {
            return "IMAX 胶片";
        }
        if any(&["球幕", "dome", "omnimax"]) {
            return "IMAX 球幕";
        }
        if ["激光", "COLA", "CoLa", "XT", "GT"]
            .iter()
            .any(|s| hall.contains(s))
            || any(&["laser", "激光"])
        {
            return "IMAX 激光";
        }
        return "IMAX 氙灯";
    }
    for (keywords, category) in [
        (&["中国巨幕", "cgs"][..], "中国巨幕"),
        (&["mx4d"], "MX4D"),
        (&["4dx"], "4DX"),
        (&["screenx"], "ScreenX"),
        (&["luxe"], "LUXE 巨幕"),
        (&["onyx"], "Onyx LED"),
        (&["球幕", "天象", "dome", "planetarium"], "球幕"),
        (
            &["飞行影院", "flying", "环幕", "弧幕", "穹幕"],
            "环幕 / 飞行",
        ),
        (&["动感", "4d"], "4D 动感"),
        (&["70mm", "35mm", "16mm", "胶片", "film"], "胶片"),
    ] {
        if any(keywords) {
            return category;
        }
    }
    if format.contains("3D") {
        "普通 3D"
    } else if format.contains("2D") {
        "普通 2D"
    } else {
        "其他"
    }
}

pub fn format_brand_color(category: &str) -> u32 {
    match category {
        "IMAX 氙灯" => 0x2F80ED,
        "IMAX 激光" => 0x56CCF2,
        "IMAX 胶片" => 0xF59E0B,
        "IMAX 球幕" | "球幕" => 0x06B6D4,
        "杜比视界" => 0x8B5CF6,
        "CINITY" => 0xDC2626,
        "中国巨幕" => 0xEA580C,
        "LUXE 巨幕" => 0xEAB308,
        "Onyx LED" => 0x14B8A6,
        "4DX" => 0xFB7185,
        "MX4D" => 0x4ADE80,
        "ScreenX" => 0x38BDF8,
        "环幕 / 飞行" => 0x0EA5E9,
        "4D 动感" => 0xF472B6,
        "胶片" => 0xD97706,
        "普通 2D" => 0x78716C,
        "普通 3D" => 0xA8A29E,
        "其他" => 0x57534E,
        _ => 0x94A3B8,
    }
}

/// 票根印刷编号和 Web 分享卡使用相同的 UTF-16 码元。
pub fn ticket_number(id: &str) -> u32 {
    id.encode_utf16().fold(2_166_136_261u32, |h, c| {
        (h ^ u32::from(c)).wrapping_mul(16_777_619)
    }) % 100_000_000
}
