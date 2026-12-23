use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::ports::{
    LlmConfig, LlmConfigPort, LlmClientFactory, LlmClientFactoryPort,
    LlmClientInput, LlmClientPort, LlmClientError, PortResult,
};

pub(crate) fn test_config_port() -> LlmConfig {
    Arc::new(TestLlmConfigPort::default())
}

pub(crate) fn test_llm_factory() -> LlmClientFactory {
    Arc::new(TestLlmClientFactory)
}

#[derive(Default)]
struct TestLlmConfigPort {
    values: Mutex<HashMap<String, Value>>,
}

impl LlmConfigPort for TestLlmConfigPort {
    fn get_bool(&self, key: &str, default: bool) -> PortResult<bool> {
        Ok(self
            .values
            .lock()
            .unwrap()
            .get(key)
            .and_then(Value::as_bool)
            .unwrap_or(default))
    }

    fn set_bool(&self, key: &str, value: bool) -> PortResult<()> {
        self.values
            .lock()
            .unwrap()
            .insert(key.to_string(), Value::Bool(value));
        Ok(())
    }

    fn get_string(&self, key: &str, default: &str) -> PortResult<String> {
        Ok(self
            .values
            .lock()
            .unwrap()
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or(default)
            .to_string())
    }

    fn set_string(&self, key: &str, value: &str) -> PortResult<()> {
        self.values
            .lock()
            .unwrap()
            .insert(key.to_string(), Value::String(value.to_string()));
        Ok(())
    }

    fn get_json(&self, key: &str, default: Value) -> PortResult<Value> {
        Ok(self
            .values
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .unwrap_or(default))
    }

    fn set_json(&self, key: &str, value: &Value) -> PortResult<()> {
        self.values
            .lock()
            .unwrap()
            .insert(key.to_string(), value.clone());
        Ok(())
    }
}

struct TestLlmClientFactory;

impl LlmClientFactoryPort for TestLlmClientFactory {
    fn create(
        &self,
        _input: LlmClientInput,
    ) -> Result<Arc<dyn LlmClientPort>, LlmClientError> {
        Err(LlmClientError::NotConfigured)
    }
}

