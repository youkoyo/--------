//! CBZ/ZIP 导入：图片条目自然排序并提取到缓存目录。

use std::fs;
use std::io::Read;
use std::path::Path;

use zip::ZipArchive;

use super::{cache_subdir, ImportedComic};
use crate::database::NewComic;
use crate::import::{natural_compare, AppError, IMAGE_EXTENSIONS};

pub fn import_archive(path: &Path, cache_dir: &Path) -> Result<ImportedComic, AppError> {
    let file = fs::File::open(path)
        .map_err(|e| AppError(format!("无法打开压缩包 {}：{e}", path.display())))?;
    let mut archive = ZipArchive::new(file).map_err(|e| {
        AppError(format!(
            "压缩包已损坏或格式不支持：{}（{e}）",
            path.display()
        ))
    })?;

    // 收集图片条目（按条目名自然序）
    let mut entries: Vec<String> = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| {
            if e.to_string().contains("Password") {
                AppError(format!("不支持加密的压缩包：{}", path.display()))
            } else {
                AppError(format!("压缩包读取失败：{}（{e}）", path.display()))
            }
        })?;
        if entry.is_file() {
            let name = entry.name().to_string();
            let is_image = Path::new(&name)
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
                .unwrap_or(false);
            if is_image {
                entries.push(name);
            }
        }
    }
    entries.sort_by(|a, b| natural_compare(a, b));
    if entries.is_empty() {
        return Err(AppError(format!(
            "压缩包里没有可导入的图片：{}",
            path.display()
        )));
    }

    // 提取到缓存子目录（扁平化：页码前缀 + 原文件名，避免子目录重名冲突）
    let out_dir = cache_subdir(cache_dir, path);
    fs::create_dir_all(&out_dir).map_err(AppError::from)?;
    let mut pages: Vec<String> = Vec::with_capacity(entries.len());
    for (index, name) in entries.iter().enumerate() {
        let mut entry = archive
            .by_name(name)
            .map_err(|e| AppError(format!("压缩包读取失败：{}（{e}）", path.display())))?;
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut bytes).map_err(AppError::from)?;
        let file_name = Path::new(name)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("page-{index}.jpg"));
        let out_path = out_dir.join(format!("{index:05}-{file_name}"));
        fs::write(&out_path, bytes).map_err(AppError::from)?;
        pages.push(out_path.to_string_lossy().into_owned());
    }

    let title = path
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "未命名".to_string());
    Ok(ImportedComic {
        comic: NewComic {
            title,
            source_path: path.to_string_lossy().into_owned(),
            source_kind: "archive".to_string(),
            page_count: pages.len(),
            cover_path: pages[0].clone(),
        },
        pages,
    })
}
