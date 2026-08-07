use std::fs;
use std::path::Path;

use localmanga_reader_lib::import::scan_image_folder;

fn touch(dir: &Path, name: &str) {
    fs::write(dir.join(name), b"").unwrap();
}

#[test]
fn 自然排序_page2在page10前() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["page-10.jpg", "page-2.jpg", "page-1.jpg"] {
        touch(dir.path(), name);
    }
    let result = scan_image_folder(dir.path()).unwrap();
    let names: Vec<_> = result
        .pages
        .iter()
        .map(|p| Path::new(p).file_name().unwrap().to_owned())
        .collect();
    assert_eq!(names, ["page-1.jpg", "page-2.jpg", "page-10.jpg"]);
}

#[test]
fn 非图片文件不进入页列表() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["page-1.jpg", "readme.txt", "notes.md", "page-2.png"] {
        touch(dir.path(), name);
    }
    let result = scan_image_folder(dir.path()).unwrap();
    assert_eq!(result.pages.len(), 2);
    assert!(result
        .pages
        .iter()
        .all(|p| p.ends_with(".jpg") || p.ends_with(".png")));
}

#[test]
fn 递归收集子目录图片并按自然序排() {
    let dir = tempfile::tempdir().unwrap();
    let sub = dir.path().join("ch2");
    fs::create_dir(&sub).unwrap();
    touch(dir.path(), "page-2.jpg");
    touch(&sub, "page-1.jpg");
    let result = scan_image_folder(dir.path()).unwrap();
    assert_eq!(result.pages.len(), 2);
    // 自然序按文件名：page-1.jpg（子目录）应排在 page-2.jpg（根目录）前
    assert!(result.pages[0].ends_with("page-1.jpg"));
}

#[test]
fn 空目录返回可展示错误() {
    let dir = tempfile::tempdir().unwrap();
    let err = scan_image_folder(dir.path()).unwrap_err();
    assert!(err.to_string().contains("没有"));
}

#[test]
fn 不存在的目录返回错误() {
    let err = scan_image_folder(Path::new("D:/definitely-not-exist-xyz")).unwrap_err();
    assert!(!err.to_string().is_empty());
}

#[test]
fn 封面取第一页且为绝对路径() {
    let dir = tempfile::tempdir().unwrap();
    touch(dir.path(), "page-1.jpg");
    let result = scan_image_folder(dir.path()).unwrap();
    assert_eq!(result.comic.cover_path, result.pages[0]);
    assert!(Path::new(&result.comic.cover_path).is_absolute());
    assert_eq!(result.comic.page_count, 1);
    assert!(!result.comic.title.is_empty());
}
