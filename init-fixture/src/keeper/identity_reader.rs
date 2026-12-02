//! Read-only Engine ID probe. Curl owns HTTP framing; lifecycle stays on the
//! reviewed Docker CLI. No plugin metadata, public API, or hermetic tool claim.
use super::io as bounded;
use serde::Deserialize;
use serde_json::json;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

#[derive(Deserialize)]
struct EngineInfo {
    #[serde(rename = "ID")]
    id: String,
}

fn engine_id(body: &[u8], status_marker: &[u8]) -> io::Result<String> {
    if status_marker != b"CUSTODY_HTTP_STATUS=200\n" {
        return Err(io::Error::other("engine_info_http_200_required"));
    }
    let info: EngineInfo = serde_json::from_slice(body)?;
    if info.id.is_empty()
        || info.id.len() > 128
        || info.id.bytes().any(|byte| byte.is_ascii_control())
    {
        return Err(io::Error::other("invalid_engine_identity"));
    }
    Ok(info.id)
}

pub struct IdentityReader {
    executable: PathBuf,
}

impl IdentityReader {
    pub fn open(executable: &Path, evidence: &Path) -> io::Result<Self> {
        let executable = fs::canonicalize(executable)?;
        if !fs::metadata(&executable)?.is_file() {
            return Err(io::Error::other("curl_executable_required"));
        }
        let mut version = Command::new(&executable);
        version.env_clear().args(["-q", "--version"]);
        let (status, output, errors) = bounded::capture(version, Duration::from_secs(3))?;
        let version_text =
            std::str::from_utf8(&output).map_err(|_| io::Error::other("invalid_curl_version"))?;
        if !status.success()
            || !errors.is_empty()
            || !version_text.starts_with("curl ")
            || !version_text
                .lines()
                .next()
                .is_some_and(|line| line.contains("libcurl/"))
            || !version_text.lines().any(|line| {
                line.starts_with("Features:")
                    && line.split_whitespace().any(|word| word == "UnixSockets")
            })
        {
            return Err(io::Error::other("curl_unix_sockets_profile_required"));
        }
        let mut digest = Command::new("/usr/bin/sha256sum");
        digest.env_clear().arg("--").arg(&executable);
        let (digest_status, digest_output, digest_error) =
            bounded::capture(digest, Duration::from_secs(3))?;
        let digest_text = std::str::from_utf8(&digest_output)
            .map_err(|_| io::Error::other("invalid_curl_digest"))?;
        let hash = digest_text.split_whitespace().next().unwrap_or("");
        if !digest_status.success()
            || !digest_error.is_empty()
            || hash.len() != 64
            || !hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(io::Error::other("curl_digest_unavailable"));
        }
        let first_line = version_text.lines().next().expect("checked version header");
        let curl_version = first_line
            .split_whitespace()
            .nth(1)
            .ok_or_else(|| io::Error::other("missing_curl_version"))?;
        let libcurl_version = first_line
            .split_whitespace()
            .find_map(|word| word.strip_prefix("libcurl/"))
            .ok_or_else(|| io::Error::other("missing_libcurl_version"))?;
        let record = json!({"kind":"curl_engine_identity_reader","executable":executable,"sha256":hash,
            "version_output":version_text,"curl_version":curl_version,"libcurl_version":libcurl_version,
            "unix_sockets":true,"http_api":"1.48","endpoint_path":"/info",
            "owner_timeout_ms":3000,"body_limit_bytes":65536,"http_status_required":200,
            "hermetic_dynamic_library_closure":false,"docker_lifecycle_carrier":"unchanged_cli"});
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(evidence.join("identity-reader.json"))?;
        file.write_all(&serde_json::to_vec_pretty(&record)?)?;
        file.write_all(b"\n")?;
        Ok(Self { executable })
    }

    pub fn read(&self, original_socket: &Path) -> io::Result<String> {
        let mut command = Command::new(&self.executable);
        command
            .env_clear()
            .args([
                "-q",
                "--silent",
                "--show-error",
                "--fail",
                "--proxy",
                "",
                "--noproxy",
                "*",
                "--proto",
                "=http",
                "--http1.1",
                "--retry",
                "0",
                "--no-location",
                "--max-filesize",
                "65536",
                "--unix-socket",
            ])
            .arg(original_socket)
            .args([
                "--write-out",
                "%{stderr}CUSTODY_HTTP_STATUS=%{http_code}\n",
                "--url",
                "http://localhost/v1.48/info",
            ]);
        let (status, body, marker) = bounded::capture(command, Duration::from_secs(3))
            .map_err(|error| io::Error::new(error.kind(), format!("curl_engine_info: {error}")))?;
        if !status.success() {
            return Err(io::Error::other(format!(
                "curl_engine_info status={status} body_bytes={} stderr_excerpt={}",
                body.len(),
                String::from_utf8_lossy(&marker[..marker.len().min(4096)])
            )));
        }
        // Capture returns only after original exit AND both EOFs. Parse only
        // then; complete JSON and HTTP200 are independent of curl exit zero.
        engine_id(&body, &marker)
    }
}

#[cfg(test)]
mod tests {
    use super::engine_id;

    #[test]
    fn complete_http_200_engine_identity_accepts_and_all_ambiguous_replies_refuse() {
        assert_eq!(
            engine_id(
                br#"{"ID":"actual-engine","extra":true}"#,
                b"CUSTODY_HTTP_STATUS=200\n"
            )
            .unwrap(),
            "actual-engine"
        );
        for marker in [
            b"CUSTODY_HTTP_STATUS=302\n".as_slice(),
            b"CUSTODY_HTTP_STATUS=500\n",
            b"",
            b"CUSTODY_HTTP_STATUS=200\nCUSTODY_HTTP_STATUS=302\n",
        ] {
            assert!(engine_id(br#"{"ID":"actual-engine"}"#, marker).is_err());
        }
        for body in [
            br#"{"ID":"unfinished""#.as_slice(),
            br#"{"ID":""}"#,
            br#"{"ID":42}"#,
            br#"{"ID":"one","ID":"two"}"#,
            br#"{"ID":"line\nbreak"}"#,
            br#"[]"#,
        ] {
            assert!(engine_id(body, b"CUSTODY_HTTP_STATUS=200\n").is_err());
        }
        let oversized = format!("{{\"ID\":\"{}\"}}", "x".repeat(129));
        assert!(engine_id(oversized.as_bytes(), b"CUSTODY_HTTP_STATUS=200\n").is_err());
    }
}
