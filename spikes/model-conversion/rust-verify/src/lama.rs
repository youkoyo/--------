//! LAMA 消字（Carve/LaMa-ONNX lama_fp32.onnx）Rust ort 验证。
//!
//! 模型接口（README）：固定输入 512×512，opset 17
//!   image [1,3,512,512] f32 0..1；mask [1,1,512,512] f32（1=待修复）
//!   输出 [1,3,512,512] f32 0..1
//!
//! 质量判据：掩码区域内输出与基准确（无文字原背景）的 MAE，
//! 并与"消字前"（带文字输入）的 MAE 对比，验证纹理恢复能力。

use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result};
use image::{DynamicImage, GenericImageView, RgbImage};
use ndarray::Array4;
use serde::Serialize;

const SIZE: usize = 512;

#[derive(Serialize)]
pub struct LamaReport {
    pub model: String,
    pub file: String,
    pub load_ms: f64,
    pub infer_ms: f64,
    /// 掩码区域内：输出 vs 基准确的平均绝对误差（0–255）
    pub mae_inpaint_vs_clean: f64,
    /// 掩码区域内：消字前输入 vs 基准确的 MAE（基线，越大说明文字遮挡越重）
    pub mae_input_vs_clean: f64,
    pub output_png: String,
}

fn to_tensor(img: &RgbImage) -> Array4<f32> {
    let mut t = Array4::<f32>::zeros((1, 3, SIZE, SIZE));
    for y in 0..SIZE as u32 {
        for x in 0..SIZE as u32 {
            let p = img.get_pixel(x, y);
            for c in 0..3 {
                t[[0, c, y as usize, x as usize]] = p[c] as f32 / 255.0;
            }
        }
    }
    t
}

fn mae_in_mask(a: &RgbImage, b: &RgbImage, mask: &[bool]) -> f64 {
    let mut sum = 0f64;
    let mut cnt = 0usize;
    for y in 0..SIZE as u32 {
        for x in 0..SIZE as u32 {
            let i = (y as usize) * SIZE + x as usize;
            if mask[i] {
                let (pa, pb) = (a.get_pixel(x, y), b.get_pixel(x, y));
                for c in 0..3 {
                    sum += (pa[c] as f64 - pb[c] as f64).abs();
                }
                cnt += 3;
            }
        }
    }
    if cnt == 0 {
        return 0.0;
    }
    sum / cnt as f64
}

pub fn run(models_dir: &Path, fixtures_dir: &Path) -> Result<LamaReport> {
    let model_path = models_dir.join("lama_fp32.onnx");
    let load_start = Instant::now();
    let mut session = ort::session::Session::builder()?
        .commit_from_file(&model_path)
        .context("加载 lama_fp32.onnx")?;
    let load_ms = load_start.elapsed().as_secs_f64() * 1000.0;

    let input_names: Vec<String> = session.inputs().iter().map(|i| i.name().to_string()).collect();
    eprintln!("[lama] inputs: {input_names:?}");
    let find = |kw: &str| -> Result<String> {
        input_names
            .iter()
            .find(|n| n.to_lowercase().contains(kw))
            .cloned()
            .with_context(|| format!("LAMA 输入中找不到含 {kw} 的项: {input_names:?}"))
    };
    let image_name = find("image")?;
    let mask_name = find("mask")?;

    let open512 = |name: &str| -> Result<RgbImage> {
        let img = image::open(fixtures_dir.join(name)).with_context(|| format!("打开 {name}"))?;
        Ok(match img {
            DynamicImage::ImageRgb8(rgb) => rgb,
            other => {
                let (w, h) = other.dimensions();
                anyhow::ensure!(w == SIZE as u32 && h == SIZE as u32, "{name} 尺寸应为 {SIZE}x{SIZE}");
                other.to_rgb8()
            }
        })
    };
    let input_img = open512("lama_input.png")?;
    let clean_img = open512("lama_clean.png")?;
    let mask_img = image::open(fixtures_dir.join("lama_mask.png"))?.to_luma8();

    let mut mask_tensor = Array4::<f32>::zeros((1, 1, SIZE, SIZE));
    let mut mask_bool = vec![false; SIZE * SIZE];
    for y in 0..SIZE as u32 {
        for x in 0..SIZE as u32 {
            let on = mask_img.get_pixel(x, y)[0] > 127;
            mask_tensor[[0, 0, y as usize, x as usize]] = if on { 1.0 } else { 0.0 };
            mask_bool[y as usize * SIZE + x as usize] = on;
        }
    }

    let image_tensor = to_tensor(&input_img);
    let infer_start = Instant::now();
    let outputs = session.run(ort::inputs![
        image_name => ort::value::TensorRef::from_array_view(image_tensor.view())?,
        mask_name => ort::value::TensorRef::from_array_view(mask_tensor.view())?
    ])?;
    let (shape, data) = outputs[0].try_extract_tensor::<f32>()?;
    anyhow::ensure!(
        shape.len() == 4 && shape[1] == 3,
        "LAMA 输出形状异常: {shape:?}"
    );
    let infer_ms = infer_start.elapsed().as_secs_f64() * 1000.0;

    let mut out_img = RgbImage::new(SIZE as u32, SIZE as u32);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let px: Vec<u8> = (0..3)
                .map(|c| {
                    (data[c * SIZE * SIZE + y * SIZE + x].clamp(0.0, 1.0) * 255.0).round() as u8
                })
                .collect();
            out_img.put_pixel(x as u32, y as u32, image::Rgb([px[0], px[1], px[2]]));
        }
    }
    let out_path = fixtures_dir.join("lama_output.png");
    out_img.save(&out_path)?;

    Ok(LamaReport {
        model: "LaMa big-lama fp32 (Carve/LaMa-ONNX)".into(),
        file: "lama_fp32.onnx".into(),
        load_ms,
        infer_ms,
        mae_inpaint_vs_clean: mae_in_mask(&out_img, &clean_img, &mask_bool),
        mae_input_vs_clean: mae_in_mask(&input_img, &clean_img, &mask_bool),
        output_png: out_path.display().to_string(),
    })
}
