use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;

async fn serve_socks5_models() -> (String, tokio::task::JoinHandle<String>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let proxy_url = format!("socks5://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut greeting = [0_u8; 3];
        stream.read_exact(&mut greeting).await.unwrap();
        assert_eq!(greeting, [5, 1, 0]);
        stream.write_all(&[5, 0]).await.unwrap();

        let mut request = [0_u8; 4];
        stream.read_exact(&mut request).await.unwrap();
        assert_eq!(request, [5, 1, 0, 3]);
        let domain_length = stream.read_u8().await.unwrap() as usize;
        let mut domain = vec![0_u8; domain_length];
        stream.read_exact(&mut domain).await.unwrap();
        let mut port = [0_u8; 2];
        stream.read_exact(&mut port).await.unwrap();
        assert_eq!(u16::from_be_bytes(port), 80);
        stream
            .write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 0])
            .await
            .unwrap();

        let mut request = Vec::new();
        let mut chunk = [0_u8; 1024];
        loop {
            let read = stream.read(&mut chunk).await.unwrap();
            request.extend_from_slice(&chunk[..read]);
            if read == 0 || request.windows(4).any(|window| window == b"\r\n\r\n") {
                break;
            }
        }
        let body = r#"{"data":[{"id":"remote-dns-model"}]}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(response.as_bytes()).await.unwrap();
        String::from_utf8(domain).unwrap()
    });
    (proxy_url, server)
}

#[tokio::test]
async fn list_models_uses_explicit_http_proxy() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let proxy_address = listener.local_addr().unwrap();
    let proxy_task = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        let mut chunk = [0u8; 1024];
        loop {
            let read = stream.read(&mut chunk).await.unwrap();
            if read == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..read]);
            if request.windows(4).any(|window| window == b"\r\n\r\n") {
                break;
            }
        }
        let body = r#"{"data":[{"id":"proxy-model"}]}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(response.as_bytes()).await.unwrap();
        String::from_utf8(request).unwrap()
    });

    let proxy_url = format!("http://{proxy_address}");
    let client = LlmClient::new("http://127.0.0.1:9/v1", "", "", Some(&proxy_url)).unwrap();

    let result = client.list_models().await.unwrap();
    assert_eq!(result.models, vec!["proxy-model"]);
    assert!(result.model_reasoning.is_empty());
    let request = proxy_task.await.unwrap();
    assert!(request.starts_with("GET http://127.0.0.1:9/v1/models HTTP/1.1\r\n"));
}

#[test]
fn list_models_parses_supported_efforts_preserving_order_and_unknown_values() {
    let body = r#"{
            "data": [
                {
                    "id": "openai/gpt-4o",
                    "reasoning": {
                        "supported_efforts": ["xhigh", "high", "medium"],
                        "mandatory": false
                    }
                },
                {
                    "id": "anthropic/claude",
                    "reasoning": {
                        "supported_efforts": ["low", "none"]
                    }
                },
                {
                    "id": "no-reasoning-model"
                },
                {
                    "id": "empty-efforts-model",
                    "reasoning": {
                        "supported_efforts": []
                    }
                },
                {
                    "id": "mandatory-model",
                    "reasoning": {
                        "supported_efforts": ["high"],
                        "mandatory": true
                    }
                }
            ]
        }"#;
    let result = parse_models_response(body, 200).unwrap();
    assert_eq!(
        result.models,
        vec![
            "anthropic/claude",
            "empty-efforts-model",
            "mandatory-model",
            "no-reasoning-model",
            "openai/gpt-4o"
        ]
    );
    assert_eq!(result.model_reasoning.len(), 3);
    assert_eq!(
        result.model_reasoning[0],
        LlmModelReasoning {
            model_id: "openai/gpt-4o".into(),
            supported_efforts: vec!["xhigh".into(), "high".into(), "medium".into()],
            mandatory: false,
        }
    );
    assert_eq!(
        result.model_reasoning[1],
        LlmModelReasoning {
            model_id: "anthropic/claude".into(),
            supported_efforts: vec!["low".into(), "none".into()],
            mandatory: false,
        }
    );
    assert_eq!(
        result.model_reasoning[2],
        LlmModelReasoning {
            model_id: "mandatory-model".into(),
            supported_efforts: vec!["high".into()],
            mandatory: true,
        }
    );
}

