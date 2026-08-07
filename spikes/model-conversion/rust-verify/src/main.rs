//! Task 7A 关键模型 ONNX 化验证（Rust ort 路线）。
//!
//! 用法：
//!   cargo run --release -- --models-dir ../../models --fixtures ../fixtures --report ../verify-report.json
//!   --only manga|korean|lama  只跑某一路
//!
//! 单路失败不阻塞其他路：错误汇总进报告的 errors 字段。

mod korean;
mod lama;
mod manga;
mod util;

use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::Serialize;

#[derive(Serialize)]
struct Report {
    manga: Option<util::OcrModelReport>,
    korean: Option<util::OcrModelReport>,
    lama: Option<lama::LamaReport>,
    errors: Vec<String>,
}

fn main() -> Result<()> {
    let mut models_dir: Option<PathBuf> = None;
    let mut fixtures_dir: Option<PathBuf> = None;
    let mut report_path: Option<PathBuf> = None;
    let mut only: Option<String> = None;
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--models-dir" => {
                models_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--fixtures" => {
                fixtures_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--report" => {
                report_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--only" => {
                only = Some(args[i + 1].clone());
                i += 2;
            }
            other => anyhow::bail!("未知参数: {other}"),
        }
    }
    let models_dir = models_dir.context("需要 --models-dir")?;
    let fixtures_dir = fixtures_dir.context("需要 --fixtures")?;

    let truth: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(fixtures_dir.join("ground_truth.json"))?,
    )?;
    let truth_of = |name: &str| -> String {
        truth[name].as_str().unwrap_or_default().to_string()
    };
    let run_all = only.is_none();

    let mut report = Report { manga: None, korean: None, lama: None, errors: Vec::new() };

    if run_all || only.as_deref() == Some("manga") {
        let cases = vec![(
            fixtures_dir.join("ja-bubble1.png").display().to_string(),
            truth_of("ja-bubble1.png"),
        )];
        match manga::run(&models_dir.join("manga-ocr"), &cases) {
            Ok(r) => {
                eprintln!(
                    "[manga] load={:.0}ms; exact={}; acc={:.3}; infer={:.0}ms; text={}",
                    r.load_ms,
                    r.entries[0].exact,
                    r.entries[0].char_acc,
                    r.entries[0].infer_ms,
                    r.entries[0].text
                );
                report.manga = Some(r);
            }
            Err(e) => {
                eprintln!("[manga] 失败: {e:#}");
                report.errors.push(format!("manga: {e:#}"));
            }
        }
    }

    if run_all || only.as_deref() == Some("korean") {
        let cases: Vec<(String, String)> = (1..=4)
            .map(|n| {
                let name = format!("ko-line-{n}.png");
                (
                    fixtures_dir.join(&name).display().to_string(),
                    truth_of(&name),
                )
            })
            .collect();
        match korean::run(&models_dir.join("korean-rec"), &cases) {
            Ok(r) => {
                for e in &r.entries {
                    eprintln!(
                        "[korean] {} exact={} acc={:.3} infer={:.0}ms text={}",
                        e.fixture, e.exact, e.char_acc, e.infer_ms, e.text
                    );
                }
                report.korean = Some(r);
            }
            Err(e) => {
                eprintln!("[korean] 失败: {e:#}");
                report.errors.push(format!("korean: {e:#}"));
            }
        }
    }

    if run_all || only.as_deref() == Some("lama") {
        match lama::run(&models_dir.join("lama"), &fixtures_dir) {
            Ok(r) => {
                eprintln!(
                    "[lama] load={:.0}ms infer={:.0}ms MAE inpaint={:.2} vs input={:.2}",
                    r.load_ms, r.infer_ms, r.mae_inpaint_vs_clean, r.mae_input_vs_clean
                );
                report.lama = Some(r);
            }
            Err(e) => {
                eprintln!("[lama] 失败: {e:#}");
                report.errors.push(format!("lama: {e:#}"));
            }
        }
    }

    let json = serde_json::to_string_pretty(&report)?;
    if let Some(path) = report_path {
        std::fs::write(&path, &json)?;
        eprintln!("报告已写入 {}", path.display());
    } else {
        println!("{json}");
    }
    Ok(())
}
