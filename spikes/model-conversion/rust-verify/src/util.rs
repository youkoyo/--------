//! 公共工具：计时、编辑距离、字符准确率、报告结构。

use serde::Serialize;

#[derive(Serialize)]
pub struct OcrEntry {
    pub fixture: String,
    pub truth: String,
    pub text: String,
    pub exact: bool,
    pub char_acc: f64,
    pub steps: usize,
    pub infer_ms: f64,
}

#[derive(Serialize)]
pub struct OcrModelReport {
    pub model: String,
    pub files: Vec<String>,
    pub load_ms: f64,
    pub entries: Vec<OcrEntry>,
}

/// 字符级 Levenshtein 距离（按 char 计，CJK 友好）。
pub fn levenshtein(a: &str, b: &str) -> usize {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let (n, m) = (ac.len(), bc.len());
    if n == 0 {
        return m;
    }
    if m == 0 {
        return n;
    }
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut cur = vec![0usize; m + 1];
    for i in 1..=n {
        cur[0] = i;
        for j in 1..=m {
            let cost = if ac[i - 1] == bc[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[m]
}

/// 字符准确率 = 1 - 编辑距离 / max(len)（下限 0）。
pub fn char_accuracy(truth: &str, hyp: &str) -> f64 {
    let n = truth.chars().count().max(hyp.chars().count());
    if n == 0 {
        return 1.0;
    }
    let d = levenshtein(truth, hyp);
    (1.0 - d as f64 / n as f64).max(0.0)
}
