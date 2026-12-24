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
}

pub fn rows(lines: &[OcrLine]) -> Vec<Vec<&OcrLine>> {
    let mut sorted: Vec<_> = lines.iter().collect();
    sorted.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut rows: Vec<Vec<&OcrLine>> = vec![];
    let (mut top, mut bottom) = (0_f64, 0_f64);
    for line in sorted {
        let overlap = bottom.min(line.bottom()) - top.max(line.y);
        if let Some(row) = rows.last_mut()
            && overlap > (bottom - top).min(line.height) / 2.
        {
            row.push(line);
            bottom = bottom.max(line.bottom());
        } else {
            rows.push(vec![line]);
            top = line.y;
            bottom = line.bottom();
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
