use std::sync::{Arc, Mutex};

use localmanga_reader_lib::compatible_api::{
    CompatibleApiClient, HttpResponse, HttpTransport, TranslationBox, TranslationRequest,
};
use localmanga_reader_lib::database::{ApiProtocol, GlossaryEntry, TranslationSettings};
use localmanga_reader_lib::import::AppError;
use serde_json::Value;

struct FakeTransport {
    response: Mutex<HttpResponse>,
    calls: Mutex<Vec<(String, String, Option<Value>)>>,
}

impl FakeTransport {
    fn with_body(body: &str) -> Self {
        Self {
            response: Mutex::new(HttpResponse {
                status: 200,
                body: body.into(),
            }),
            calls: Mutex::new(Vec::new()),
        }
    }
}

impl HttpTransport for FakeTransport {
    fn send(
        &self,
        method: &str,
        url: &str,
        _bearer: &str,
        body: Option<&Value>,
    ) -> Result<HttpResponse, AppError> {
        self.calls
            .lock()
            .unwrap()
            .push((method.into(), url.into(), body.cloned()));
        Ok(self.response.lock().unwrap().clone())
    }
}

fn settings(protocol: ApiProtocol) -> TranslationSettings {
    TranslationSettings {
        base_url: "https://example.test/v1/".into(),
        model: "configured-model".into(),
        protocol,
        auto_translate: false,
    }
}

fn request() -> TranslationRequest {
    TranslationRequest {
        source_language: "ja".into(),
        target_language: "zh-Hans".into(),
        boxes: vec![TranslationBox {
            id: "box-1".into(),
            source: "こんにちは".into(),
        }],
        glossary: vec![GlossaryEntry {
            id: "term-1".into(),
            comic_id: "comic-1".into(),
            source: "ルフィ".into(),
            target: "路飞".into(),
            created_at: "1".into(),
        }],
    }
}

#[test]
fn chat_completions_解析译文模型用量且请求不包含图片或密钥() {
    let transport = Arc::new(FakeTransport::with_body(
        r#"{"model":"gpt-5","choices":[{"message":{"content":"{\"translations\":[{\"id\":\"box-1\",\"target\":\"你好\"}]}"}}],"usage":{"prompt_tokens":12,"completion_tokens":8}}"#,
    ));
    let client = CompatibleApiClient::new(transport.clone());

    let response = client
        .translate(
            &settings(ApiProtocol::ChatCompletions),
            "test-key",
            request(),
        )
        .unwrap();

    assert_eq!(response.model, "gpt-5");
    assert_eq!(response.input_tokens, Some(12));
    assert_eq!(response.output_tokens, Some(8));
    assert_eq!(response.translations[0].target, "你好");
    let call = transport.calls.lock().unwrap();
    assert_eq!(call[0].0, "POST");
    assert_eq!(call[0].1, "https://example.test/v1/chat/completions");
    let body = call[0].2.as_ref().unwrap().to_string();
    assert!(body.contains("こんにちは"));
    assert!(body.contains("路飞"));
    assert!(!body.contains("image"));
    assert!(!body.contains("test-key"));
}

#[test]
fn responses_解析_output_text_和未提供的用量() {
    let transport = Arc::new(FakeTransport::with_body(
        r#"{"model":"response-model","output_text":"{\"translations\":[{\"id\":\"box-1\",\"target\":\"你好\"}]}"}"#,
    ));
    let client = CompatibleApiClient::new(transport.clone());

    let response = client
        .translate(&settings(ApiProtocol::Responses), "test-key", request())
        .unwrap();

    assert_eq!(response.model, "response-model");
    assert_eq!(response.input_tokens, None);
    assert_eq!(response.output_tokens, None);
    assert_eq!(
        transport.calls.lock().unwrap()[0].1,
        "https://example.test/v1/responses"
    );
}

#[test]
fn 非本地_http_地址被拒绝且错误不包含密钥() {
    let client = CompatibleApiClient::new(Arc::new(FakeTransport::with_body("")));
    let mut insecure = settings(ApiProtocol::ChatCompletions);
    insecure.base_url = "http://example.test/v1".into();

    let error = client
        .translate(&insecure, "never-leak-this", request())
        .unwrap_err();

    assert!(error.to_string().contains("HTTPS"));
    assert!(!error.to_string().contains("never-leak-this"));
}

#[test]
fn 连通性测试请求_models_端点() {
    let transport = Arc::new(FakeTransport::with_body(r#"{"data":[]}"#));
    let client = CompatibleApiClient::new(transport.clone());

    client
        .test_connection(&settings(ApiProtocol::ChatCompletions), "test-key")
        .unwrap();

    let call = transport.calls.lock().unwrap();
    assert_eq!(call[0].0, "GET");
    assert_eq!(call[0].1, "https://example.test/v1/models");
    assert_eq!(call[0].2, None);
}

#[test]
fn 非2xx错误携带响应体摘要便于诊断() {
    let transport = Arc::new(FakeTransport {
        response: Mutex::new(HttpResponse {
            status: 400,
            body: r#"{"error":{"message":"the model is not supported"}}"#.into(),
        }),
        calls: Mutex::new(Vec::new()),
    });
    let client = CompatibleApiClient::new(transport);

    let error = client
        .test_connection(&settings(ApiProtocol::ChatCompletions), "test-key")
        .unwrap_err();

    assert!(error.to_string().contains("HTTP 400"));
    assert!(
        error.to_string().contains("the model is not supported"),
        "错误应包含服务返回的具体原因：{error}"
    );
}
