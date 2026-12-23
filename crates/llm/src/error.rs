#[derive(Debug, thiserror::Error)]
pub enum LlmEndpointError {
    #[error("no language model is set up")]
    NotConfigured,
    #[error("LLM endpoint was removed: {0}")]
    EndpointRemoved(String),
    #[error("invalid LLM endpoint: {0}")]
    InvalidEndpoint(String),
    #[error("LLM error: {0}")]
    Llm(#[from] crate::ports::LlmClientError),
    #[error("LLM settings error: {0}")]
    Persistence(#[from] crate::ports::PortError),
    #[error("{0}")]
    Custom(String),
}
