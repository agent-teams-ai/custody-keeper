//! One bounded, explicitly dev-only handshake before any custody acquisition.
//! The inherited AF_UNIX descriptor is the existing TEST transport; this is not
//! production authentication or a replacement for the original journal lock.
use custody_init_fixture::control::Control;
use serde::Deserialize;
use serde_json::json;
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

pub const VERSION: u16 = 1;
const HELLO_LIMIT: usize = 4096;
const HELLO_BUDGET: Duration = Duration::from_secs(2);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Hello {
    kind: String,
    schema: String,
    versions: Vec<u16>,
    selection: String,
    profile: String,
    attempt: String,
    purpose: String,
    mode: String,
    configuration_sha256: String,
}

fn remaining(until: Instant) -> io::Result<()> {
    if Instant::now() >= until {
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "client_hello_deadline",
        ))
    } else {
        Ok(())
    }
}

fn read_hello(control: &mut Control, until: Instant) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(512);
    loop {
        remaining(until)?;
        let mut byte = [0];
        // Read exactly the hello. Pipelined command bytes stay in the original
        // kernel stream and are validated by the negotiated request envelope.
        match control.read(&mut byte) {
            Ok(0) => return Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
            Ok(_) => {
                bytes.push(byte[0]);
                if byte[0] == b'\n' {
                    return Ok(bytes);
                }
                if bytes.len() >= HELLO_LIMIT {
                    return Err(io::Error::other("client_hello_frame_limit"));
                }
            }
            Err(error) if super::io::transient(&error) => {
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(error) => return Err(error),
        }
    }
}

fn write_ack(control: &mut Control, bytes: &[u8], until: Instant) -> io::Result<()> {
    let mut offset = 0;
    while offset < bytes.len() {
        remaining(until)?;
        match control.write(&bytes[offset..]) {
            Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
            Ok(count) => offset += count,
            Err(error) if super::io::transient(&error) => {
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(error) => return Err(error),
        }
    }
    remaining(until)?;
    control.flush()
}

pub fn negotiate(
    control: &mut Control,
    attempt: &str,
    recovery: bool,
    configuration_sha256: &str,
) -> io::Result<()> {
    let until = Instant::now() + HELLO_BUDGET;
    let bytes = read_hello(control, until)?;
    let hello: Hello =
        serde_json::from_slice(&bytes).map_err(|_| io::Error::other("invalid_client_hello"))?;
    let mode = if recovery {
        "cleanup_only_recovery"
    } else {
        "create_new"
    };
    if hello.kind != "keeper_client_hello"
        || hello.schema != "custody-keeper-client-fixture"
        || hello.selection != "development-fixture"
        || hello.profile != "closed-native-keeper-test-v2"
        || hello.attempt != attempt
        || hello.purpose != "synthetic-workload"
        || hello.mode != mode
        || hello.configuration_sha256 != configuration_sha256
        || hello.versions.is_empty()
        || hello.versions.len() > 8
        || !hello.versions.contains(&VERSION)
        || hello
            .versions
            .iter()
            .enumerate()
            .any(|(index, value)| hello.versions[..index].contains(value))
    {
        return Err(io::Error::other("client_hello_identity_or_version_refused"));
    }
    let mut ack = serde_json::to_vec(&json!({
        "kind":"keeper_client_hello_ack",
        "schema":"custody-keeper-client-fixture",
        "protocol_version":VERSION,
        "selection":"development-fixture",
        "profile":"closed-native-keeper-test-v2",
        "attempt":attempt,
        "purpose":"synthetic-workload",
        "mode":mode,
        "configuration_sha256":configuration_sha256,
    }))?;
    ack.push(b'\n');
    write_ack(control, &ack, until)
}