#[test]
fn list_models_expands_null_supported_efforts_but_not_an_omitted_field() {
    let body = r#"{
            "data": [
                {
                    "id": "unrestricted-model",
                    "reasoning": {
                        "supported_efforts": null,
                        "mandatory": true
                    }
                },
                {
                    "id": "no-effort-selector",
                    "reasoning": {
                        "mandatory": false,
                        "default_enabled": true
                    }
                }
            ]
        }"#;

    let result = parse_models_response(body, 200).unwrap();

    assert_eq!(
        result.models,
        vec!["no-effort-selector", "unrestricted-model"]
    );
    assert_eq!(
        result.model_reasoning,
        vec![LlmModelReasoning {
            model_id: "unrestricted-model".into(),
            supported_efforts: OPENROUTER_REASONING_EFFORTS
                .iter()
                .map(|effort| (*effort).to_string())
                .collect(),
            mandatory: true,
        }]
    );
}

#[test]
fn list_models_ignores_malformed_reasoning_metadata_per_model() {
    let body = r#"{
            "data": [
                {"id": "wrong-object", "reasoning": "unsupported"},
                {
                    "id": "wrong-efforts",
                    "reasoning": {"supported_efforts": "high", "mandatory": true}
                },
                {
                    "id": "mixed-efforts",
                    "reasoning": {
                        "supported_efforts": ["minimal", 42, null, "xhigh"],
                        "mandatory": "yes"
                    }
                }
            ]
        }"#;

    let result = parse_models_response(body, 200).unwrap();

    assert_eq!(
        result.models,
        vec!["mixed-efforts", "wrong-efforts", "wrong-object"]
    );
    assert_eq!(
        result.model_reasoning,
        vec![LlmModelReasoning {
            model_id: "mixed-efforts".into(),
            supported_efforts: vec!["minimal".into(), "xhigh".into()],
            mandatory: false,
        }]
    );
}

#[test]
fn chat_request_body_omits_reasoning_when_effort_is_none() {
    let messages: Vec<ChatMessage> = vec![ChatMessage::user("hi")];
    let body = ChatRequestBody {
        model: "m",
        messages: &messages,
        stream: false,
        reasoning: None,
    };
    let json = serde_json::to_string(&body).unwrap();
    assert!(!json.contains("reasoning"));
}

#[test]
fn chat_request_body_includes_reasoning_effort_verbatim() {
    let messages: Vec<ChatMessage> = vec![ChatMessage::user("hi")];
    let body = ChatRequestBody {
        model: "m",
        messages: &messages,
        stream: false,
        reasoning: Some(ReasoningRequest {
            effort: "medium".into(),
        }),
    };
    let json = serde_json::to_string(&body).unwrap();
    assert!(json.contains(r#""reasoning":{"effort":"medium"}"#));
}

#[test]
fn chat_request_body_omits_reasoning_when_effort_is_empty() {
    let messages: Vec<ChatMessage> = vec![ChatMessage::user("hi")];
    let options = LlmRequestOptions {
        reasoning_effort: Some(String::new()),
    };
    let body = ChatRequestBody {
        model: "m",
        messages: &messages,
        stream: false,
        reasoning: reasoning_request(&options),
    };
    let json = serde_json::to_string(&body).unwrap();
    assert!(!json.contains("reasoning"));
}

#[tokio::test]
async fn transport_error_detail_names_the_kind_and_underlying_cause() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);

    let error = Client::new()
        .get(format!("http://{address}/v1/models"))
        .send()
        .await
        .unwrap_err();
    let detail = transport_error_detail(&error);

    assert!(
        detail.starts_with("connect: error sending request"),
        "{detail}"
    );
    assert!(detail.contains("tcp connect error"), "{detail}");
    assert_eq!(
        LlmError::Http(error).to_string(),
        format!("LLM transport error: {detail}")
    );
}

#[tokio::test]
async fn socks5_proxy_resolves_llm_destination_remotely() {
    let (proxy_url, server) = serve_socks5_models().await;
    let client = LlmClient::new("http://llm.test.invalid/v1", "", "", Some(&proxy_url)).unwrap();

    let result = client.list_models().await.unwrap();

    assert_eq!(result.models, vec!["remote-dns-model"]);
    assert_eq!(server.await.unwrap(), "llm.test.invalid");
}

#[test]
fn chat_completion_response_extracts_first_message_content() {
    let body = r#"{
            "choices": [
                {
                    "message": {
                        "role": "assistant",
                        "content": "  translated text  "
                    }
                }
            ]
        }"#;

    assert_eq!(
        parse_chat_completion_content(body).unwrap(),
        "translated text"
    );
}

