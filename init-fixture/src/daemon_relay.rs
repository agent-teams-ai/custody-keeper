//! Closed TEST relay: one original Create, unchanged wire bytes, no retries.
//! Held-request mode may deliver late; cold Pass may only observe late.
//! Local Unix controls qualify mechanics only; Docker needs the hosted join.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MESSAGE_LIMIT: usize = 65_536;
const HEADER_LIMIT: usize = 16_384;
const CONNECTION_LIMIT: usize = 8;
const REQUEST_LIMIT: usize = 4;
const LIFETIME: Duration = Duration::from_secs(30);
const IO_LIMIT: Duration = Duration::from_secs(3);
const COLD_RESPONSE_OBSERVATION: Duration = Duration::from_secs(8);

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Pass,
    HoldCreateRequest,
    HoldCreateResponse,
    HoldCreateResponseThenDeliver,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
enum CreateResponseObservationProfile {
    #[serde(rename = "cold_pass_8s")]
    ColdPass8s,
}

#[derive(Serialize)]
struct CreateResponseObservation {
    profile: CreateResponseObservationProfile,
    deadline_rule: &'static str,
    max_after_forward_ms: u64,
    relay_lifetime_deadline_monotonic_ms: u64,
    deadline_monotonic_ms: Option<u64>,
    late_read_started: bool,
    error: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    listen_socket: PathBuf,
    target_socket: PathBuf,
    evidence: PathBuf,
    mode: Mode,
    expected_create_path: String,
    create_response_observation: Option<CreateResponseObservationProfile>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
struct Peer {
    pid: u32,
    uid: u32,
    gid: u32,
    birth: u64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
struct SocketIdentity {
    path: PathBuf,
    device: u64,
    inode: u64,
    uid: u32,
    mode: u32,
}

#[derive(Serialize)]
struct Exchange {
    method: String,
    path: String,
    original_cli: Peer,
    target_peer: Peer,
    target_send_buffer: i32,
    request_bytes: usize,
    request_sha256: String,
    body_bytes: usize,
    body_sha256: String,
    forward_started: bool,
    forward_bytes: usize,
    forward_complete: bool,
    response_status: Option<u16>,
    response_bytes: usize,
    response_sha256: Option<String>,
    response_complete: bool,
    client_delivery_bytes: usize,
    client_delivery_complete: bool,
    client_delivery_error: Option<String>,
    connection_accepted_monotonic_ms: Option<u64>,
    request_complete_monotonic_ms: Option<u64>,
    forward_started_monotonic_ms: Option<u64>,
    forward_returned_monotonic_ms: Option<u64>,
    response_complete_monotonic_ms: Option<u64>,
    delivery_started_monotonic_ms: Option<u64>,
    delivery_returned_monotonic_ms: Option<u64>,
}

#[derive(Serialize)]
struct Report {
    schema: &'static str,
    mode: Mode,
    actor: Peer,
    boot_id: String,
    listen: SocketIdentity,
    target: SocketIdentity,
    expected_create_path: String,
    create_response_observation: Option<CreateResponseObservation>,
    started_monotonic_ms: u64,
    finished_monotonic_ms: Option<u64>,
    connections: usize,
    empty_connections: usize,
    requests: Vec<Exchange>,
    create_request_count: usize,
    create_forward_count: usize,
    create_forward_bytes: usize,
    create_forward_complete: bool,
    create_response_complete: bool,
    held_stage: Option<&'static str>,
    release_observed: bool,
    client_eof_before_release: Option<bool>,
    response_discarded: bool,
    completed: bool,
    error: Option<String>,
    socket_removed: bool,
    socket_cleanup_error: Option<String>,
    daemon_generation_qualified: bool,
    docker_qualified: bool,
}

fn error(message: &str) -> io::Error {
    io::Error::other(message)
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn monotonic_ms() -> io::Result<u64> {
    let mut time: libc::timespec = unsafe { std::mem::zeroed() };
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(
        u64::try_from(time.tv_sec).map_err(|_| error("negative_clock"))? * 1000
            + u64::try_from(time.tv_nsec).map_err(|_| error("negative_clock"))? / 1_000_000,
    )
}

fn bounded_file(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(error("regular_file_required"));
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(error("file_limit_exceeded"));
    }
    Ok(bytes)
}

fn birth(pid: u32) -> io::Result<u64> {
    let bytes = bounded_file(Path::new(&format!("/proc/{pid}/stat")), 8192)?;
    std::str::from_utf8(&bytes)
        .ok()
        .and_then(|text| text.rsplit_once(") "))
        .and_then(|(_, rest)| rest.split_whitespace().nth(19))
        .and_then(|field| field.parse().ok())
        .ok_or_else(|| error("original_peer_birth_unavailable"))
}

fn peer(stream: &UnixStream) -> io::Result<Peer> {
    let mut value: libc::ucred = unsafe { std::mem::zeroed() };
    let mut size = std::mem::size_of_val(&value) as libc::socklen_t;
    if unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut value as *mut libc::ucred).cast(),
            &mut size,
        )
    } != 0
        || size as usize != std::mem::size_of_val(&value)
    {
        return Err(io::Error::last_os_error());
    }
    let pid = u32::try_from(value.pid).map_err(|_| error("invalid_peer_pid"))?;
    Ok(Peer {
        pid,
        uid: value.uid,
        gid: value.gid,
        birth: birth(pid)?,
    })
}

