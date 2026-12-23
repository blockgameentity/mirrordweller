//! The language models the user has set up, and translating with them.

mod config;
mod endpoints;
mod error;
mod ports;
#[cfg(test)]
mod test_support;

pub use endpoints::{
    LlmEndpointDetectModelsInput, LlmEndpointDto, LlmEndpointUpsertInput, LlmEndpoints,
    LlmTranslateInput, ModelSelection,
};
pub use error::LlmEndpointError;
pub use ports::{
    LlmClientError, LlmClientFactory, LlmClientFactoryPort, LlmClientInput, LlmClientPort,
    LlmConfig, LlmConfigPort, LlmFuture, PortError, PortResult,
};
pub use vrcx_0_contracts::llm::{LlmEndpointDetectModelsResult, LlmModelReasoning};
