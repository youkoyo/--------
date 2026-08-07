# 本地漫画

一个 Windows 桌面漫画阅读器，面向本地收藏的日漫、韩漫和欧美漫画。应用以阅读为先：导入作品后即可离线阅读，阅读进度保存在本机。

## 当前功能

- 导入图片文件夹、CBZ/ZIP 压缩包和 PDF。
- 本地书库、最近阅读筛选、继续阅读卡片与封面网格。
- 连续滚动和翻页两种阅读方式；缩放、全屏、目录与缩略图导航。
- “纸张晨光”“蓝调夜航”与跟随系统主题。
- SQLite 持久化作品、页面索引和阅读进度。
- 本地 OCR 页状态：尚未分析、识别中、缓存命中、缺少模型或识别失败均会在阅读器内明确显示；所需 OCR 模型可在“下载与任务”页获取。
- 识别完成后可在原图、双语和译文显示模式间切换；双语文字框可打开逐框校对抽屉。
- OpenAI 兼容 API 设置：支持 Chat Completions 与 Responses API，提供 API Base URL、模型、协议、Key 和连通性测试。
- API Key 优先写入 Windows Credential Manager；若系统凭据库写入未生效（保存后读回验证失败），自动回退为 DPAPI（按当前 Windows 用户加密）加密文件，存于应用数据目录。SQLite 只保存非敏感设置和机器译文元数据。
- 在线翻译只上传 OCR 文本框、源/目标语言和本作品术语表，不上传漫画图片；阅读器显示实际模型、耗时和服务返回的 Token 用量。
- 自动翻译可选；人工校对始终优先于机器译文，OCR 原文变化时不会显示旧机器译文。

消字和中文嵌字尚未在当前 UI 中提供。未配置翻译服务时，阅读器继续支持离线阅读和本地 OCR，并会明确提示前往设置，不会显示虚构译文、模型、耗时或 Token 用量。

## 开发

```powershell
pnpm.cmd install
pnpm.cmd test -- --run
pnpm.cmd build
pnpm.cmd tauri dev
```

## 推荐开发环境

- Windows 11
- Node.js 24+
- pnpm 11+
- Rust stable 与 Visual Studio C++ Build Tools
