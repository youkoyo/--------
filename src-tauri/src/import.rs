//! 图片文件夹导入：递归收集图片、自然排序、组装导入结果。
//! 只读取目录结构，不读取页面字节。

use std::cmp::Ordering;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

pub const IMAGE_EXTENSIONS: [&str; 7] = ["avif", "bmp", "gif", "jpeg", "jpg", "png", "webp"];

/// 可直接返回前端的中文错误。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppError(pub String);

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for AppError {}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        AppError(format!("读取文件失败：{err}"))
    }
}

/// 前端 `NewComic`（`Omit<Comic, "id" | "updatedAt">`）的 Rust 对应；
/// id 与 updatedAt 由前端 LibraryStore 在去重时生成。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComicDto {
    pub title: String,
    pub source_path: String,
    pub source_kind: String,
    pub page_count: usize,
    pub cover_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub comic: ComicDto,
    pub pages: Vec<String>,
}

/// 自然序比较：数字段按数值比较（page-2 < page-10），其余按字典序。
/// 与前端 `naturalCompare` 行为保持一致。
pub fn natural_compare(a: &str, b: &str) -> Ordering {
    fn chunks(s: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut rest = s;
        while !rest.is_empty() {
            let digit = rest.chars().next().unwrap().is_ascii_digit();
            let end = rest
                .find(|c: char| c.is_ascii_digit() != digit)
                .unwrap_or(rest.len());
            out.push(&rest[..end]);
            rest = &rest[end..];
        }
        out
    }
    let ac = chunks(a);
    let bc = chunks(b);
    for i in 0..ac.len().max(bc.len()) {
        match (ac.get(i), bc.get(i)) {
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (None, None) => return Ordering::Equal,
            (Some(x), Some(y)) => {
                let xn = x.parse::<u64>();
                let yn = y.parse::<u64>();
                match (xn, yn) {
                    (Ok(xn), Ok(yn)) => {
                        if xn != yn {
                            return xn.cmp(&yn);
                        }
                        if x.len() != y.len() {
                            return x.len().cmp(&y.len()); // 前导零：001 < 01
                        }
                    }
                    _ => {
                        if x != y {
                            return x.cmp(y);
                        }
                    }
                }
            }
        }
    }
    Ordering::Equal
}

fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| IMAGE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn collect_images(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), AppError> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_images(&path, out)?;
        } else if is_image(&path) {
            out.push(path);
        }
    }
    Ok(())
}

/// 递归扫描目录中的图片，按自然序返回绝对路径；封面取第一页。
pub fn scan_image_folder(path: &Path) -> Result<ImportResult, AppError> {
    if !path.is_dir() {
        return Err(AppError(format!(
            "文件夹不存在或不是目录：{}",
            path.display()
        )));
    }
    let mut pages = Vec::new();
    collect_images(path, &mut pages)?;
    pages.sort_by(|a, b| natural_compare(&a.to_string_lossy(), &b.to_string_lossy()));
    if pages.is_empty() {
        return Err(AppError(format!(
            "该文件夹里没有可导入的图片：{}",
            path.display()
        )));
    }
    let pages: Vec<String> = pages
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    let title = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "未命名".to_string());
    Ok(ImportResult {
        comic: ComicDto {
            title,
            source_path: path.to_string_lossy().into_owned(),
            source_kind: "folder".to_string(),
            page_count: pages.len(),
            cover_path: pages[0].clone(),
        },
        pages,
    })
}
