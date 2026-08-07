//! 阅读顺序：行带聚类 + 语言方向排序。
//! 日漫（ja）：行内从右到左，行带从上到下；韩漫/美漫（ko/en）：行内从左到右。

use super::OcrBox;

/// 行带判定阈值：两框 y 中心距小于较小框高度的一半时视为同一行带。
pub fn order_boxes(boxes: &[OcrBox], language: &str) -> Vec<String> {
    let rtl = language == "ja";
    let mut indexed: Vec<(usize, &OcrBox)> = boxes.iter().enumerate().collect();
    // 先按 y 中心排序，再聚类成行带
    indexed.sort_by(|a, b| center_y(a.1).partial_cmp(&center_y(b.1)).unwrap());
    let mut bands: Vec<Vec<(usize, &OcrBox)>> = Vec::new();
    for item in indexed {
        let y = center_y(item.1);
        let h = height(item.1);
        if let Some(last) = bands.last_mut() {
            let band_y = center_y(last[0].1);
            if (y - band_y).abs() <= h * 0.5 {
                last.push(item);
                continue;
            }
        }
        bands.push(vec![item]);
    }
    let mut order: Vec<String> = Vec::with_capacity(boxes.len());
    for mut band in bands {
        band.sort_by(|a, b| {
            let xa = (a.1.polygon[0][0] + a.1.polygon[1][0]) * 0.5;
            let xb = (b.1.polygon[0][0] + b.1.polygon[1][0]) * 0.5;
            if rtl {
                xb.partial_cmp(&xa).unwrap()
            } else {
                xa.partial_cmp(&xb).unwrap()
            }
        });
        // 稳定输出：按原始索引顺序的 id 依次放出
        order.extend(band.into_iter().map(|(_, b)| b.id.clone()));
    }
    order
}

fn center_y(b: &OcrBox) -> f32 {
    (b.polygon[0][1] + b.polygon[2][1]) * 0.5
}

fn height(b: &OcrBox) -> f32 {
    (b.polygon[2][1] - b.polygon[0][1]).abs().max(1.0)
}
