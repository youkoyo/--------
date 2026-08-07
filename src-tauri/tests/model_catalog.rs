use sha2::{Digest, Sha256};

use localmanga_reader_lib::engine::download::ModelFile;
use localmanga_reader_lib::model_catalog::{
    model_package, package_for_requirement, ModelPackageDefinition, PackageInstallState,
};

fn file(name: &str, content: &[u8]) -> ModelFile {
    ModelFile {
        name: name.to_string(),
        mirrors: vec!["https://example.invalid/model".to_string()],
        size: content.len() as u64,
        sha256: format!("{:x}", Sha256::digest(content)),
    }
}

#[test]
fn known_ocr_requirements_map_to_fixed_package_ids() {
    let japanese = model_package("japanese-ocr").unwrap();

    assert_eq!(japanese.dependencies, vec!["comic-detector"]);
    assert_eq!(
        package_for_requirement("detector.onnx"),
        Some("comic-detector")
    );
    assert_eq!(package_for_requirement("manga-ocr"), Some("japanese-ocr"));
    assert_eq!(package_for_requirement("korean-rec"), Some("korean-ocr"));
    assert_eq!(package_for_requirement("english-rec"), Some("english-ocr"));
    assert_eq!(package_for_requirement("untrusted.onnx"), None);
}

#[test]
fn package_is_installed_only_when_every_file_passes_hash_validation() {
    let dir = tempfile::tempdir().unwrap();
    let package = ModelPackageDefinition {
        id: "sample",
        label: "Sample",
        description: "Synthetic test package",
        dependencies: vec![],
        files: vec![file("nested/model.onnx", b"correct-model")],
    };
    std::fs::create_dir_all(dir.path().join("nested")).unwrap();
    std::fs::write(dir.path().join("nested/model.onnx"), b"wrong--model").unwrap();

    assert_eq!(
        package.install_state(dir.path()),
        PackageInstallState::NotInstalled
    );

    std::fs::write(dir.path().join("nested/model.onnx"), b"correct-model").unwrap();
    assert_eq!(
        package.install_state(dir.path()),
        PackageInstallState::Installed
    );
}
