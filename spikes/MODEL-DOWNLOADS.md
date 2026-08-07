# Task 0 探针：需要你下载的东西

探针代码已全部就绪（`spikes/`）。以下下载完成后告诉我，我来跑对比实验。
所有 Python 包装进项目虚拟环境 `.venv`（已建好，不污染系统 Python）。

## 必装（两条路线对比的最小集合）

### 1. Python 依赖（路线 A）

```bash
.venv/Scripts/python.exe -m pip install -r spikes/python-sidecar/requirements.txt
.venv/Scripts/python.exe -m pip install rapidocr_onnxruntime
```

> rapidocr_onnxruntime 首次运行时会自动下载约 50MB 的 ONNX 模型，用于英文/韩文 OCR 对比。

### 2. Rust 依赖（路线 B）

```bash
cd spikes/rust-onnx
cargo build --release
```

> 首次构建会自动下载 crates 和 ONNX Runtime 原生二进制（合计约 100–200MB），属于正常工具链行为。

### 3. 检测模型 ONNX（路线 B 的核心输入）

到 HuggingFace 下载 **`ogkalu/comic-text-and-bubble-detector`**：
https://huggingface.co/ogkalu/comic-text-and-bubble-detector

- 如果仓库里直接有 `.onnx` 文件，下载到 `spikes/models/` 即可；
- 如果只有 `.pt`，告诉我，我用脚本转换（需要再装 `ultralytics`，约 100MB）。

国内网络不通时可走镜像：`https://hf-mirror.com/ogkalu/comic-text-and-bubble-detector`

## 可选（日语竖排 OCR 深度对比，体积大，先不装也行）

```bash
.venv/Scripts/python.exe -m pip install manga-ocr torch
```

> ⚠️ 约 2.5GB（含 PyTorch）。路线 A 的日语质量评估用它；如果嫌大，第一轮对比先用 rapidocr 覆盖三语，日语竖排单独留到第二轮。

## 下载完成后的目录结构

```
spikes/
  fixtures/pages/     ✅ 已生成（ja/en/ko 三张测试页）
  models/             ⬜ detector.onnx 放这里
  python-sidecar/     ✅ 代码就绪
  rust-onnx/          ✅ 代码就绪，待 cargo build
```
