//! Moving the older settings over, and what deleting an endpoint leaves.

use super::*;

#[test]
fn legacy_default_model_and_translation_configs_migrate_and_dedupe() {
    let config = test_config();
    config
        .set_string(
            LEGACY_BASE_URL_CONFIG_KEY,
            "https://api.openai.com/v1/chat/completions",
        )
        .unwrap();
    config
        .set_string(LEGACY_API_KEY_CONFIG_KEY, &obfuscate_api_key("sk-a"))
        .unwrap();
    config
        .set_string(LEGACY_MODEL_CONFIG_KEY, "gpt-4o-mini")
        .unwrap();
    config
        .set_string(TRANSLATION_API_TYPE_CONFIG_KEY, "openai")
        .unwrap();
    config
        .set_string(
            TRANSLATION_API_ENDPOINT_CONFIG_KEY,
            "https://api.openai.com/v1/chat/completions",
        )
        .unwrap();
    config
        .set_string(TRANSLATION_API_KEY_CONFIG_KEY, "sk-a")
        .unwrap();
    config
        .set_string(TRANSLATION_API_MODEL_CONFIG_KEY, "gpt-4o-mini")
        .unwrap();

    let store = test_endpoint_store(config.clone(), None);
    let endpoints = store.list().unwrap();
    assert_eq!(endpoints.len(), 1);
    assert_eq!(endpoints[0].base_url, "https://api.openai.com/v1");
    assert_eq!(endpoints[0].models, vec!["gpt-4o-mini"]);
    assert_eq!(
        config
            .get_string(TRANSLATION_ENDPOINT_ID_CONFIG_KEY, "")
            .unwrap(),
        endpoints[0].id
    );
    assert_eq!(
        store.default_model().unwrap().endpoint_id.as_deref(),
        Some(endpoints[0].id.as_str())
    );
}

#[test]
fn deleting_migrated_endpoint_does_not_resurrect_it() {
    let config = test_config();
    config
        .set_string(LEGACY_BASE_URL_CONFIG_KEY, "https://api.openai.com/v1")
        .unwrap();
    config
        .set_string(LEGACY_MODEL_CONFIG_KEY, "gpt-4o-mini")
        .unwrap();

    let store = test_endpoint_store(config, None);
    let migrated = store.list().unwrap();
    assert_eq!(migrated.len(), 1);

    store.delete(&migrated[0].id).unwrap();

    assert!(store.list().unwrap().is_empty());
}

#[test]
fn delete_clears_default_model_and_keeps_the_translation_assignment() {
    let config = test_config();
    let store = test_endpoint_store(config.clone(), None);
    let first = store
        .upsert(LlmEndpointUpsertInput {
            id: None,
            name: "First".into(),
            base_url: "https://first.example/v1".into(),
            api_key: Some("sk-first".into()),
            models: vec!["first-model".into()],
            model_reasoning: None,
        })
        .unwrap();
    let second = store
        .upsert(LlmEndpointUpsertInput {
            id: None,
            name: "Second".into(),
            base_url: "https://second.example/v1".into(),
            api_key: Some("sk-second".into()),
            models: vec!["second-model".into()],
            model_reasoning: None,
        })
        .unwrap();

    store
        .set_default_model(&ModelSelection {
            endpoint_id: Some(first.id.clone()),
            model: Some("first-model".into()),
        })
        .unwrap();
    config
        .set_string(TRANSLATION_ENDPOINT_ID_CONFIG_KEY, &first.id)
        .unwrap();

    store.delete(&first.id).unwrap();

    let selection = store.default_model().unwrap();
    assert!(selection.endpoint_id.is_none());
    assert!(selection.model.is_none());
    assert_eq!(
        config
            .get_string(TRANSLATION_ENDPOINT_ID_CONFIG_KEY, "")
            .unwrap(),
        first.id
    );
    assert_eq!(store.list().unwrap()[0].id, second.id);
}