fn private_directory(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if !path.is_absolute()
        || fs::canonicalize(path)? != path
        || !metadata.is_dir()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o777 != 0o700
    {
        return Err(error("canonical_owned_private_directory_required"));
    }
    Ok(())
}

fn socket_identity(path: &Path) -> io::Result<SocketIdentity> {
    let metadata = fs::symlink_metadata(path)?;
    if !path.is_absolute() || fs::canonicalize(path)? != path || !metadata.file_type().is_socket() {
        return Err(error("canonical_unix_socket_required"));
    }
    Ok(SocketIdentity {
        path: path.to_owned(),
        device: metadata.dev(),
        inode: metadata.ino(),
        uid: metadata.uid(),
        mode: metadata.mode() & 0o777,
    })
}

// Complete visibility without overwriting an existing barrier or diagnostic.
// This is process-crash-only TEST evidence, with no fsync/power-loss guarantee.
fn save_once(root: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let pending = root.join(format!(".{name}.pending"));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&pending)?;
    file.write_all(bytes)?;
    drop(file);
    fs::hard_link(&pending, root.join(name))?;
    fs::remove_file(pending)
}

fn save_json(root: &Path, name: &str, value: &impl Serialize) -> io::Result<()> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    save_once(root, name, &bytes)
}

struct BoundSocket {
    listener: Option<UnixListener>,
    identity: SocketIdentity,
    evidence: PathBuf,
    cleanup_attempted: bool,
}

impl BoundSocket {
    fn bind(config: &Config) -> io::Result<Self> {
        let listener = UnixListener::bind(&config.listen_socket)?;
        let identity = match socket_identity(&config.listen_socket) {
            Ok(identity) => identity,
            Err(value) => {
                // With no observed original inode, blind unlink could remove a
                // replacement. Retain explicit debt instead of inventing custody.
                let _ = save_json(
                    &config.evidence,
                    "relay-setup-debt.json",
                    &json!({
                        "listen_socket":config.listen_socket,"bound":true,"original_inode_observed":false,
                        "socket_removed":false,"error":value.to_string()
                    }),
                );
                return Err(error(&format!(
                    "bound_socket_identity_cleanup_debt: {value}"
                )));
            }
        };
        Ok(Self {
            listener: Some(listener),
            identity,
            evidence: config.evidence.clone(),
            cleanup_attempted: false,
        })
    }

    fn retire(&mut self) -> io::Result<()> {
        self.cleanup_attempted = true;
        let listener = self.listener.take();
        let observed = socket_identity(&self.identity.path)?;
        if observed.device != self.identity.device
            || observed.inode != self.identity.inode
            || observed.uid != self.identity.uid
        {
            return Err(error("relay_socket_replaced_cleanup_refused"));
        }
        let result = fs::remove_file(&self.identity.path);
        drop(listener);
        result
    }
}

