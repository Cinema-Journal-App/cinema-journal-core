use crate::models::brands::cinema_chain_keyword;
use serde::{Deserialize, Serialize};

/// 原点在左上角，单位为像素。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OcrLine {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}
impl OcrLine {
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }
    pub fn mid_y(&self) -> f64 {
        self.y + self.height / 2.
    }
}

// 以本排第一个文字块的中心为准，防止大字号的副券把相邻几排连在一起。
pub fn rows(lines: &[OcrLine]) -> Vec<Vec<&OcrLine>> {
    let mut sorted: Vec<_> = lines.iter().collect();
    sorted.sort_by(|a, b| a.mid_y().total_cmp(&b.mid_y()));
    let mut rows: Vec<Vec<&OcrLine>> = vec![];
    for line in sorted {
        if let Some(row) = rows.last_mut()
            && line.mid_y() - row[0].mid_y() < row[0].height.min(line.height) / 2.
        {
            row.push(line);
        } else {
            rows.push(vec![line]);
        }
    }
    for row in &mut rows {
        row.sort_by(|a, b| a.x.total_cmp(&b.x));
    }
    rows
}
pub(crate) fn join_rows(rows: &[Vec<&OcrLine>]) -> String {
    rows.iter()
        .map(|row| {
            row.iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}
pub fn full_text(lines: &[OcrLine]) -> String {
    join_rows(&rows(lines))
}

// 转正后二次采样可能误读院线名。只保留原图上已知院线的完整分店名，行框仍取转正后的坐标。
pub(crate) fn keep_venue(original: &[String], aligned: &mut [OcrLine]) {
    let Some(venue) = original.iter().find(|s| {
        re!(r"(?i)(?:店[）)]?| CINEMAS?)$").is_match(s) && cinema_chain_keyword(s).is_some()
    }) else {
        return;
    };
    let english = original
        .iter()
        .any(|s| re!(r"(?i)\bHouse *[:：]").is_match(s))
        && original
            .iter()
            .any(|s| re!(r"(?i)\bSeat *[:：]").is_match(s));
    if let Some(line) = aligned.iter_mut().find(|l| {
        l.text.chars().count() == venue.chars().count()
            && l.text
                .chars()
                .zip(venue.chars())
                .filter(|(a, b)| a != b)
                .count()
                == 1
    }) && (english || cinema_chain_keyword(&line.text).is_none())
    {
        line.text.clone_from(venue);
    }
}
