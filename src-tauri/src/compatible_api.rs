use std::collections::HashSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::database::{ApiProtocol, GlossaryEntry, TranslationSettings};
use crate::import::AppError;

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

pub trait HttpTransport: Send + Sync {
    fn send(
        &self,
        method: &str,
        url: &str,
        bearer: &str,
        body: Option<&Value>,
    ) -> Result<HttpResponse, AppError>;
}

pub struct ReqwestTransport {
    client: reqwest::blocking::Client,
}

impl Default for ReqwestTransport {
    fn default() -> Self {
        Self {
            client: reqwest::blocking::Client::new(),
        }
    }
}

impl HttpTransport for ReqwestTransport {
    fn send(
        &self,
        method: &str,
        url: &str,
        bearer: &str,
        body: Option<&Value>,
    ) -> Result<HttpResponse, AppError> {
        let request = match method {
            "GET" => self.client.get(url),
            "POST" => self.client.post(url),
            _ => return Err(AppError("翻译服务请求方法无效".into())),
        }
        .bearer_auth(bearer);
        let request = if let Some(value) = body {
            request.json(value)
        } else {
            request
        };
        let response = request
            .send()
            .map_err(|_| AppError("无法连接翻译服务，请检查地址和网络".into()))?;
        let status = response.status().as_u16();
        let body = response
            .text()
            .map_err(|_| AppError("无法读取翻译服务响应".into()))?;
        Ok(HttpResponse { status, body })
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationBox {
    pub id: String,
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct TranslationRequest {
    pub source_language: String,
    pub target_language: String,
    pub boxes: Vec<TranslationBox>,
    pub glossary: Vec<GlossaryEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BoxTranslation {
    pub id: String,
    pub target: String,
}

#[derive(Debug, Clone)]
pub struct TranslationResponse {
    pub translations: Vec<BoxTranslation>,
    pub model: String,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
}

pub struct CompatibleApiClient {
    transport: Arc<dyn HttpTransport>,
}

impl CompatibleApiClient {
    pub fn new(transport: Arc<dyn HttpTransport>) -> Self {
        Self { transport }
    }

    pub fn test_connection(
        &self,
        settings: &TranslationSettings,
        api_key: &str,
    ) -> Result<(), AppError> {
        let base_url = validate_base_url(&settings.base_url)?;
        let response = self
            .transport
            .send("GET", &format!("{base_url}/models"), api_key, None)?;
        ensure_success(response.status, &response.body)
    }

    pub fn translate(
        &self,
        settings: &TranslationSettings,
        api_key: &str,
        request: TranslationRequest,
    ) -> Result<TranslationResponse, AppError> {
        let base_url = validate_base_url(&settings.base_url)?;
        let endpoint = match settings.protocol {
            ApiProtocol::ChatCompletions => format!("{base_url}/chat/completions"),
            ApiProtocol::Responses => format!("{base_url}/responses"),
        };
        let body = request_body(settings, &request)?;
        let response = self
            .transport
            .send("POST", &endpoint, api_key, Some(&body))?;
        ensure_success(response.status, &response.body)?;
        parse_translation_response(&response.body, settings, &request)
    }
}

pub fn validate_base_url(value: &str) -> Result<String, AppError> {
    let trimmed = value.trim().trim_end_matches('/');
    let url = reqwest::Url::parse(trimmed).map_err(|_| AppError("API Base URL 无效".into()))?;
    let host = url.host_str().unwrap_or_default();
    let local_host = matches!(host, "localhost" | "127.0.0.1" | "[::1]" | "::1");
    if url.scheme() != "https" && !(url.scheme() == "http" && local_host) {
        return Err(AppError(
            "API Base URL 必须使用 HTTPS；仅本机地址可使用 HTTP".into(),
        ));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(AppError("API Base URL 不能包含查询参数或片段".into()));
    }
    Ok(trimmed.into())
}

fn ensure_success(status: u16, body: &str) -> Result<(), AppError> {
    if (200..300).contains(&status) {
        Ok(())
    } else {
        // 响应体压平空白并截断；服务错误响应不含 API Key（Key 只在请求头）。
        let summary: String = body.split_whitespace().collect::<Vec<_>>().join(" ");
        let summary: String = summary.chars().take(300).collect();
        if summary.is_empty() {
            Err(AppError(format!("翻译服务返回错误（HTTP {status}）")))
        } else {
            Err(AppError(format!(
                "翻译服务返回错误（HTTP {status}）：{summary}"
            )))
        }
    }
}

fn request_body(
    settings: &TranslationSettings,
    request: &TranslationRequest,
) -> Result<Value, AppError> {
    let instruction = "你是漫画翻译助手。根据源语言、目标语言、文本框与术语表翻译每个文本框。只返回 JSON：{\"translations\":[{\"id\":\"文本框ID\",\"target\":\"译文\"}]}。不要省略、不要添加其他字段。";
    let content = serde_json::to_string(&json!({
        "sourceLanguage": request.source_language,
        "targetLanguage": request.target_language,
        "boxes": request.boxes,
        "glossary": request.glossary,
    }))
    .map_err(|_| AppError("无法组装翻译请求".into()))?;
    Ok(match settings.protocol {
        ApiProtocol::ChatCompletions => json!({
            "model": settings.model,
            "temperature": 0,
            "messages": [
                { "role": "system", "content": instruction },
                { "role": "user", "content": content },
            ],
        }),
        ApiProtocol::Responses => json!({
            "model": settings.model,
            "input": [
                { "role": "system", "content": instruction },
                { "role": "user", "content": content },
            ],
        }),
    })
}

fn parse_translation_response(
    body: &str,
    settings: &TranslationSettings,
    request: &TranslationRequest,
) -> Result<TranslationResponse, AppError> {
    let value: Value =
        serde_json::from_str(body).map_err(|_| AppError("翻译服务返回了无法解析的数据".into()))?;
    let text = match settings.protocol {
        ApiProtocol::ChatCompletions => value
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str),
        ApiProtocol::Responses => value
            .get("output_text")
            .and_then(Value::as_str)
            .or_else(|| response_output_text(&value)),
    }
    .ok_or_else(|| AppError("翻译服务未返回译文".into()))?;
    let parsed: TranslationEnvelope =
        serde_json::from_str(text).map_err(|_| AppError("翻译服务返回的译文格式无效".into()))?;
    validate_translations(&parsed.translations, request)?;
    let usage = value.get("usage");
    Ok(TranslationResponse {
        translations: parsed.translations,
        model: value
            .get("model")
            .and_then(Value::as_str)
            .filter(|model| !model.trim().is_empty())
            .unwrap_or(&settings.model)
            .to_string(),
        input_tokens: usage
            .and_then(|usage| {
                usage
                    .get("prompt_tokens")
                    .or_else(|| usage.get("input_tokens"))
            })
            .and_then(Value::as_u64),
        output_tokens: usage
            .and_then(|usage| {
                usage
                    .get("completion_tokens")
                    .or_else(|| usage.get("output_tokens"))
            })
            .and_then(Value::as_u64),
    })
}

fn response_output_text(value: &Value) -> Option<&str> {
    value
        .get("output")?
        .as_array()?
        .iter()
        .flat_map(|item| {
            item.get("content")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        })
        .find_map(|content| content.get("text").and_then(Value::as_str))
}

#[derive(Deserialize)]
struct TranslationEnvelope {
    translations: Vec<BoxTranslation>,
}

fn validate_translations(
    translations: &[BoxTranslation],
    request: &TranslationRequest,
) -> Result<(), AppError> {
    let expected: HashSet<&str> = request.boxes.iter().map(|box_| box_.id.as_str()).collect();
    let mut actual = HashSet::new();
    for translation in translations {
        if translation.target.trim().is_empty()
            || !expected.contains(translation.id.as_str())
            || !actual.insert(translation.id.as_str())
        {
            return Err(AppError("翻译服务返回的文本框与当前页面不匹配".into()));
        }
    }
    if actual.len() != expected.len() {
        return Err(AppError("翻译服务未返回完整页面译文".into()));
    }
    Ok(())
}
