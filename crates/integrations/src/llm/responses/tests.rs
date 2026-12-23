use super::*;

#[test]
fn routing_is_limited_to_the_official_endpoint_and_is_model_independent() {
    for model in ["gpt-6-luna", "gpt-6-astra", "custom-model"] {
        let official = LlmClient::new("https://api.openai.com/v1/", "", model, None).unwrap();
        assert!(official.uses_responses_api());
        let router = LlmClient::new("https://openrouter.ai/api/v1", "", model, None).unwrap();
        assert!(!router.uses_responses_api());
    }
}

#[test]
fn the_text_of_every_message_is_joined_and_the_rest_ignored() {
    let text = response_text(&json!({"status":"completed","output":[
        {"type":"reasoning","summary":[]},
        {"type":"message","content":[
            {"type":"output_text","text":"Found "},
            {"type":"output_text","text":"it"}]}]}))
    .unwrap();
    assert_eq!(text, "Found it");
}

#[test]
fn incomplete_responses_do_not_succeed_silently() {
    let incomplete = |reason: &str| {
        response_text(
            &json!({"status":"incomplete","incomplete_details":{"reason":reason},"output":[]}),
        )
    };
    assert!(incomplete("max_output_tokens").is_ok());
    assert!(incomplete("content_filter").is_err());
    assert!(response_text(&json!({"status":"completed"})).is_err());
}
