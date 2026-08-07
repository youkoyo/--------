//! CBZ/ZIP 与 PDF 导入适配器测试。

use std::fs;
use std::io::Write;
use std::path::Path;

use localmanga_reader_lib::importers::import_source;

/// 现场构造一个 CBZ：乱序文件名 + 一个非图片文件
fn make_cbz(path: &Path) {
    let file = fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let options: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default();
    for name in ["page-10.jpg", "page-2.jpg", "page-1.jpg", "readme.txt"] {
        zip.start_file(name, options).unwrap();
        zip.write_all(b"").unwrap();
    }
    zip.finish().unwrap();
}

/// 最小合法双页 PDF（pdfium 可解析的空内容页）
const MINIMAL_TWO_PAGE_PDF: &[u8] = b"%PDF-1.4
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >> endobj
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 5 0 R /Resources << >> >> endobj
4 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 6 0 R /Resources << >> >> endobj
5 0 obj << /Length 0 >> stream
endstream endobj
6 0 obj << /Length 0 >> stream
endstream endobj
trailer << /Root 1 0 R >>
%%EOF
";

#[test]
fn cbz图片自然排序且过滤非图片() {
    let dir = tempfile::tempdir().unwrap();
    let cbz = dir.path().join("test.cbz");
    make_cbz(&cbz);
    let cache = dir.path().join("cache");

    let result = import_source(&cbz, &cache).unwrap();
    assert_eq!(result.comic.source_kind, "archive");
    assert_eq!(result.pages.len(), 3);
    for (i, page) in result.pages.iter().enumerate() {
        let name = Path::new(page)
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        // 提取文件名带 {index:05}- 前缀以保证文件系统层面有序
        assert_eq!(name, format!("{i:05}-page-{}.jpg", ["1", "2", "10"][i]));
        assert!(Path::new(page).exists(), "提取的页面文件应存在");
    }
    assert_eq!(result.comic.page_count, 3);
    assert_eq!(result.comic.cover_path, result.pages[0]);
}

#[test]
fn 损坏压缩包返回中文错误() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.cbz");
    fs::write(&bad, b"this is not a zip file").unwrap();
    let err = import_source(&bad, &dir.path().join("cache")).unwrap_err();
    assert!(err.to_string().contains("损坏") || err.to_string().contains("无法"));
}

#[test]
fn 双页pdf验证页数与按页渲染() {
    let dir = tempfile::tempdir().unwrap();
    let pdf = dir.path().join("two.pdf");
    fs::write(&pdf, MINIMAL_TWO_PAGE_PDF).unwrap();
    let cache = dir.path().join("cache");

    let result = import_source(&pdf, &cache).unwrap();
    assert_eq!(result.comic.source_kind, "pdf");
    assert_eq!(result.comic.page_count, 2);
    assert_eq!(result.pages.len(), 2);
    for page in &result.pages {
        let bytes = fs::read(page).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "渲染产物应为 PNG");
    }
}

#[test]
fn 损坏pdf返回中文错误() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.pdf");
    fs::write(&bad, b"definitely not a pdf").unwrap();
    let err = import_source(&bad, &dir.path().join("cache")).unwrap_err();
    assert!(err.to_string().contains("损坏") || err.to_string().contains("无法"));
}

#[test]
fn 不支持的格式返回错误() {
    let dir = tempfile::tempdir().unwrap();
    let other = dir.path().join("comic.epub");
    fs::write(&other, b"x").unwrap();
    let err = import_source(&other, &dir.path().join("cache")).unwrap_err();
    assert!(err.to_string().contains("不支持"));
}
