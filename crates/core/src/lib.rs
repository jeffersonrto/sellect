use serde::{Deserialize, Serialize};

pub const SOCKET_PATH: &str = "/tmp/sellect.sock";

#[derive(Debug, Serialize, Deserialize)]
pub enum IpcRequest {
    Ping,
    Lookup(LookupRequest),
    ShowLast,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LookupRequest {
    pub text: Option<String>,
}
#[derive(Debug, Serialize, Deserialize)]
pub enum IpcResponse {
    Pong,
    LookupResult(LookupResult),
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LookupResult {
    pub original: String,
    pub translation_pt: String,
    pub definition_en: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryKind {
    Word,
    Phrase,
}

pub fn classify(text: &str) -> QueryKind {
    if text.split_whitespace().count() > 1 {
        QueryKind::Phrase
    } else {
        QueryKind::Word
    }
}
