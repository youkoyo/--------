# Task 7A 关键模型 ONNX 化验证报告

**日期：** 2026-08-01　**结论：三个模型全部在 Rust ort 下可用，无需启用 Python sidecar 后备。Task 7 引擎集成可以开始。**

## 环境

- CPU：Intel Core i7-14650HX（24 线程），纯 CPU 推理，release 构建
- ort 2.0.0-rc.12（ONNX Runtime 原生库随 crate 下载）
- 验证程序：`spikes/model-conversion/rust-verify/`（可复现：`cargo run --release -- --models-dir ../../models --fixtures ../fixtures --report ../verify-report.json`）
- 机器可读结果：`verify-report.json`

## 结果总览

| 模型 | 来源 | 体积 | 加载 | 推理 | 质量 | 结论 |
|---|---|---|---|---|---|---|
| manga-ocr（竖排日文） | mayocream/manga-ocr-onnx | 328M+113M | 567ms | 224ms/气泡 | 字符准确率 0.926（仅 `！`→`!` 两处标点全半角差） | ✅ ort 可用 |
| 韩语 PP-OCRv5 mobile rec | monkt/paddleocr-onnx | 13M | 快 | 13–15ms/行 | 4/4 行 exact match，acc=1.000 | ✅ ort 可用 |
| LaMa big-lama fp32 | Carve/LaMa-ONNX | 199M | 4876ms | 1434ms/512² | 掩码区 MAE 48.8→11.6（−76%），目检文字零残留 | ✅ ort 可用 |

## 各模型细则

### 1. manga-ocr → ONNX（关键路径，竖排日文）

- **社区已完成转换**：`mayocream/manga-ocr-onnx` 就是 kha-white/manga-ocr-base 的 optimum 标准导出（encoder/decoder/vocab），无需自行装 torch 转换。另有现成 Rust crate `manga-ocr-rs`（MIT，beam search k=4 + KV 缓存之外的完整封装），Task 7 集成时可直接依赖或参照。
- 本次验证用贪心解码（无 beam/KV 缓存）：竖排 6 列 24 字气泡，输出 `先輩!早く来てください!敵がもうすぐそこまで来ています`，与期望仅差全角`！`被识为半角`!`（2 处）。
- 接口：encoder `pixel_values[1,3,224,224]`（0.5/0.5 归一化）→ `last_hidden_state[1,196,768]`；decoder `input_ids`+`encoder_hidden_states` → `logits[1,T,6144]`；start=2，eos=3，max 300 步。

### 2. 韩语 OCR 权重

- PP-OCRv5 mobile 韩语 rec 仅 13MB、13–15ms/行，4 行测试全部 exact match。英语可复用同家族 `languages/english/rec.onnx`（同构接口，Task 7 一并纳入分发清单）。
- **坑**：`config.json` 声称输入高 32，实际模型要求 48（以 ONNX 输入维度为准）。已在验证代码注释记录。
- 接口：输入 `x[batch,3,48,dynamic_w]`（(x/255−0.5)/0.5）→ 输出 `[batch,seq,11946]`，CTC 解码（0=blank，id−1→dict.txt 行，dict 11945 字）。

### 3. LAMA 消字

- `Carve/LaMa-ONNX` 的 `lama_fp32.onnx`（Apache-2.0，原 big-lama 的无损移植，FourierUnitJIT 自定义实现）。
- **固定输入 512×512**（rfftn/irfft 动态 padding 限制）——Task 9 消字实现需按 512 分块或缩放到 512 再贴回。
- 网点纹理测试卡（带基准确）：掩码区 MAE 48.8→11.6。目检：文字零残留；LAMA 倾向把稀疏纹理抹为均匀底色——对漫画气泡消字是理想行为，但复杂背景（跨速度线/渐变）需在 Task 9 用真实页面复测，必要时掩码只覆盖文字笔画而非整框。
- 接口：`image[1,3,512,512]` 0..1 + `mask[1,1,512,512]` 0/1 → `output[1,3,512,512]` 0..1，opset 17。

## 与计划的偏差

- 计划写"manga-ocr → ONNX 转换"——实际无需转换，社区导出直接可用；验证脚本改为"下载 + ort 推理验证"。
- 英文 OCR 未单独验证：Task 0 探针已用 rapidocr（PP-OCR ONNX）证明英文链路，7A 不重复。

## 关卡判定

- [x] manga-ocr ONNX 在 ort 下推理，竖排日文 fixture 文本准确 ✅
- [x] 韩语 PP-OCR ONNX 在 ort 下验证韩文 fixture ✅
- [x] LAMA ONNX 在 ort 下验证纹理 fixture 修复质量 ✅
- [x] CPU 加载/推理耗时已记录（见上表，纳入 Task 10 分发清单输入）

**三个模型无一回退 sidecar。关卡通过，Task 7 引擎集成解禁。**