impl Drop for BoundSocket {
    fn drop(&mut self) {
        if !self.cleanup_attempted {
            let result = self.retire();
            let _ = save_json(
                &self.evidence,
                "relay-setup-cleanup.json",
                &json!({
                    "listen":self.identity,"socket_removed":result.is_ok(),"error":result.err().map(|value|value.to_string())
                }),
            );
        }
    }
}

fn send_buffer(stream: &UnixStream) -> io::Result<i32> {
    let mut value = 0_i32;
    let mut size = std::mem::size_of_val(&value) as libc::socklen_t;
    if unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_SNDBUF,
            (&mut value as *mut i32).cast(),
            &mut size,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    if size as usize != std::mem::size_of_val(&value) || value <= 0 || value > 8192 {
        return Err(error("relay_send_buffer_profile"));
    }
    Ok(value)
}

fn wait(stream: &UnixStream, event: i16, deadline: Instant) -> io::Result<()> {
    loop {
        let left = deadline
            .checked_duration_since(Instant::now())
            .ok_or_else(|| error("relay_io_deadline"))?;
        let mut poll = libc::pollfd {
            fd: stream.as_raw_fd(),
            events: event,
            revents: 0,
        };
        let result = unsafe { libc::poll(&mut poll, 1, left.as_millis().clamp(1, 20) as i32) };
        if result > 0 {
            if poll.revents & libc::POLLNVAL != 0 {
                return Err(error("relay_invalid_descriptor"));
            }
            return Ok(());
        }
        if result < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return Err(io::Error::last_os_error());
        }
    }
}

