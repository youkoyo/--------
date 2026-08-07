//! 导入入口：按源类型分发到 folder / archive / pdf 适配器。

pub mod archive;
pub mod pdf;

use std::path::Path;

use crate::database::NewComic;
use crate::import::AppError;

/// 一个作品的统一页访问接口（OCR 与阅读器共用）。
pub trait PageSource {
    fn page_count(&self) -> usize;
    /// 第 index 页的可显示图片路径（folder：原图；archive：提取缓存；pdf：渲染缓存）
    fn page_path(&self, index: usize) -> Result<std::path::PathBuf, AppError>;
}

/// 导入结果：作品元数据 + 已就绪的页路径列表。
#[derive(Debug)]
pub struct ImportedComic {
    pub comic: NewComic,
    pub pages: Vec<String>,
}

/// 按路径类型导入：目录 / CBZ|ZIP / PDF。cache_dir 为提取与渲染的输出根目录。
pub fn import_source(path: &Path, cache_dir: &Path) -> Result<ImportedComic, AppError> {
    if path.is_dir() {
        let result = crate::import::scan_image_folder(path)?;
        return Ok(ImportedComic {
            comic: NewComic {
                title: result.comic.title,
                source_path: result.comic.source_path,
                source_kind: result.comic.source_kind,
                page_count: result.comic.page_count,
                cover_path: result.comic.cover_path,
            },
            pages: result.pages,
        });
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "cbz" | "zip" => archive::import_archive(path, cache_dir),
        "pdf" => pdf::import_pdf(path, cache_dir),
        _ => Err(AppError(format!(
            "不支持的格式：{}（支持图片文件夹、CBZ/ZIP、PDF）",
            path.display()
        ))),
    }
}

/// 源文件名转缓存子目录名（含内容标识，避免同名冲突）
pub(crate) fn cache_subdir(cache_dir: &Path, source: &Path) -> std::path::PathBuf {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    source.hash(&mut h);
    let stem = source
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "comic".to_string());
    cache_dir.join(format!("{}-{:x}", stem, h.finish()))
}
