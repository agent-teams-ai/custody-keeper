//! Closed development vocabulary. This is not the keeper or Runtime wire API.
use serde::{Deserialize, Serialize};

pub const FRAME_LIMIT: usize = boundary_protocol::MAX_FRAME_BYTES;
pub const INPUT_LIMIT: usize = 16 * 1024;
pub const OUTPUT_LIMIT: usize = 8 * 1024;
pub const QUEUE_LIMIT: usize = 16 * 1024;
pub const PIPE_LIMIT: i32 = 4096;
pub const GRACE_MS: u64 = 100;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChildMode {
    Echo,
    Hold,
    Flood,
    Tree,
    IgnoreEof,
    NodeDocument,
}

impl ChildMode {
    pub fn argument(&self) -> &'static str {
        match self {
            Self::Echo => "echo",
            Self::Hold => "hold",
            Self::Flood => "flood",
            Self::Tree => "tree",
            Self::IgnoreEof => "ignore_eof",
            Self::NodeDocument => "node_document",
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Launch {
    pub mode: ChildMode,
    pub lifetime_ms: u64,
    pub cleanup_ms: u64,
}

impl Launch {
    pub fn valid(&self) -> bool {
        (100..=5000).contains(&self.lifetime_ms) && (20..=1000).contains(&self.cleanup_ms)
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Start {
        launch: Launch,
    },
    StartBefore {
        launch: Launch,
        deadline: crate::deadline::Deadline,
    },
    Write {
        bytes_hex: String,
    },
    CloseInput,
    Stop,
    Query,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub protocol_version: u16,
    pub request_id: String,
    pub attempt: String,
    pub purpose: String,
    pub body: Command,
}

pub fn valid_key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

pub fn decode_hex(value: &str) -> Option<Vec<u8>> {
    if value.is_empty() || value.len() > INPUT_LIMIT * 2 || !value.len().is_multiple_of(2) {
        return None;
    }
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let high = char::from(pair[0]).to_digit(16)?;
            let low = char::from(pair[1]).to_digit(16)?;
            Some((high * 16 + low) as u8)
        })
        .collect()
}

pub fn encode_hex(value: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(value.len() * 2);
    for byte in value {
        out.push(char::from(HEX[usize::from(byte >> 4)]));
        out.push(char::from(HEX[usize::from(byte & 15)]));
    }
    out
}

#[derive(Clone, Serialize)]
pub struct WriteObservation {
    pub request_id: String,
    pub requested_bytes: usize,
    pub pipe_written_bytes: usize,
    pub outcome: &'static str,
    pub effect_outcome: &'static str,
}

#[derive(Clone, Serialize)]
pub struct Observation {
    pub kind: &'static str,
    pub init_pid: u32,
    pub child_pid: Option<u32>,
    pub launches: usize,
    pub start_outcome: &'static str,
    pub attempt: Option<String>,
    pub purpose: Option<String>,
    pub lifetime_ms: Option<u64>,
    pub absolute_deadline: Option<crate::deadline::Deadline>,
    pub elapsed_ms: u64,
    pub stdin_closed: bool,
    pub root_reaped: bool,
    pub root_exit_code: Option<i32>,
    pub root_exit_signal: Option<i32>,
    pub group_gone: bool,
    pub stop_reason: Option<&'static str>,
    pub signals_attempted: Vec<&'static str>,
    pub cleanup_debt: bool,
    pub output_delivery_incomplete: bool,
    pub stdout_bytes: usize,
    pub stderr_bytes: usize,
    pub stdout_queued_bytes: usize,
    pub stderr_queued_bytes: usize,
    pub native_error: Option<String>,
    pub control_queue_peak_bytes: usize,
    pub pipe_capacity_bytes: i32,
    pub writes: Vec<WriteObservation>,
}
