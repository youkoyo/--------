# 处理引擎路线决策（Task 0 探针结论）

**日期：** 2026-07-26（实验），2026-07-27（定稿）
**状态：** ✅ 已定稿

## 决策问题

OCR / 检测 / 分割 / 图层处理引擎采用哪条路线：

- **路线 A**：PyInstaller 打包的 Python sidecar，Tauri 以受控进程拉起，JSON Lines 通信
- **路线 B**：Rust 进程内 ONNX 推理（ort / Candle），与 Tauri 同一二进制
- **混合**：Rust 为主，修复模型等保留 Python 可选组件

## 实验设置

- Fixture：`spikes/fixtures/pages/` 三张合成页（竖排日文白气泡、英文、韩文，含网点纹理背景与未填充气泡）
- 检测模型：ogkalu/comic-text-and-bubble-detector（**RT-DETR v2**，160MB ONNX；两条路线使用同一权重。路线 A 用 Python onnxruntime 跑 `spikes/run_detector.py`，路线 B 用 `spikes/rust-onnx`）
- 硬件：本机 CPU（无独显假设，按目标用户低配评估）
- 探针中修正的两个预设：
  1. 该模型不是 YOLOv8——RT-DETR v2 输出 `labels/boxes/scores`，坐标已映射回原图，**无需 NMS**；预处理是直接 resize 640×640 + ImageNet 归一化，不做 letterbox
  2. 类别为 0=bubble / 1=text_bubble / 2=text_free（与设计文档"气泡区域独立检出"的要求完全吻合）

## 对比指标

| 指标 | 路线 A (Python sidecar) | 路线 B (Rust+ONNX) |
| --- | --- | --- |
| 检测框准确度（人工核对） | 三页均检出 2 bubble + 2 text_bubble ✅ | 与 A 完全一致（框差 <10px，源于 resize 插值差异，可忽略）✅ |
| OCR 文本准确度（JA 竖排 / EN / KO） | EN ✅ 准确（8 框全对）；KO ❌ 乱码（rapidocr 默认模型是中文 PP-OCR，不覆盖谚文）；JA 竖排 ❌ 乱码（需 manga-ocr） | 未接 OCR 引擎（PP-OCR / manga-ocr 的 ONNX 均可在 ort 加载，待验证） |
| 检测单页耗时（热） | 304–349ms | 266–294ms（快约 15%） |
| 检测模型加载 | 1251–1330ms | 849–1091ms |
| 冷启动 | 解释器启动 0.15s；rapidocr 引擎初始化后 3.5s；**打包后 exe 冷启动 5.7s**（onefile 解压开销） | 无额外进程，仅模型加载 ~1s |
| 打包体积 | sidecar exe **87MB（仅 stub！）**；+rapidocr 模型 ~50MB；+manga-ocr/torch 则 +2.5GB | spike exe 22MB（onnxruntime 随包）；模型 160MB（两条路线相同） |
| 依赖安装与维护难度 | PyInstaller 打包链路 + 进程生命周期管理 + JSON Lines 协议维护；Windows 控制台默认 GBK 会损坏协议文本（探针已踩坑并修复：强制 UTF-8 stdio） | cargo 单依赖（ort 自动拉原生库）；无跨进程协议 |
| 漫画专用模型生态（manga-ocr/LAMA） | 原生支持 | 需转 ONNX，逐模型验证（Koharu 已证明检测/分割/OCR 全 Rust 可行） |

## 探针附带发现（无论哪条路线都有价值）

- **协议/编码**：sidecar 必须强制 UTF-8 stdio，否则 Windows GBK 控制台会把韩文/日文 OCR 结果写成乱码（已在 `ocr_spike.py` 修复）
- **KO OCR**：rapidocr 默认模型不含韩文，KO 需要单独加载韩语 PP-OCR 权重——OCR 引擎选型必须按语言分权重，这与设计文档"按语言选引擎"一致
- **JA 竖排**：只有 manga-ocr（或同级专用模型）可用，通用 PP-OCR 输出不可读
- RT-DETR 检测在 CPU 上 ~280ms/页，完全满足"边读边翻"的交互预算

## 结论

**采用混合路线：Rust 进程内 ONNX（路线 B）为主引擎，Python sidecar 降级为可选后备组件。**

理由：

1. 检测这一核心环节路线 B 已被实测验证：精度与 A 一致、更快、无进程开销
2. 路线 A 的打包体积（87MB 空壳）和冷启动（5.7s）代价是常驻的，而它的唯一优势——Python 模型生态——只体现在 manga-ocr / LAMA 两个模型上
3. 这两个模型都有 ONNX 转换路径（Koharu 已验证同生态模型可全 Rust 运行）；把转换验证列为独立任务，sidecar 仅在转换失败时作为后备启用，避免为"可能用不上"的灵活性永久支付进程间协议和打包成本

保留：`spikes/python-sidecar/` 的 JSON Lines 协议探针（含 UTF-8 修复）作为 sidecar 后备方案的可运行基线。

## 后续动作

1. 修订实施计划 Task 7：技术栈定为 Rust + ort；检测直接复用本探针代码（RT-DETR 后处理、三类别）
2. 新增任务：manga-ocr → ONNX 转换验证（JA 竖排的关键路径）；KO 韩语 PP-OCR 权重评估
3. 新增任务：LAMA 消字 ONNX 版验证（对照 Koharu 的做法）
4. Task 10 模型分发清单按"若干 .onnx 文件 + 下载管理器"修订，不再需要 PyInstaller 产物分发

## Task 7A 验证结论（2026-08-01，关卡通过）

三个关键模型全部在 Rust ort（2.0.0-rc.12，CPU i7-14650HX）下验证可用，**无一回退 Python sidecar**：

| 模型 | 来源 | 加载 | 推理 | 质量 | 判定 |
|---|---|---|---|---|---|
| manga-ocr 竖排日文 | mayocream/manga-ocr-onnx（社区已转换，另有 MIT crate manga-ocr-rs 可参照） | 567ms | 224ms/气泡 | 字符准确率 0.926（仅全半角标点差） | ✅ ort |
| 韩语 PP-OCRv5 mobile rec | monkt/paddleocr-onnx | 快 | 13–15ms/行 | 4/4 exact match | ✅ ort |
| LaMa big-lama fp32 | Carve/LaMa-ONNX | 4876ms | 1434ms/512² | 掩码区 MAE −76%，目检零残留 | ✅ ort |

注意事项（移交 Task 7/9/10）：

- 韩语 rec 的 config.json 标高 32 与实际 48 不符，以 ONNX 输入维度为准
- LAMA 固定 512×512 输入，Task 9 消字需分块/缩放策略；其倾向把纹理抹为均匀底色，真实页面复杂背景需复测
- manga-ocr 生产环境建议 beam search（可参照 manga-ocr-rs），本次贪心解码仅验证管线
- 完整报告：`spikes/model-conversion/VERIFY-REPORT.md`（含可复现验证脚本 rust-verify）
