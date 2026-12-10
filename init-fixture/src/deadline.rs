//! Closed serialized deadline data; clock observations remain in `clock`.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Deadline {
    pub clock: String,
    pub boot_id: String,
    pub time_namespace: String,
    pub expires_ms: u64,
}
