use serde::{Deserialize, Serialize};
use tableout_core::CompileDslRequest;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeRequest {
    pub request_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompileDslBridgeRequest {
    pub request_id: String,
    pub payload: CompileDslRequest,
}
