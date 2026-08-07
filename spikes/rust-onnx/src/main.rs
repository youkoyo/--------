//! Task 0 spike — Route B: in-process Rust + ONNX Runtime detection.
//!
//! Runs the RT-DETR v2 comic text/bubble detector
//! (ogkalu/comic-text-and-bubble-detector, ONNX export) over a fixture page
//! and prints one JSON object with detections and timing.
//!
//! Model interface (verified via spikes/inspect_model.py):
//!   inputs:  images [1,3,640,640] f32 (ImageNet-normalized, plain resize),
//!            orig_target_sizes [1,2] i64
//!   outputs: labels [1,Q] i64, boxes [1,Q,4] f32 (xyxy, original page scale),
//!            scores [1,Q] f32
//! Classes: 0=bubble, 1=text_bubble, 2=text_free. No NMS needed (DETR).
//!
//! Usage:
//!   cargo run --release -- --model ../models/detector.onnx --page ../fixtures/pages/ja-vertical.png

use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result};
use image::imageops::FilterType;
use image::GenericImageView;
use ndarray::Array4;
use serde::Serialize;

#[derive(Serialize)]
struct Detection {
    id: String,
    kind: String, // "bubble" | "text_bubble" | "text_free"
    confidence: f32,
    rect: [f32; 4], // x0, y0, x1, y1 in original page coordinates
}

#[derive(Serialize)]
struct Report {
    page: String,
    model: String,
    load_ms: f64,
    infer_ms: f64,
    detections: Vec<Detection>,
}

const INPUT: usize = 640; // training size per model card ("resized, not cropped")
const CONF_THRESHOLD: f32 = 0.35;
// HF RTDetrImageProcessor normalization
const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const STD: [f32; 3] = [0.229, 0.224, 0.225];

fn class_name(label: i64) -> String {
    match label {
        0 => "bubble",
        1 => "text_bubble",
        2 => "text_free",
        other => return format!("class-{other}"),
    }
    .into()
}

/// Plain resize to 640x640 + ImageNet normalization (RT-DETR does not letterbox).
fn preprocess(img: &image::DynamicImage) -> Array4<f32> {
    let resized = img.resize_exact(INPUT as u32, INPUT as u32, FilterType::Triangle);
    let mut tensor = Array4::<f32>::zeros((1, 3, INPUT, INPUT));
    for y in 0..INPUT as u32 {
        for x in 0..INPUT as u32 {
            let p = resized.get_pixel(x, y);
            for c in 0..3 {
                tensor[[0, c, y as usize, x as usize]] =
                    (p[c] as f32 / 255.0 - MEAN[c]) / STD[c];
            }
        }
    }
    tensor
}

fn main() -> Result<()> {
    let mut model: Option<PathBuf> = None;
    let mut page: Option<PathBuf> = None;
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--model" => {
                model = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--page" => {
                page = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            other => anyhow::bail!("unknown arg: {other}"),
        }
    }
    let model = model.context("--model <detector.onnx> required")?;
    let page = page.context("--page <image> required")?;

    let load_start = Instant::now();
    let mut session = ort::session::Session::builder()?
        .commit_from_file(&model)
        .with_context(|| format!("loading {}", model.display()))?;
    let load_ms = load_start.elapsed().as_secs_f64() * 1000.0;

    let img = image::open(&page).with_context(|| format!("opening {}", page.display()))?;
    let (orig_w, orig_h) = img.dimensions();
    let tensor = preprocess(&img);
    let sizes = ndarray::array![[orig_w as i64, orig_h as i64]];

    let infer_start = Instant::now();
    let outputs = session.run(ort::inputs![
        "images" => ort::value::TensorRef::from_array_view(tensor.view())?,
        "orig_target_sizes" => ort::value::TensorRef::from_array_view(sizes.view())?
    ])?;
    // Output order matches the graph: labels, boxes, scores.
    let (_, labels) = outputs[0].try_extract_tensor::<i64>()?;
    let (_, boxes) = outputs[1].try_extract_tensor::<f32>()?;
    let (_, scores) = outputs[2].try_extract_tensor::<f32>()?;
    let infer_ms = infer_start.elapsed().as_secs_f64() * 1000.0;

    let mut detections: Vec<Detection> = Vec::new();
    for (idx, (&label, &score)) in labels.iter().zip(scores.iter()).enumerate() {
        if score < CONF_THRESHOLD {
            continue;
        }
        let b = &boxes[idx * 4..idx * 4 + 4];
        detections.push(Detection {
            id: format!("d-{}", detections.len()),
            kind: class_name(label),
            confidence: score,
            rect: [
                b[0].clamp(0.0, orig_w as f32),
                b[1].clamp(0.0, orig_h as f32),
                b[2].clamp(0.0, orig_w as f32),
                b[3].clamp(0.0, orig_h as f32),
            ],
        });
    }

    let report = Report {
        page: page.display().to_string(),
        model: model.display().to_string(),
        load_ms,
        infer_ms,
        detections,
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
