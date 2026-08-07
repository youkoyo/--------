# 本地 OCR 模型下载与任务中心设计

## 目标

让用户按阅读语言按需下载本地 OCR 模型，并能在应用内查看下载进度、失败原因和可恢复任务。模型只用于本地文字检测与识别；本阶段不实现在线 API 翻译、密钥配置、消字或嵌字。

## 已验证模型与安装包

模型存放于应用数据目录的 `models/`，与当前 `AdapterOcr` 和 `RtDetrDetector` 的既有路径完全一致。下载清单固定到 Hugging Face 的不可变提交，并对每个文件执行 SHA-256 校验；镜像只是同一不可变文件的备用来源，不能绕过校验。

| 包 ID | 用户名称 | 内容 | 安装路径 | 预计下载量 | 依赖 |
| --- | --- | --- | --- | ---: | --- |
| `comic-detector` | 漫画文本检测 | `detector.onnx` | `detector.onnx` | 168 MB | 无 |
| `japanese-ocr` | 日文漫画 OCR | encoder、decoder、词表 | `manga-ocr/` | 461 MB | `comic-detector` |
| `korean-ocr` | 韩文漫画 OCR | PP-OCR 识别模型与词表 | `korean-rec/` | 13 MB | `comic-detector` |
| `english-ocr` | 英文漫画 OCR | PP-OCR 识别模型与词表 | `english-rec/` | 8 MB | `comic-detector` |

不把 LaMa 消字模型放入本阶段，因为当前阅读器尚未使用它；任务中心不展示“已可用”但无法使用的功能。

## 产品交互

应用新增“下载与任务”主页面，并保持漫画库与阅读器可用。

页面顶部给出本地模型已占空间和“推荐组合”：日漫（检测 + 日文）、韩漫（检测 + 韩文）、欧美（检测 + 英文）。每张模型卡清楚展示状态、文件体积和按钮：未安装为“下载”，队列中为“等待中”，下载中为进度、速度和“取消”，失败为错误摘要与“重试”，可用为“已安装”。

同一包不能重复排队；包所需依赖会在用户确认下载该包时自动加入队列。点击取消只停止尚未完成的下载，已落盘 `.part` 保留，以便下一次下载从已有字节续传。不会自动发起下载，也不在普通阅读页显示虚构的下载进度。

当阅读器 OCR 返回 `needsModel` 时，HUD 显示可行动的“下载所需模型”入口，进入任务中心并高亮所需包；任务完成后，用户点击“重新识别当前页”使用真实本地模型。下载完成不自动触发 OCR，避免用户不知情的 CPU 占用。

## 后端架构

新增模型目录（`model_catalog`）作为唯一可信清单，声明包、依赖、文件名、固定 URL、备用镜像、字节数和 SHA-256。任何 UI 参数都只能引用该清单中的包 ID，不能传任意 URL 或任意目标文件名。

现有 `DownloadManager` 保留其 `.part`、镜像切换与进度写入职责，并扩展为：每次完成后核对长度和 SHA-256；支持可取消下载；若 HTTP 服务端不接受 Range，安全地重置部分文件后重新开始，绝不把完整响应错误追加到 `.part`。

`ModelDownloadService` 保存进程内任务快照，按单文件顺序写入包内文件，使用 Tauri 事件将快照推送给前端。快照包括包 ID、显示名、状态、已下载字节、总字节、速度、当前文件、错误说明和可重试标记。应用启动时通过磁盘扫描给出 `installed` 或 `notInstalled`；未完成 `.part` 视作可恢复，活跃网络任务不会跨重启伪装成仍在运行。

Rust 暴露以下 Tauri 命令：

- `list_model_packages() -> Vec<ModelPackageSnapshot>`
- `queue_model_package(package_id: String) -> Result<(), AppError>`
- `cancel_model_package(package_id: String) -> Result<(), AppError>`

同时广播 `model-download-progress` 事件；页面初次打开先读取快照，再订阅事件。每个用户动作返回后重新读取快照，避免事件在订阅之前到达时遗漏状态。

## 前端架构

`model-store.ts` 只负责命令调用、事件订阅和 DTO 转换；`TaskCenterPage` 负责布局、推荐组合与任务列表；`ModelPackageCard` 只渲染单个包的状态和按钮。App 路由新增 `tasks` 视图和统一主导航，现有漫画库筛选仍保留在其侧边栏。

阅读器通过 `modelPackageForRequirement(modelName)` 将当前 `needsModel.model`（`detector.onnx`、`manga-ocr`、`korean-rec`、`english-rec`）映射为目录中的包 ID；未知值只显示原始错误，不提供错误的下载按钮。

## 异常与安全边界

- 网络失败、镜像全部不可用、磁盘写入失败和校验失败均变为可读失败状态；失败保留 `.part`，用户可重试。
- 校验失败的最终文件不得标记为已安装；不可信文件不会被 OCR 加载。
- 下载目录由后端固定为应用数据目录；前端不能传路径或 URL。
- 取消、重复点击、并发队列和关闭任务页都不得让应用崩溃；相同包只存在一个活跃任务。
- 正在进行 OCR 时下载可继续，但下载不会持有 SQLite 锁，也不会阻塞界面线程。

## 测试与验收

Rust 单元测试覆盖包依赖展开、重复排队抑制、状态扫描、完成哈希校验、错误校验、Range 不被支持时的安全重启、取消保留 `.part`。Tauri 服务测试使用内存 Fetcher，不访问真实网络。

前端测试覆盖任务中心状态、下载/重试/取消命令、事件更新、阅读器 `needsModel` 深链与未知模型安全降级。全量验收运行 `pnpm.cmd test -- --run`、`pnpm.cmd build` 与 `cargo test --manifest-path src-tauri\\Cargo.toml`。

## 非目标

- 不下载或暴露 LaMa 消字模型。
- 不添加 API Key、在线翻译、Token 统计或网络文本上传。
- 不实现下载带宽限速、下载优先级、模型删除和模型版本升级界面；这些可在真实使用后单独规划。
