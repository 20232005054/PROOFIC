use serde::{Deserialize, Serialize};
use tableout_core::CompileDslResponse;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeResponse {
    pub response_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompileDslBridgeResponse {
    pub response_id: String,
    pub payload: CompileDslResponse,
}
