//! 本地 OCR 模型的固定目录。前端只能引用包 ID，不能控制下载 URL 或落盘路径。

use std::path::Path;

use crate::engine::download::{is_verified_file, ModelFile};

#[derive(Debug, Clone)]
pub struct ModelPackageDefinition {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub dependencies: Vec<&'static str>,
    pub files: Vec<ModelFile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageInstallState {
    Installed,
    NotInstalled,
}

impl ModelPackageDefinition {
    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }

    pub fn install_state(&self, models_dir: &Path) -> PackageInstallState {
        if self
            .files
            .iter()
            .all(|file| is_verified_file(&models_dir.join(&file.name), file))
        {
            PackageInstallState::Installed
        } else {
            PackageInstallState::NotInstalled
        }
    }
}

pub fn model_packages() -> Vec<ModelPackageDefinition> {
    vec![
        ModelPackageDefinition {
            id: "comic-detector",
            label: "漫画文本检测",
            description: "识别气泡、气泡内文字和自由文字；所有 OCR 语言共用。",
            dependencies: vec![],
            files: vec![hf_file(
                "detector.onnx",
                "ogkalu/comic-text-and-bubble-detector",
                "16e8a62",
                "detector.onnx",
                168_481_531,
                "065744E91C0594AD8663AA8B870CE3FB27222942EDED5A3CC388CE23421BD195",
            )],
        },
        ModelPackageDefinition {
            id: "japanese-ocr",
            label: "日文漫画 OCR",
            description: "适合日漫竖排文字的 Manga OCR 模型。",
            dependencies: vec!["comic-detector"],
            files: vec![
                hf_file(
                    "manga-ocr/encoder_model.onnx",
                    "mayocream/manga-ocr-onnx",
                    "24b1277",
                    "encoder_model.onnx",
                    343_454_249,
                    "15FA8155FE9BC1A7D25D9BB353DEBAA4DEF033D0174E907DBD2DD6D995DEF85F",
                ),
                hf_file(
                    "manga-ocr/decoder_model.onnx",
                    "mayocream/manga-ocr-onnx",
                    "24b1277",
                    "decoder_model.onnx",
                    117_480_262,
                    "EF7765261E9D1CDC34D89356986C2BBC2A082897F753A89605AE80FDFA61F5E8",
                ),
                hf_file(
                    "manga-ocr/vocab.txt",
                    "mayocream/manga-ocr-onnx",
                    "24b1277",
                    "vocab.txt",
                    30_216,
                    "5CB5C5586D98A2F331D9F8828E4586479B0611BFBA5D8C3B6DADFFC84D6A36A3",
                ),
            ],
        },
        ModelPackageDefinition {
            id: "korean-ocr",
            label: "韩文漫画 OCR",
            description: "用于韩漫横排文字的 PP-OCR 识别模型。",
            dependencies: vec!["comic-detector"],
            files: vec![
                hf_file(
                    "korean-rec/rec.onnx",
                    "monkt/paddleocr-onnx",
                    "7b02d0a",
                    "languages/korean/rec.onnx",
                    13_401_252,
                    "322F140154C820FCB83C3D24CFE42C9EC70DD1A1834163306A7338136E4F1EAA",
                ),
                hf_file(
                    "korean-rec/dict.txt",
                    "monkt/paddleocr-onnx",
                    "7b02d0a",
                    "languages/korean/dict.txt",
                    47_451,
                    "A88071C68C01707489BAA79EBE0405B7BEB5CCA229F4FC94CC3EF992328802D7",
                ),
            ],
        },
        ModelPackageDefinition {
            id: "english-ocr",
            label: "英文漫画 OCR",
            description: "用于欧美漫画横排文字的 PP-OCR 识别模型。",
            dependencies: vec!["comic-detector"],
            files: vec![
                hf_file(
                    "english-rec/rec.onnx",
                    "monkt/paddleocr-onnx",
                    "7b02d0a",
                    "languages/english/rec.onnx",
                    7_830_888,
                    "4E16DEB22C4DA6468BDCA539B2CD3C8687825538B67109177C47D359AB994CD7",
                ),
                hf_file(
                    "english-rec/dict.txt",
                    "monkt/paddleocr-onnx",
                    "7b02d0a",
                    "languages/english/dict.txt",
                    1_416,
                    "E025A66D31F327BA0C232E03F407AE8D105E1E709E7CCB3F408AA778C24E70D6",
                ),
            ],
        },
    ]
}

pub fn model_package(id: &str) -> Option<ModelPackageDefinition> {
    model_packages()
        .into_iter()
        .find(|package| package.id == id)
}

pub fn package_for_requirement(model: &str) -> Option<&'static str> {
    match model {
        "detector.onnx" => Some("comic-detector"),
        "manga-ocr" => Some("japanese-ocr"),
        "korean-rec" => Some("korean-ocr"),
        "english-rec" => Some("english-ocr"),
        _ => None,
    }
}

fn hf_file(
    name: &str,
    repository: &str,
    revision: &str,
    remote_path: &str,
    size: u64,
    sha256: &str,
) -> ModelFile {
    ModelFile {
        name: name.to_string(),
        mirrors: vec![
            format!("https://huggingface.co/{repository}/resolve/{revision}/{remote_path}"),
            format!("https://hf-mirror.com/{repository}/resolve/{revision}/{remote_path}"),
        ],
        size,
        sha256: sha256.to_string(),
    }
}