#[test]
fn chat_completion_response_rejects_missing_content() {
    let body = r#"{"choices":[{"message":{"role":"assistant"}}]}"#;

    assert!(matches!(
        parse_chat_completion_content(body),
        Err(LlmError::Api { status: 200, .. })
    ));
}

#[tokio::test]
async fn non_streaming_completions_still_stop_at_the_overall_timeout() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let base_url = format!("http://{}/v1", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        let mut chunk = [0_u8; 4096];
        while !request.windows(4).any(|window| window == b"\r\n\r\n") {
            let read = stream.read(&mut chunk).await.unwrap();
            request.extend_from_slice(&chunk[..read]);
        }
        let _ = stream
            .write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n",
            )
            .await;
        for _ in 0..20 {
            tokio::time::sleep(Duration::from_millis(150)).await;
            if stream.write_all(b" ").await.is_err() {
                return;
            }
        }
    });
    let client =
        LlmClient::with_timeout(base_url, "", "model", None, Duration::from_millis(500)).unwrap();

    let started = std::time::Instant::now();
    let result = client
        .complete_chat(&[ChatMessage::user("hi")], &LlmRequestOptions::default())
        .await;

    assert!(result.is_err());
    assert!(started.elapsed() < Duration::from_secs(2));
}

const ANSWER: &str = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"choices\":[{\"message\":{\"content\":\"ok\"}}]}";

fn json_error_response(status_line: &str, extra_headers: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra_headers}Connection: close\r\n\r\n{body}",
        body.len()
    )
}

async fn serve_scripted(responses: Vec<String>) -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let base_url = format!("http://{}/v1", listener.local_addr().unwrap());
    let hits = Arc::new(AtomicUsize::new(0));
    let served = hits.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                return;
            };
            let index = served.fetch_add(1, Ordering::SeqCst);
            let response = responses[index.min(responses.len() - 1)].clone();
            let mut request = Vec::new();
            let mut chunk = [0_u8; 4096];
            while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                let read = stream.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&chunk[..read]);
            }
            let _ = stream.write_all(response.as_bytes()).await;
            let _ = stream.shutdown().await;
        }
    });
    (base_url, hits)
}

async fn ask_once(base_url: String) -> Result<String, LlmError> {
    LlmClient::new(base_url, "", "model", None)
        .unwrap()
        .complete_chat(&[ChatMessage::user("hi")], &LlmRequestOptions::default())
        .await
}

#[tokio::test]
async fn rate_limited_requests_retry_after_the_server_delay() {
    let (base_url, hits) = serve_scripted(vec![
        json_error_response(
            "429 Too Many Requests",
            "Retry-After: 0\r\n",
            r#"{"error":{"message":"rate limited"}}"#,
        ),
        json_error_response("503 Service Unavailable", "retry-after-ms: 10\r\n", "{}"),
        ANSWER.into(),
    ])
    .await;

    let answer = ask_once(base_url).await.unwrap();

    assert_eq!(answer, "ok");
    assert_eq!(hits.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn connections_dropped_before_the_response_are_retried() {
    let (base_url, hits) = serve_scripted(vec![String::new(), ANSWER.into()]).await;

    let answer = ask_once(base_url).await.unwrap();

    assert_eq!(answer, "ok");
    assert_eq!(hits.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn exhausted_quota_and_client_errors_are_not_retried() {
    for response in [
        json_error_response(
            "429 Too Many Requests",
            "Retry-After: 0\r\n",
            r#"{"error":{"code":"insufficient_quota"}}"#,
        ),
        json_error_response("400 Bad Request", "", r#"{"error":"bad"}"#),
        json_error_response("429 Too Many Requests", "Retry-After: 3600\r\n", "{}"),
    ] {
        let (base_url, hits) = serve_scripted(vec![response]).await;

        let result = ask_once(base_url).await;

        assert!(matches!(result, Err(LlmError::Api { .. })));
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }
}

#[tokio::test]
async fn retries_stop_after_the_attempt_limit() {
    let (base_url, hits) = serve_scripted(vec![json_error_response(
        "502 Bad Gateway",
        "Retry-After: 0\r\n",
        "{}",
    )])
    .await;

    let result = ask_once(base_url).await;

    assert!(matches!(result, Err(LlmError::Api { status: 502, .. })));
    assert_eq!(hits.load(Ordering::SeqCst), MAX_RETRIES as usize + 1);
}
