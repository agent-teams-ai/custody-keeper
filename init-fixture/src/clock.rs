//! Same-boot CLOCK_MONOTONIC TEST deadline. No suspend or wall-time guarantee.
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Deadline {
    pub clock: String,
    pub boot_id: String,
    pub time_namespace: String,
    pub expires_ms: u64,
}

pub fn now_ms() -> io::Result<u64> {
    let mut time: libc::timespec = unsafe { std::mem::zeroed() };
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) } < 0 {
        return Err(io::Error::last_os_error());
    }
    let seconds =
        u64::try_from(time.tv_sec).map_err(|_| io::Error::other("negative_monotonic_time"))?;
    let nanos =
        u64::try_from(time.tv_nsec).map_err(|_| io::Error::other("negative_monotonic_time"))?;
    seconds
        .checked_mul(1000)
        .and_then(|value| value.checked_add(nanos / 1_000_000))
        .ok_or_else(|| io::Error::other("monotonic_time_overflow"))
}

pub fn boot_id() -> io::Result<String> {
    let value = std::fs::read_to_string("/proc/sys/kernel/random/boot_id")?;
    let value = value.trim();
    if value.len() != 36 || !value.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        return Err(io::Error::other("invalid_boot_identity"));
    }
    Ok(value.to_owned())
}

pub fn time_namespace() -> io::Result<String> {
    let value = std::fs::read_link("/proc/self/ns/time")?;
    let value = value
        .to_str()
        .ok_or_else(|| io::Error::other("invalid_time_namespace"))?;
    if !value.starts_with("time:[") || !value.ends_with(']') || value.len() > 64 {
        return Err(io::Error::other("invalid_time_namespace"));
    }
    Ok(value.to_owned())
}

impl Deadline {
    pub fn remaining(&self, boot: &str) -> io::Result<u64> {
        if self.clock != "CLOCK_MONOTONIC"
            || self.boot_id != boot
            || self.time_namespace != time_namespace()?
        {
            return Err(io::Error::other("clock_identity_mismatch"));
        }
        self.expires_ms
            .checked_sub(now_ms()?)
            .ok_or_else(|| io::Error::other("original_deadline_expired"))
    }
}
