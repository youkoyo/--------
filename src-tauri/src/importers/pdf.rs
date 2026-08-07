//! PDF 导入：pdfium 逐页渲染为 PNG 存入缓存目录。

use std::path::Path;
use std::sync::OnceLock;

use pdfium_render::prelude::*;

use super::{cache_subdir, ImportedComic};
use crate::database::NewComic;
use crate::import::AppError;

static PDFIUM: OnceLock<Result<Pdfium, String>> = OnceLock::new();

/// 绑定 pdfium 动态库：依次尝试 exe 同目录、开发期 vendor 路径。
fn pdfium() -> Result<&'static Pdfium, AppError> {
    let result = PDFIUM.get_or_init(|| {
        let candidates = [
            Pdfium::pdfium_platform_library_name_at_path("./"),
            Pdfium::pdfium_platform_library_name_at_path("vendor/pdfium/bin"),
        ];
        for lib_name in candidates {
            if let Ok(bindings) = Pdfium::bind_to_library(&lib_name) {
                return Ok(Pdfium::new(bindings));
            }
        }
        Err("未找到 pdfium.dll".to_string())
    });
    match result {
        Ok(p) => Ok(p),
        Err(e) => Err(AppError(format!("PDF 引擎不可用：{e}"))),
    }
}

pub fn import_pdf(path: &Path, cache_dir: &Path) -> Result<ImportedComic, AppError> {
    let pdfium = pdfium()?;
    let document = pdfium
        .load_pdf_from_file(path, None)
        .map_err(|e| AppError(format!("PDF 已损坏或无法读取：{}（{e:?}）", path.display())))?;
    let page_count = document.pages().len() as usize;
    if page_count == 0 {
        return Err(AppError(format!("PDF 没有页面：{}", path.display())));
    }

    let out_dir = cache_subdir(cache_dir, path);
    std::fs::create_dir_all(&out_dir).map_err(AppError::from)?;
    let mut pages: Vec<String> = Vec::with_capacity(page_count);
    for index in 0..page_count {
        let out_path = out_dir.join(format!("page-{index:05}.png"));
        if !out_path.exists() {
            let page = document
                .pages()
                .get(index as i32)
                .map_err(|e| AppError(format!("PDF 第 {} 页读取失败：{e:?}", index + 1)))?;
            let bitmap = page
                .render_with_config(&PdfRenderConfig::new().set_target_width(1600))
                .map_err(|e| AppError(format!("PDF 第 {} 页渲染失败：{e:?}", index + 1)))?;
            bitmap
                .as_image()
                .map_err(|e| AppError(format!("PDF 第 {} 页图像转换失败：{e:?}", index + 1)))?
                .save(&out_path)
                .map_err(|e| AppError(format!("PDF 第 {} 页保存失败：{e}", index + 1)))?;
        }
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
            source_kind: "pdf".to_string(),
            page_count,
            cover_path: pages[0].clone(),
        },
        pages,
    })
}
