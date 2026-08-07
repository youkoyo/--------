//! 分割/竖排判定阶段。
//! MVP 用投影剖面启发式：竖排判定（列带 vs 行带）+ 横排文本分行
//! （PP-OCR 系是单行识别器，文本块必须逐行喂入；manga-ocr 吃整块）。
//! 逐像素掩码在 Task 9 消字接入时扩展（气泡内阈值分割）。

use image::DynamicImage;

use super::{EngineError, TextRegion};

/// 投影剖面启发式分割器。
pub struct HeuristicSegmenter;

impl super::Segmenter for HeuristicSegmenter {
    fn analyze(&self, crop: &DynamicImage) -> Result<TextRegion, EngineError> {
        let gray = crop.to_luma8();
        let (w, h) = gray.dimensions();
        if w == 0 || h == 0 {
            return Ok(TextRegion {
                vertical: false,
                lines: vec![],
            });
        }
        let dark = |x: u32, y: u32| gray.get_pixel(x, y)[0] < 100;

        let col_bands = projection_bands(w, |x| (0..h).filter(|&y| dark(x, y)).count());
        let row_bands = projection_bands(h, |y| (0..w).filter(|&x| dark(x, y)).count());
        // 竖排判定：长宽比为主（竖排块必然高大于宽，单行/单列裁剪也成立），
        // 近方形时退回投影剖面（多列竖排在 X 方向产生更多带）
        let aspect = h as f32 / w as f32;
        let vertical = if aspect > 1.2 {
            true
        } else if aspect < 0.8 {
            false
        } else {
            col_bands > row_bands
        };

        // 仅横排需要分行（竖排交 manga-ocr 整块处理）
        let lines = if vertical {
            vec![]
        } else {
            projection_ranges(h, |y| (0..w).filter(|&x| dark(x, y)).count())
                .into_iter()
                .map(|(y0, y1)| [0.0, y0 as f32, w as f32, y1 as f32])
                .collect()
        };
        Ok(TextRegion { vertical, lines })
    }
}

/// 投影剖面中的"带"数量：投影值超过阈值（最大值的 5%）的连续区段数。
fn projection_bands(len: u32, project: impl Fn(u32) -> usize) -> usize {
    projection_ranges(len, project).len()
}

/// 投影剖面中的连续区段范围列表（首尾各扩 1px 余量）。
fn projection_ranges(len: u32, project: impl Fn(u32) -> usize) -> Vec<(u32, u32)> {
    let values: Vec<usize> = (0..len).map(&project).collect();
    let max = values.iter().copied().max().unwrap_or(0);
    if max == 0 {
        return vec![];
    }
    let threshold = (max as f32 * 0.05).max(1.0) as usize;
    let mut ranges = vec![];
    let mut start: Option<u32> = None;
    for (i, v) in values.iter().enumerate() {
        if *v >= threshold && start.is_none() {
            start = Some(i as u32);
        } else if *v < threshold {
            if let Some(s) = start.take() {
                ranges.push((s.saturating_sub(1), (i as u32 + 1).min(len)));
            }
        }
    }
    if let Some(s) = start.take() {
        ranges.push((s.saturating_sub(1), len));
    }
    ranges
}