fn connect(original: &SocketIdentity) -> io::Result<UnixStream> {
    if socket_identity(&original.path)? != *original {
        return Err(error("target_socket_changed"));
    }
    let mut address: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    let bytes = original.path.as_os_str().as_bytes();
    if bytes.len() >= address.sun_path.len() || bytes.contains(&0) {
        return Err(error("unix_socket_path_too_long_or_invalid"));
    }
    address.sun_family = libc::AF_UNIX as libc::sa_family_t;
    for (out, byte) in address.sun_path.iter_mut().zip(bytes) {
        *out = *byte as libc::c_char;
    }
    let raw = unsafe {
        libc::socket(
            libc::AF_UNIX,
            libc::SOCK_STREAM | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK,
            0,
        )
    };
    if raw < 0 {
        return Err(io::Error::last_os_error());
    }
    let stream = unsafe { UnixStream::from_raw_fd(raw) };
    let send_limit = 4096_i32;
    if unsafe {
        libc::setsockopt(
            raw,
            libc::SOL_SOCKET,
            libc::SO_SNDBUF,
            (&send_limit as *const i32).cast(),
            std::mem::size_of_val(&send_limit) as libc::socklen_t,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    // Linux reports socket-accounting bytes, not a precise payload capacity.
    send_buffer(&stream)?;
    // A full local backlog refuses this attempt. No reconnect/retry path exists.
    if unsafe {
        libc::connect(
            raw,
            (&address as *const libc::sockaddr_un).cast(),
            (std::mem::offset_of!(libc::sockaddr_un, sun_path) + bytes.len() + 1)
                as libc::socklen_t,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    if socket_identity(&original.path)? != *original {
        return Err(error("target_socket_changed_during_connect"));
    }
    Ok(stream)
}

#[derive(Clone, Copy)]
enum Framing {
    Request,
    Response { head: bool },
}

struct Header {
    first: String,
    bytes: usize,
    total: usize,
}

fn header(bytes: &[u8], framing: Framing) -> io::Result<Option<Header>> {
    let Some(end) = bytes.windows(4).position(|part| part == b"\r\n\r\n") else {
        if bytes.len() >= HEADER_LIMIT {
            return Err(error("relay_header_limit"));
        }
        return Ok(None);
    };
    let end = end + 4;
    if end > HEADER_LIMIT || !bytes[..end].is_ascii() {
        return Err(error("relay_header_profile"));
    }
    let text =
        std::str::from_utf8(&bytes[..end - 4]).map_err(|_| error("relay_header_encoding"))?;
    let mut lines = text.split("\r\n");
    let first = lines
        .next()
        .ok_or_else(|| error("relay_missing_start_line"))?;
    if first.len() > 4096 || first.bytes().any(|byte| byte.is_ascii_control()) {
        return Err(error("relay_start_line_profile"));
    }
    let mut length = None;
    let mut count = 0;
    for line in lines {
        count += 1;
        if count > 128 || line.len() > 4096 {
            return Err(error("relay_header_limit"));
        }
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| error("relay_header_syntax"))?;
        if name.is_empty()
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
            || value
                .bytes()
                .any(|byte| byte.is_ascii_control() && byte != b'\t')
        {
            return Err(error("relay_header_syntax"));
        }
        let name = name.to_ascii_lowercase();
        let value = value.trim_matches([' ', '\t']);
        if ["transfer-encoding", "expect", "upgrade", "trailer"].contains(&name.as_str()) {
            return Err(error("relay_unsupported_framing"));
        }
        if name == "content-length" {
            if length.is_some()
                || value.is_empty()
                || !value.bytes().all(|byte| byte.is_ascii_digit())
            {
                return Err(error("relay_ambiguous_content_length"));
            }
            length = Some(
                value
                    .parse::<usize>()
                    .map_err(|_| error("relay_content_length_limit"))?,
            );
        }
    }
    let body = match framing {
        Framing::Response { head: true } => 0,
        Framing::Response { head: false } => {
            length.ok_or_else(|| error("relay_content_length_required"))?
        }
        Framing::Request if first.starts_with("POST ") => {
            length.ok_or_else(|| error("relay_content_length_required"))?
        }
        Framing::Request => length.unwrap_or(0),
    };
    let total = end
        .checked_add(body)
        .filter(|size| *size <= MESSAGE_LIMIT)
        .ok_or_else(|| error("relay_message_limit"))?;
    Ok(Some(Header {
        first: first.to_owned(),
        bytes: end,
        total,
    }))
}

fn read_message(
    stream: &mut UnixStream,
    framing: Framing,
    deadline: Instant,
    bytes: &mut Vec<u8>,
) -> io::Result<Option<Header>> {
    loop {
        if Instant::now() >= deadline {
            return Err(error("relay_io_deadline"));
        }
        let parsed = header(bytes, framing)?;
        let bound = if let Some(ref value) = parsed {
            if bytes.len() > value.total {
                return Err(error("relay_pipelining_or_extra_body_refused"));
            }
            if bytes.len() == value.total {
                return Ok(parsed);
            }
            value.total
        } else {
            HEADER_LIMIT
        };
        let mut buffer = [0_u8; 4096];
        let limit = buffer.len().min(bound - bytes.len());
        match stream.read(&mut buffer[..limit]) {
            Ok(0) if bytes.is_empty() && matches!(framing, Framing::Request) => return Ok(None),
            Ok(0) => return Err(error("relay_incomplete_message_eof")),
            Ok(count) => bytes.extend_from_slice(&buffer[..count]),
            Err(value) if value.kind() == io::ErrorKind::WouldBlock => {
                wait(stream, libc::POLLIN, deadline)?
            }
            Err(value) if value.kind() == io::ErrorKind::Interrupted => (),
            Err(value) => return Err(value),
        }
    }
}

fn write_message(
    stream: &mut UnixStream,
    bytes: &[u8],
    sent: &mut usize,
    deadline: Instant,
) -> io::Result<()> {
    while *sent < bytes.len() {
        if Instant::now() >= deadline {
            return Err(error("relay_io_deadline"));
        }
        match stream.write(&bytes[*sent..]) {
            Ok(0) => return Err(error("relay_zero_write")),
            Ok(count) => *sent += count,
            Err(value) if value.kind() == io::ErrorKind::WouldBlock => {
                wait(stream, libc::POLLOUT, deadline)?
            }
            Err(value) if value.kind() == io::ErrorKind::Interrupted => (),
            Err(value) => return Err(value),
        }
    }
    Ok(())
}

fn retain_response(
    config: &Config,
    report: &mut Report,
    create: bool,
    response: &[u8],
    reply: io::Result<Option<Header>>,
) -> io::Result<()> {
    let exchange = report.requests.last_mut().expect("recorded request");
    exchange.response_bytes = response.len();
    exchange.response_complete_monotonic_ms = (create && matches!(&reply, Ok(Some(_))))
        .then(|| monotonic_ms().ok())
        .flatten();
    let retained = if create {
        save_once(
            &config.evidence,
            if reply.is_ok() {
                "original-response.bin"
            } else {
                "incomplete-response.bin"
            },
            response,
        )
    } else {
        Ok(())
    };
    let reply = reply?.ok_or_else(|| error("relay_missing_response"))?;
    let status: Vec<_> = reply.first.splitn(3, ' ').collect();
    if status.len() != 3 || !["HTTP/1.0", "HTTP/1.1"].contains(&status[0]) || status[1].len() != 3 {
        return Err(error("relay_response_line_profile"));
    }
    let code = status[1]
        .parse::<u16>()
        .map_err(|_| error("relay_response_status"))?;
    if !(200..=599).contains(&code) {
        return Err(error("relay_interim_or_upgrade_response_refused"));
    }
    exchange.response_status = Some(code);
    exchange.response_sha256 = Some(sha256(response));
    exchange.response_complete = true;
    retained?;
    if create {
        report.create_response_complete = true;
    }
    Ok(())
}

fn release(
    config: &Config,
    stream: &UnixStream,
    report: &mut Report,
    deadline: Instant,
) -> io::Result<()> {
    loop {
        if Instant::now() >= deadline {
            return Err(error("relay_lifetime_expired_at_barrier"));
        }
        let path = config.evidence.join("release");
        match bounded_file(&path, 8) {
            Ok(bytes) => {
                let metadata = fs::symlink_metadata(path)?;
                if bytes != b"release\n"
                    || metadata.uid() != unsafe { libc::geteuid() }
                    || metadata.mode() & 0o777 != 0o600
                {
                    return Err(error("relay_invalid_release"));
                }
                report.release_observed = true;
                let mut byte = 0_u8;
                let count = unsafe {
                    libc::recv(
                        stream.as_raw_fd(),
                        (&mut byte as *mut u8).cast(),
                        1,
                        libc::MSG_PEEK | libc::MSG_DONTWAIT,
                    )
                };
                report.client_eof_before_release = if count == 0 {
                    Some(true)
                } else if count < 0
                    && io::Error::last_os_error().kind() == io::ErrorKind::WouldBlock
                {
                    Some(false)
                } else if count > 0 {
                    return Err(error("relay_pipelining_refused_at_release"));
                } else {
                    None
                };
                return Ok(());
            }
            Err(value) if value.kind() == io::ErrorKind::NotFound => {
                std::thread::sleep(Duration::from_millis(2))
            }
            Err(value) => return Err(value),
        }
    }
}

fn hold(
    config: &Config,
    client: &UnixStream,
    report: &mut Report,
    deadline: Instant,
    stage: &'static str,
) -> io::Result<()> {
    report.held_stage = Some(stage);
    save_json(
        &config.evidence,
        "held.json",
        &json!({
            "schema":"keeper-test-relay-held-v1", "stage":stage,
            "held_monotonic_ms":monotonic_ms()?, "original_cli":report.requests.last().map(|request| &request.original_cli),
            "target":report.target, "request":report.requests.last(),
            "create_forward_count":report.create_forward_count,
            "create_forward_bytes":report.create_forward_bytes,
            "create_forward_complete":report.create_forward_complete,
            "create_response_complete":report.create_response_complete
        }),
    )?;
    release(config, client, report, deadline)
}

fn relay(
    config: &Config,
    listener: &UnixListener,
    report: &mut Report,
    deadline: Instant,
) -> io::Result<()> {
    let mut original_cli = None;
    let mut original_target_peer = None;
    loop {
        if Instant::now() >= deadline {
            return Err(error("relay_lifetime_expired"));
        }
        let (mut client, _) = match listener.accept() {
            Ok(value) => value,
            Err(value) if value.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(2));
                continue;
            }
            Err(value) if value.kind() == io::ErrorKind::Interrupted => continue,
            Err(value) => return Err(value),
        };
        let connection_accepted_ms = monotonic_ms().ok();
        report.connections += 1;
        if report.connections > CONNECTION_LIMIT {
            return Err(error("relay_connection_limit"));
        }
        client.set_nonblocking(true)?;
        let client_peer = peer(&client)?;
        if client_peer.uid != unsafe { libc::geteuid() } {
            return Err(error("relay_client_uid_mismatch"));
        }
        let mut target = None;
        let mut connection_requests = 0;
        loop {
            let mut request = Vec::new();
            let framing = match read_message(
                &mut client,
                Framing::Request,
                deadline.min(Instant::now() + IO_LIMIT),
                &mut request,
            ) {
                Ok(Some(value)) => value,
                Ok(None) => {
                    report.empty_connections += usize::from(connection_requests == 0);
                    break;
                }
                Err(value) => {
                    let _ = save_once(&config.evidence, "incomplete-request.bin", &request);
                    return Err(value);
                }
            };
            let request_complete_ms = monotonic_ms().ok();
            if report.requests.len() == REQUEST_LIMIT {
                return Err(error("relay_request_limit"));
            }
            let words: Vec<_> = framing.first.split(' ').collect();
            if words.len() != 3 || !["HTTP/1.0", "HTTP/1.1"].contains(&words[2]) {
                return Err(error("relay_request_line_profile"));
            }
            let (method, path) = (words[0], words[1]);
            let create = method == "POST" && path == config.expected_create_path;
            if !create
                && !(matches!(method, "HEAD" | "GET")
                    && path == "/_ping"
                    && framing.total == framing.bytes)
            {
                return Err(error("relay_unselected_request"));
            }
            if original_cli
                .as_ref()
                .is_some_and(|original| *original != client_peer)
            {
                return Err(error("relay_original_cli_changed"));
            }
            original_cli.get_or_insert(client_peer.clone());
            if target.is_none() {
                let stream = connect(&report.target)?;
                let observed = peer(&stream)?;
                if original_target_peer
                    .as_ref()
                    .is_some_and(|original| *original != observed)
                {
                    return Err(error("relay_target_peer_changed"));
                }
                original_target_peer.get_or_insert(observed);
                target = Some(stream);
            }
            connection_requests += 1;
            let target = target.as_mut().expect("target connected above");
            report.requests.push(Exchange {
                method: method.to_owned(),
                path: path.to_owned(),
                original_cli: client_peer.clone(),
                target_peer: original_target_peer
                    .as_ref()
                    .expect("observed target")
                    .clone(),
                target_send_buffer: send_buffer(target)?,
                request_bytes: request.len(),
                request_sha256: sha256(&request),
                body_bytes: request.len() - framing.bytes,
                body_sha256: sha256(&request[framing.bytes..]),
                forward_started: false,
                forward_bytes: 0,
                forward_complete: false,
                response_status: None,
                response_bytes: 0,
                response_sha256: None,
                response_complete: false,
                client_delivery_bytes: 0,
                client_delivery_complete: false,
                client_delivery_error: None,
                connection_accepted_monotonic_ms: create
                    .then_some(connection_accepted_ms)
                    .flatten(),
                request_complete_monotonic_ms: create.then_some(request_complete_ms).flatten(),
                forward_started_monotonic_ms: None,
                forward_returned_monotonic_ms: None,
                response_complete_monotonic_ms: None,
                delivery_started_monotonic_ms: None,
                delivery_returned_monotonic_ms: None,
            });
            if create {
                report.create_request_count += 1;
                save_once(&config.evidence, "original-request.bin", &request)?;
                if config.mode == Mode::HoldCreateRequest {
                    hold(config, &client, report, deadline, "before_create_forward")?;
                }
                report.create_forward_count += 1;
            }
            let exchange = report.requests.last_mut().expect("recorded request");
            exchange.forward_started = true;
            let observation_deadline = if create {
                report
                    .create_response_observation
                    .as_ref()
                    .map(|_| deadline.min(Instant::now() + COLD_RESPONSE_OBSERVATION))
            } else {
                None
            };
            exchange.forward_started_monotonic_ms = create.then(|| monotonic_ms().ok()).flatten();
            if let Some(observation) = report
                .create_response_observation
                .as_mut()
                .filter(|_| create)
            {
                observation.deadline_monotonic_ms = exchange
                    .forward_started_monotonic_ms
                    .and_then(|epoch| epoch.checked_add(observation.max_after_forward_ms))
                    .map(|until| until.min(observation.relay_lifetime_deadline_monotonic_ms));
            }
            let forwarded = write_message(
                target,
                &request,
                &mut exchange.forward_bytes,
                deadline.min(Instant::now() + IO_LIMIT),
            );
            exchange.forward_returned_monotonic_ms = create.then(|| monotonic_ms().ok()).flatten();
            if create {
                report.create_forward_bytes = exchange.forward_bytes;
                report.create_forward_complete = forwarded.is_ok();
            }
            forwarded?;
            exchange.forward_complete = true;
            let mut response = Vec::new();
            let mut reply = read_message(
                target,
                Framing::Response {
                    head: method == "HEAD",
                },
                deadline.min(Instant::now() + IO_LIMIT),
                &mut response,
            );
            let original_timeout = if let Some(until) = observation_deadline.filter(|_| {
                reply
                    .as_ref()
                    .is_err_and(|value| value.to_string() == "relay_io_deadline")
            }) {
                let original = reply.err();
                report
                    .create_response_observation
                    .as_mut()
                    .expect("selected above")
                    .late_read_started = true;
                // Observe only the already-forwarded request on this same socket.
                // Preserve partial response bytes and never reset the fixed bound.
                reply = read_message(
                    target,
                    Framing::Response { head: false },
                    until,
                    &mut response,
                );
                original
            } else {
                None
            };
            let retained = retain_response(config, report, create, &response, reply);
            if let Some(original) = original_timeout {
                report
                    .create_response_observation
                    .as_mut()
                    .expect("selected above")
                    .error = retained.as_ref().err().map(ToString::to_string);
                report.response_discarded = report.create_response_complete;
                // Neither a late response nor its diagnostic error replaces the
                // original I/O failure; no client write or delivery mark follows.
                return Err(original);
            }
            retained?;
            if create
                && matches!(
                    config.mode,
                    Mode::HoldCreateResponse | Mode::HoldCreateResponseThenDeliver
                )
            {
                hold(config, &client, report, deadline, "after_create_response")?;
                if config.mode == Mode::HoldCreateResponse {
                    report.response_discarded = true;
                    return Ok(());
                }
                // Explicit delayed-success TEST mode uses the same retained
                // reply and original socket. The normal delivery bound follows.
            }
            let exchange = report.requests.last_mut().expect("recorded request");
            exchange.delivery_started_monotonic_ms = create.then(|| monotonic_ms().ok()).flatten();
            let delivery = write_message(
                &mut client,
                &response,
                &mut exchange.client_delivery_bytes,
                deadline.min(Instant::now() + IO_LIMIT),
            );
            exchange.delivery_returned_monotonic_ms = create.then(|| monotonic_ms().ok()).flatten();
            exchange.client_delivery_complete = delivery.is_ok();
            if let Err(value) = delivery {
                exchange.client_delivery_error = Some(value.to_string());
                if !create
                    || config.mode != Mode::HoldCreateRequest
                    || !matches!(
                        value.kind(),
                        io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
                    )
                {
                    return Err(value);
                }
            }
            if create {
                return Ok(());
            }
        }
    }
}

pub fn run() -> io::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 || args[0] != "--config" {
        return Err(error("private_relay_config_required"));
    }
    let config: Config = serde_json::from_slice(&bounded_file(Path::new(&args[1]), 4096)?)?;
    if config.create_response_observation.is_some() && config.mode != Mode::Pass {
        return Err(error("cold_response_observation_requires_pass"));
    }
    private_directory(&config.evidence)?;
    private_directory(
        config
            .listen_socket
            .parent()
            .ok_or_else(|| error("socket_parent_required"))?,
    )?;
    if !config.listen_socket.is_absolute()
        || config.listen_socket.as_os_str().as_bytes().len() >= 108
    {
        return Err(error("short_absolute_unix_socket_path_required"));
    }
    let nonce = config
        .expected_create_path
        .strip_prefix("/v1.48/containers/create?name=custody-test-")
        .ok_or_else(|| error("exact_create_path_required"))?;
    if nonce.len() != 32
        || !nonce
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(error("exact_create_nonce_required"));
    }
    let target = socket_identity(&config.target_socket)?;
    let pid = std::process::id();
    let actor = Peer {
        pid,
        uid: unsafe { libc::geteuid() },
        gid: unsafe { libc::getegid() },
        birth: birth(pid)?,
    };
    let boot_id = String::from_utf8(bounded_file(
        Path::new("/proc/sys/kernel/random/boot_id"),
        128,
    )?)
    .map_err(|_| error("boot_id_encoding"))?
    .trim()
    .to_owned();
    let started_monotonic_ms = monotonic_ms()?;
    let started = Instant::now();
    let mut owned = BoundSocket::bind(&config)?;
    fs::set_permissions(&config.listen_socket, fs::Permissions::from_mode(0o600))?;
    let listener = owned.listener.as_ref().expect("bound listener");
    listener.set_nonblocking(true)?;
    let listen = socket_identity(&config.listen_socket)?;
    let mut report = Report {
        schema: "keeper-test-relay-v1",
        mode: config.mode,
        actor,
        boot_id,
        listen,
        target,
        expected_create_path: config.expected_create_path.clone(),
        create_response_observation: config.create_response_observation.map(|profile| {
            CreateResponseObservation {
                profile,
                deadline_rule: "min(original_forward_epoch + 8000ms, relay_lifetime)",
                max_after_forward_ms: COLD_RESPONSE_OBSERVATION.as_millis() as u64,
                relay_lifetime_deadline_monotonic_ms: started_monotonic_ms
                    + LIFETIME.as_millis() as u64,
                deadline_monotonic_ms: None,
                late_read_started: false,
                error: None,
            }
        }),
        started_monotonic_ms,
        finished_monotonic_ms: None,
        connections: 0,
        empty_connections: 0,
        requests: Vec::new(),
        create_request_count: 0,
        create_forward_count: 0,
        create_forward_bytes: 0,
        create_forward_complete: false,
        create_response_complete: false,
        held_stage: None,
        release_observed: false,
        client_eof_before_release: None,
        response_discarded: false,
        completed: false,
        error: None,
        socket_removed: false,
        socket_cleanup_error: None,
        daemon_generation_qualified: false,
        docker_qualified: false,
    };
    let ready: Value = json!({"schema":"keeper-test-relay-ready-v1", "actor":report.actor,"boot_id":report.boot_id,
        "listen":report.listen,"target":report.target,"mode":config.mode,"expected_create_path":config.expected_create_path,
        "create_response_observation":report.create_response_observation,
        "started_monotonic_ms":report.started_monotonic_ms,"limits":{"lifetime_ms":30000,"io_ms":3000,"message_bytes":MESSAGE_LIMIT,
        "header_bytes":HEADER_LIMIT,"connections":CONNECTION_LIMIT,"requests":REQUEST_LIMIT},"daemon_generation_qualified":false});
    let result = save_json(&config.evidence, "ready.json", &ready)
        .and_then(|()| relay(&config, listener, &mut report, started + LIFETIME));
    report.completed = result.is_ok();
    report.error = result.as_ref().err().map(ToString::to_string);
    report.finished_monotonic_ms = monotonic_ms().ok();
    let cleanup = owned.retire();
    report.socket_removed = cleanup.is_ok();
    report.socket_cleanup_error = cleanup.as_ref().err().map(ToString::to_string);
    let retained = save_json(&config.evidence, "relay-report.json", &report);
    result.and(cleanup).and(retained)
}
