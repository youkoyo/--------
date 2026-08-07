# OpenAI 兼容 API 在线翻译设计

## 目标

让用户配置 OpenAI 兼容接口，在本地 OCR 完成后获得真实在线译文、模型名、耗时与 Token 用量。用户的人工校对始终优先于机器译文。

## 配置与安全

设置页提供 API Base URL、API Key、模型名、协议和“自动翻译新识别页面”。协议默认为 Chat Completions，支持 Responses API。Base URL 默认使用 HTTPS；仅 `localhost`、`127.0.0.1`、`[::1]` 可使用 HTTP。

API Key 只由 Rust 写入 Windows Credential Manager；SQLite 仅记录非敏感的 Base URL、模型、协议和自动翻译开关。前端只得到 `configured`、掩码 Key 状态和测试结果，永不读取完整 Key。日志、错误和 Tauri 事件不包含 Key 或 Authorization 请求头。

## 翻译数据流

OCR 就绪后，阅读器可点击“翻译当前页”；若自动翻译开关开启，成功 OCR 后自动触发相同行为。后端只发送各文本框的 OCR 文本、源语言、目标语言和同作品术语表，不上传漫画图片。

请求在 Rust 后端经 `reqwest` 发送。Chat Completions 使用 `/chat/completions` 和 JSON 结构化提示；Responses 使用 `/responses`。两种协议都必须解析出逐框译文、实际模型和 usage；无法返回 usage 时显示“未提供”，而不伪造 Token 数字。

结果写入 `page_translations`，键为 `(comic_id, page_index, box_id)`，记录 source、target、provider_model、latency_ms、input_tokens、output_tokens 和更新时间。显示优先级为人工 `page_corrections.target`、机器 `page_translations.target`、原 OCR。新 OCR 文本与已存 source 不同则视为失效，不显示旧机器译文。

## UI

设置页显示连接状态、协议、模型、自动翻译开关与“测试连接”。保存成功后顶栏 API 状态改为已配置；测试成功才显示连接正常。

阅读器 HUD 显示未配置、正在翻译、翻译完成、失败状态；完成后显示实际模型、真实耗时和服务返回的 Token。译文模式使用机器译文并允许继续进入校对抽屉保存人工最终译文。

## 错误与验收

无配置、无 OCR 框、接口 4xx/5xx、格式异常、超时和网络失败都必须给出可读错误并保留现有 OCR/校对。单页翻译失败不得覆盖已有机器或人工译文。

测试覆盖 URL 安全校验、Key 不落 SQLite、Chat/Responses 请求与 usage 解析、翻译缓存、人工校对优先级、设置页和阅读器状态。所有自动化测试使用 mock HTTP，不调用真实 API。
