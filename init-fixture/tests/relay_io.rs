//! Literal Unix I/O controls for the private fault actor, not Docker E2E.
#![cfg(target_os = "linux")]
use serde_json::{Value, json};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

const CREATE_PATH: &str =
    "/v1.48/containers/create?name=custody-test-0123456789abcdef0123456789abcdef";
const PING: &[u8] =
    b"HEAD /_ping HTTP/1.1\r\nHost: docker\r\nUser-Agent: literal-unix-control\r\n\r\n";
const PING_REPLY: &[u8] = b"HTTP/1.1 200 OK\r\nApi-Version: 1.48\r\nContent-Length: 2\r\n\r\n";
const BODY: &[u8] = b"{\"Image\":\"sha256:literal-control\",\"Cmd\":[\"fixture\"]}\n";
const REPLY: &[u8] = b"HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nContent-Length: 33\r\nX-Origin: independent-control\r\n\r\n{\"Id\":\"literal\",\"Warnings\":null}\n";

fn request(body: &[u8]) -> Vec<u8> {
    let mut bytes = format!("POST {CREATE_PATH} HTTP/1.1\r\nHost: docker\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n", body.len()).into_bytes();
    bytes.extend_from_slice(body);
    bytes
}

fn private(path: &Path) {
    fs::create_dir(path).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn wait_for<T>(mut action: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if let Some(value) = action() {
            return value;
        }
        assert!(Instant::now() < deadline, "bounded control wait expired");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn accept(listener: &UnixListener) -> UnixStream {
    let stream = wait_for(|| match listener.accept() {
        Ok((stream, _)) => Some(stream),
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => None,
        Err(error) => panic!("independent target accept: {error}"),
    });
    stream
        .set_read_timeout(Some(Duration::from_secs(4)))
        .unwrap();
    stream
        .set_write_timeout(Some(Duration::from_secs(4)))
        .unwrap();
    stream
}

fn no_target_connection(listener: &UnixListener) {
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

fn literal_read(stream: &mut UnixStream, expected: &[u8]) {
    let mut bytes = vec![0; expected.len()];
    stream.read_exact(&mut bytes).unwrap();
    assert_eq!(bytes, expected, "original bytes changed");
}

struct Fixture {
    case: String,
    evidence: PathBuf,
    target: UnixListener,
    child: Option<Child>,
    root: OwnedRoot,
}

struct OwnedRoot(PathBuf);

impl OwnedRoot {
    fn new(path: PathBuf) -> Self {
        fs::create_dir(&path).unwrap();
        let root = Self(path);
        fs::set_permissions(&root.0, fs::Permissions::from_mode(0o700)).unwrap();
        root
    }
}

impl std::ops::Deref for OwnedRoot {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for OwnedRoot {
    fn drop(&mut self) {
        let result = fs::remove_dir_all(&self.0);
        eprintln!(
            "RELAY_ROOT_CLEANUP path={} removed={} error={:?}",
            self.0.display(),
            result.is_ok(),
            result.as_ref().err()
        );
        if !std::thread::panicking() {
            assert!(result.is_ok(), "local control root cleanup failed");
        }
    }
}

impl Fixture {
    fn start(case: &str, mode: &str, preexisting_ready: bool) -> Self {
        Self::start_with_observer(case, mode, preexisting_ready, false)
    }

    fn start_with_observer(
        case: &str,
        mode: &str,
        preexisting_ready: bool,
        cold_observer: bool,
    ) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let root = OwnedRoot::new(std::env::temp_dir().join(format!(
            "cr-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        )));
        let evidence = if let Some(path) = std::env::var_os("CUSTODY_RELAY_EVIDENCE") {
            PathBuf::from(path).join(case)
        } else {
            root.join("evidence")
        };
        private(&evidence);
        let target = UnixListener::bind(root.join("target.sock")).unwrap();
        target.set_nonblocking(true).unwrap();
        let config = root.join("config.json");
        let mut configured = json!({
            "listen_socket":root.join("relay.sock"),"target_socket":root.join("target.sock"),
            "evidence":evidence,"mode":mode,"expected_create_path":CREATE_PATH
        });
        if cold_observer {
            configured["create_response_observation"] = json!("cold_pass_8s");
        }
        fs::write(&config, serde_json::to_vec(&configured).unwrap()).unwrap();
        fs::set_permissions(&config, fs::Permissions::from_mode(0o600)).unwrap();
        if preexisting_ready {
            fs::write(evidence.join("ready.json"), b"original-evidence\n").unwrap();
        }
        let child = Command::new(env!("CARGO_BIN_EXE_custody-daemon-relay-fixture"))
            .arg("--config")
            .arg(&config)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(File::create(evidence.join("stderr.log")).unwrap())
            .spawn()
            .unwrap();
        let mut fixture = Self {
            case: case.to_owned(),
            root,
            evidence,
            target,
            child: Some(child),
        };
        if !preexisting_ready {
            let ready = fixture.json("ready.json");
            assert_eq!(ready["actor"]["pid"], fixture.child.as_ref().unwrap().id());
            assert_eq!(ready["limits"]["lifetime_ms"], 30_000);
            assert_eq!(ready["daemon_generation_qualified"], false);
            assert_ne!(ready["listen"]["path"], ready["target"]["path"]);
            let observation = &ready["create_response_observation"];
            if cold_observer {
                assert_eq!(ready["limits"]["io_ms"], 3000);
                assert_eq!(observation["profile"], "cold_pass_8s");
                assert_eq!(observation["max_after_forward_ms"], 8000);
                assert_eq!(
                    observation["relay_lifetime_deadline_monotonic_ms"],
                    ready["started_monotonic_ms"].as_u64().unwrap() + 30_000
                );
                assert!(observation["deadline_monotonic_ms"].is_null());
            } else {
                assert!(observation.is_null());
            }
        }
        fixture
    }

    fn json(&mut self, name: &str) -> Value {
        wait_for(|| match fs::read(self.evidence.join(name)) {
            Ok(bytes) => Some(serde_json::from_slice(&bytes).unwrap()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if let Some(status) = self.child.as_mut().unwrap().try_wait().unwrap() {
                    panic!(
                        "relay exited {status} before {name}: {}",
                        fs::read_to_string(self.evidence.join("stderr.log")).unwrap()
                    );
                }
                None
            }
            Err(error) => panic!("read original evidence: {error}"),
        })
    }

    fn client(&self) -> UnixStream {
        let stream = UnixStream::connect(self.root.join("relay.sock")).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        stream
    }

    fn release(&self) {
        let path = self.evidence.join("release.pending");
        fs::write(&path, b"release\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        fs::rename(path, self.evidence.join("release")).unwrap();
    }

    fn finish(&mut self, success: bool) -> Value {
        let status = wait_for(|| self.child.as_mut().unwrap().try_wait().unwrap());
        self.child.take();
        assert_eq!(
            status.success(),
            success,
            "{}",
            fs::read_to_string(self.evidence.join("stderr.log")).unwrap()
        );
        let report: Value =
            serde_json::from_slice(&fs::read(self.evidence.join("relay-report.json")).unwrap())
                .unwrap();
        assert_eq!(report["daemon_generation_qualified"], false);
        assert_eq!(report["docker_qualified"], false);
        println!(
            "RELAY_CONTROL {}",
            json!({"case":self.case,"status":status.code(),"report":report})
        );
        report
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

const PHASES: [&str; 7] = [
    "connection_accepted_monotonic_ms",
    "request_complete_monotonic_ms",
    "forward_started_monotonic_ms",
    "forward_returned_monotonic_ms",
    "response_complete_monotonic_ms",
    "delivery_started_monotonic_ms",
    "delivery_returned_monotonic_ms",
];

fn phase_order(report: &Value, present: usize) {
    let requests = report["requests"].as_array().unwrap();
    let create = requests
        .iter()
        .find(|request| request["method"] == "POST")
        .unwrap();
    let mut previous = report["started_monotonic_ms"].as_u64().unwrap();
    let finished = report["finished_monotonic_ms"].as_u64().unwrap();
    for (index, name) in PHASES.iter().enumerate() {
        if index < present {
            let observed = create[*name].as_u64().unwrap();
            assert!(
                previous <= observed && observed <= finished,
                "{name}: {report}"
            );
            previous = observed;
        } else {
            assert!(create[*name].is_null(), "{name}: {report}");
        }
    }
    for ping in requests
        .iter()
        .filter(|request| request["method"] != "POST")
    {
        assert!(PHASES.iter().all(|name| ping[*name].is_null()));
    }
}

#[test]
fn paired_passthrough_keeps_original_messages_and_empty_probes() {
    paired_pass_control("paired-pass", false);
    paired_pass_control("cold-timely-response", true);
}

fn paired_pass_control(case: &str, cold_observer: bool) {
    let mut fixture = Fixture::start_with_observer(case, "pass", false, cold_observer);
    drop(fixture.client());
    let listener = fixture.target.try_clone().unwrap();
    let create = request(BODY);
    let expected = create.clone();
    let server = std::thread::spawn(move || {
        let mut stream = accept(&listener);
        literal_read(&mut stream, PING);
        stream.write_all(PING_REPLY).unwrap();
        literal_read(&mut stream, &expected);
        stream.write_all(REPLY).unwrap();
        assert_eq!(stream.read(&mut [0_u8; 1]).unwrap(), 0);
    });
    let mut client = fixture.client();
    client.write_all(&PING[..9]).unwrap();
    client.write_all(&PING[9..]).unwrap();
    literal_read(&mut client, PING_REPLY);
    for part in create.chunks(37) {
        client.write_all(part).unwrap();
    }
    literal_read(&mut client, REPLY);
    assert_eq!(client.read(&mut [0_u8; 1]).unwrap(), 0);
    server.join().unwrap();
    let report = fixture.finish(true);
    phase_order(&report, 7);
    if cold_observer {
        assert_eq!(
            report["create_response_observation"]["late_read_started"],
            false
        );
        assert!(report["create_response_observation"]["error"].is_null());
    }
    assert_eq!(report["empty_connections"], 1);
    assert_eq!(report["requests"].as_array().unwrap().len(), 2);
    assert_eq!(report["create_forward_count"], 1);
    assert_eq!(report["create_forward_bytes"], create.len());
    assert_eq!(report["requests"][1]["client_delivery_complete"], true);
    assert_eq!(
        fs::read(fixture.evidence.join("original-request.bin")).unwrap(),
        create
    );
    assert_eq!(
        fs::read(fixture.evidence.join("original-response.bin")).unwrap(),
        REPLY
    );
    assert_eq!(report["socket_removed"], true);
    assert!(!fixture.root.join("relay.sock").exists());
    no_target_connection(&fixture.target);
}

#[test]
fn cold_observer_retains_late_reply_without_delivery_or_replay() {
    let mut fixture = Fixture::start_with_observer("cold-late-response", "pass", false, true);
    let create = request(BODY);
    let expected = create.clone();
    let listener = fixture.target.try_clone().unwrap();
    let server = std::thread::spawn(move || {
        let mut target = accept(&listener);
        literal_read(&mut target, &expected);
        // A partial original reply must survive the original 3s read timeout.
        let split = REPLY.len() - 5;
        target.write_all(&REPLY[..split]).unwrap();
        std::thread::sleep(Duration::from_millis(3500));
        target.write_all(&REPLY[split..]).unwrap();
        assert_eq!(target.read(&mut [0_u8; 1]).unwrap(), 0);
    });
    let mut client = fixture.client();
    client
        .set_read_timeout(Some(Duration::from_secs(8)))
        .unwrap();
    client.write_all(&create).unwrap();
    // Keep the client open: EOF with zero bytes proves no late reply delivery.
    assert_eq!(client.read(&mut [0_u8; 1]).unwrap(), 0);
    server.join().unwrap();
    let report = fixture.finish(false);
    phase_order(&report, 5);
    let exchange = &report["requests"][0];
    let observation = &report["create_response_observation"];
    let forward = exchange["forward_started_monotonic_ms"].as_u64().unwrap();
    let response = exchange["response_complete_monotonic_ms"].as_u64().unwrap();
    let lifetime = observation["relay_lifetime_deadline_monotonic_ms"]
        .as_u64()
        .unwrap();
    assert_eq!(
        observation["deadline_monotonic_ms"],
        (forward + 8000).min(lifetime)
    );
    assert!(response >= forward + 3000);
    assert!(response <= observation["deadline_monotonic_ms"].as_u64().unwrap());
    assert_eq!(observation["late_read_started"], true);
    assert!(observation["error"].is_null());
    assert_eq!(report["error"], "relay_io_deadline");
    assert_eq!(report["completed"], false);
    assert_eq!(report["response_discarded"], true);
    assert_eq!(report["create_forward_count"], 1);
    assert_eq!(report["create_forward_bytes"], create.len());
    assert_eq!(report["create_response_complete"], true);
    assert_eq!(exchange["response_status"], 201);
    assert_eq!(exchange["client_delivery_bytes"], 0);
    assert_eq!(exchange["client_delivery_complete"], false);
    assert_eq!(
        fs::read(fixture.evidence.join("original-request.bin")).unwrap(),
        create
    );
    assert_eq!(
        fs::read(fixture.evidence.join("original-response.bin")).unwrap(),
        REPLY
    );
    assert_eq!(report["socket_removed"], true);
    no_target_connection(&fixture.target);
}

struct OriginalClient {
    pid: libc::pid_t,
    pidfd: OwnedFd,
    reaped: bool,
}

impl OriginalClient {
    fn spawn(fixture: &Fixture, request: &[u8]) -> Self {
        let mut address: libc::sockaddr_un = unsafe { std::mem::zeroed() };
        address.sun_family = libc::AF_UNIX as libc::sa_family_t;
        let path = fixture.root.join("relay.sock");
        let bytes = path.as_os_str().as_bytes();
        for (out, byte) in address.sun_path.iter_mut().zip(bytes) {
            *out = *byte as libc::c_char;
        }
        let length = (std::mem::offset_of!(libc::sockaddr_un, sun_path) + bytes.len() + 1)
            as libc::socklen_t;
        let pid = unsafe { libc::fork() };
        assert!(pid >= 0);
        if pid == 0 {
            // After fork: stack/prepared memory and async-signal-safe libc only.
            // The separate main TEST process is retained until actual waitpid.
            unsafe {
                libc::close(fixture.target.as_raw_fd());
                let socket = libc::socket(libc::AF_UNIX, libc::SOCK_STREAM | libc::SOCK_CLOEXEC, 0);
                if socket < 0
                    || libc::connect(
                        socket,
                        (&address as *const libc::sockaddr_un).cast(),
                        length,
                    ) != 0
                {
                    libc::_exit(90);
                }
                let mut sent = 0;
                while sent < request.len() {
                    let count = libc::write(
                        socket,
                        request.as_ptr().add(sent).cast(),
                        request.len() - sent,
                    );
                    if count > 0 {
                        sent += count as usize;
                    } else if count < 0 && *libc::__errno_location() == libc::EINTR {
                        continue;
                    } else {
                        libc::_exit(91);
                    }
                }
                loop {
                    libc::pause();
                }
            }
        }
        let raw = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
        assert!(raw >= 0);
        Self {
            pid,
            pidfd: unsafe { OwnedFd::from_raw_fd(raw as i32) },
            reaped: false,
        }
    }

    fn kill_and_reap(&mut self) {
        assert_eq!(
            unsafe {
                libc::syscall(
                    libc::SYS_pidfd_send_signal,
                    self.pidfd.as_raw_fd(),
                    libc::SIGKILL,
                    std::ptr::null::<libc::siginfo_t>(),
                    0,
                )
            },
            0
        );
        let status = wait_for(|| {
            let mut status = 0;
            let result = unsafe { libc::waitpid(self.pid, &mut status, libc::WNOHANG) };
            assert!(result >= 0);
            (result == self.pid).then_some(status)
        });
        self.reaped = true;
        assert!(libc::WIFSIGNALED(status));
        assert_eq!(libc::WTERMSIG(status), libc::SIGKILL);
    }
}

impl Drop for OriginalClient {
    fn drop(&mut self) {
        if !self.reaped {
            unsafe {
                libc::syscall(
                    libc::SYS_pidfd_send_signal,
                    self.pidfd.as_raw_fd(),
                    libc::SIGKILL,
                    std::ptr::null::<libc::siginfo_t>(),
                    0,
                );
                libc::waitpid(self.pid, std::ptr::null_mut(), 0);
            }
        }
    }
}

#[test]
fn held_original_request_forwards_once_after_original_client_is_dead() {
    let mut fixture = Fixture::start("late-original-request", "hold_create_request", false);
    let create = request(BODY);
    let mut original = OriginalClient::spawn(&fixture, &create);
    let mut target = accept(&fixture.target);
    target.set_nonblocking(true).unwrap();
    let held = fixture.json("held.json");
    assert_eq!(held["stage"], "before_create_forward");
    assert_eq!(held["original_cli"]["pid"], original.pid);
    assert_eq!(held["create_forward_count"], 0);
    assert_eq!(
        target.read(&mut [0_u8; 1]).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    original.kill_and_reap();
    assert_eq!(
        target.read(&mut [0_u8; 1]).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    target.set_nonblocking(false).unwrap();
    let expected = create.clone();
    let server = std::thread::spawn(move || {
        literal_read(&mut target, &expected);
        target.write_all(REPLY).unwrap();
        assert_eq!(target.read(&mut [0_u8; 1]).unwrap(), 0);
    });
    fixture.release();
    server.join().unwrap();
    let report = fixture.finish(true);
    phase_order(&report, 7);
    assert_eq!(report["client_eof_before_release"], true);
    assert_eq!(report["create_forward_count"], 1);
    assert_eq!(report["create_forward_complete"], true);
    assert_eq!(report["create_response_complete"], true);
    assert_eq!(report["requests"][0]["client_delivery_complete"], false);
    assert_eq!(report["requests"][0]["client_delivery_bytes"], 0);
    assert_eq!(
        fs::read(fixture.evidence.join("original-request.bin")).unwrap(),
        create
    );
    assert_eq!(
        fs::read(fixture.evidence.join("original-response.bin")).unwrap(),
        REPLY
    );
    no_target_connection(&fixture.target);
}

#[test]
fn actual_response_is_held_and_discarded_without_synthetic_reply() {
    let mut fixture = Fixture::start("held-original-response", "hold_create_response", false);
    let create = request(BODY);
    let listener = fixture.target.try_clone().unwrap();
    let server = std::thread::spawn(move || {
        let mut target = accept(&listener);
        literal_read(&mut target, &create);
        target.write_all(REPLY).unwrap();
        assert_eq!(target.read(&mut [0_u8; 1]).unwrap(), 0);
    });
    let mut client = fixture.client();
    client.write_all(&request(BODY)).unwrap();
    let held = fixture.json("held.json");
    assert_eq!(held["stage"], "after_create_response");
    assert_eq!(held["create_forward_count"], 1);
    assert_eq!(held["create_response_complete"], true);
    assert_eq!(
        fs::read(fixture.evidence.join("original-response.bin")).unwrap(),
        REPLY
    );
    client.set_nonblocking(true).unwrap();
    assert_eq!(
        client.read(&mut [0_u8; 1]).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    client.set_nonblocking(false).unwrap();
    fixture.release();
    assert_eq!(client.read(&mut [0_u8; 1]).unwrap(), 0);
    server.join().unwrap();
    let report = fixture.finish(true);
    phase_order(&report, 5);
    assert_eq!(report["response_discarded"], true);
    assert_eq!(report["requests"][0]["client_delivery_bytes"], 0);
    no_target_connection(&fixture.target);
}

#[test]
fn unsupported_and_partial_requests_never_reach_the_target() {
    let requests = [
        format!(
            "POST {CREATE_PATH} HTTP/1.1\r\nContent-Length: 2\r\nContent-Length: 2\r\n\r\n{{}}"
        ),
        format!("POST {CREATE_PATH} HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n"),
        format!("POST {CREATE_PATH} HTTP/1.1\r\nContent-Length: 65536\r\n\r\n"),
        format!("POST {CREATE_PATH} HTTP/1.1\r\nContent-Length: 10\r\n\r\n{{}}"),
        "POST /v1.48/containers/create?name=unselected HTTP/1.1\r\nContent-Length: 2\r\n\r\n{}"
            .to_owned(),
        format!("HEAD /_ping HTTP/1.1\r\nX-Large: {}", "a".repeat(16_384)),
    ];
    for (index, request) in requests.iter().enumerate() {
        let mut fixture = Fixture::start(&format!("refused-framing-{index}"), "pass", false);
        if index == 3 {
            fs::write(
                fixture.evidence.join("incomplete-request.bin"),
                b"prior-diagnostic\n",
            )
            .unwrap();
        }
        let mut client = fixture.client();
        client.write_all(request.as_bytes()).unwrap();
        client.shutdown(std::net::Shutdown::Write).unwrap();
        let mut received = Vec::new();
        match client.read_to_end(&mut received) {
            Ok(_) => (),
            Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => (),
            Err(error) => panic!("unexpected refusal read: {error}"),
        }
        assert!(received.is_empty(), "no fabricated HTTP refusal");
        let report = fixture.finish(false);
        assert_eq!(report["create_forward_count"], 0);
        assert!(report["requests"].as_array().unwrap().is_empty());
        if index == 3 {
            assert_eq!(report["error"], "relay_incomplete_message_eof");
        }
        assert_eq!(report["socket_removed"], true);
        no_target_connection(&fixture.target);
    }
}

#[test]
fn partial_target_write_is_retained_and_never_reconnected_or_replayed() {
    let mut fixture = Fixture::start("partial-target-write", "pass", false);
    let body = format!("{{\"literal\":\"{}\"}}\n", "x".repeat(63_000));
    let create = request(body.as_bytes());
    let listener = fixture.target.try_clone().unwrap();
    let server = std::thread::spawn(move || {
        let mut target = accept(&listener);
        let mut prefix = vec![0_u8; 1024];
        target.read_exact(&mut prefix).unwrap();
        drop(target);
        prefix
    });
    let mut client = fixture.client();
    client.write_all(&create).unwrap();
    let prefix = server.join().unwrap();
    let report = fixture.finish(false);
    phase_order(&report, 4);
    assert_eq!(prefix, create[..prefix.len()]);
    let sent = report["create_forward_bytes"].as_u64().unwrap() as usize;
    assert!(
        sent >= prefix.len() && sent < create.len(),
        "actual partial transmission required: {report}"
    );
    assert_eq!(report["create_forward_count"], 1);
    assert_eq!(report["create_forward_complete"], false);
    assert_eq!(report["create_response_complete"], false);
    assert_eq!(
        fs::read(fixture.evidence.join("original-request.bin")).unwrap(),
        create
    );
    no_target_connection(&fixture.target);
}

#[test]
fn incomplete_target_reply_retains_unknown_after_one_original_forward() {
    let mut fixture = Fixture::start("partial-target-reply", "pass", false);
    fs::write(
        fixture.evidence.join("incomplete-response.bin"),
        b"prior-diagnostic\n",
    )
    .unwrap();
    let create = request(BODY);
    let listener = fixture.target.try_clone().unwrap();
    let server = std::thread::spawn(move || {
        let mut target = accept(&listener);
        literal_read(&mut target, &create);
        target
            .write_all(b"HTTP/1.1 201 Created\r\nContent-Length: 100\r\n\r\n{\"Id\":")
            .unwrap();
    });
    let mut client = fixture.client();
    client.write_all(&request(BODY)).unwrap();
    server.join().unwrap();
    assert_eq!(client.read(&mut [0_u8; 1]).unwrap(), 0);
    let report = fixture.finish(false);
    assert_eq!(report["create_forward_count"], 1);
    assert_eq!(report["create_forward_complete"], true);
    assert_eq!(report["create_response_complete"], false);
    assert_eq!(report["error"], "relay_incomplete_message_eof");
    phase_order(&report, 4);
    assert_eq!(
        fs::read(fixture.evidence.join("incomplete-response.bin")).unwrap(),
        b"prior-diagnostic\n"
    );
    assert!(!fixture.evidence.join("original-response.bin").exists());
    assert!(fixture.evidence.join("incomplete-response.bin").exists());
    no_target_connection(&fixture.target);
}

#[test]
fn early_report_failure_retires_only_owned_socket_and_preserves_prior_evidence() {
    let mut fixture = Fixture::start("ready-write-failure", "pass", true);
    let report = fixture.finish(false);
    assert_eq!(report["create_forward_count"], 0);
    assert_eq!(report["socket_removed"], true);
    assert_eq!(
        fs::read(fixture.evidence.join("ready.json")).unwrap(),
        b"original-evidence\n"
    );
    no_target_connection(&fixture.target);
}

#[test]
fn foreign_socket_replacement_survives_exact_original_cleanup_refusal() {
    let mut fixture = Fixture::start("foreign-socket-replacement", "hold_create_response", false);
    let listener = fixture.target.try_clone().unwrap();
    let server = std::thread::spawn(move || {
        let mut target = accept(&listener);
        literal_read(&mut target, &request(BODY));
        target.write_all(REPLY).unwrap();
        assert_eq!(target.read(&mut [0_u8; 1]).unwrap(), 0);
    });
    let mut client = fixture.client();
    client.write_all(&request(BODY)).unwrap();
    fixture.json("held.json");
    let path = fixture.root.join("relay.sock");
    let original_inode = fs::metadata(&path).unwrap().ino();
    fs::remove_file(&path).unwrap();
    let replacement = UnixListener::bind(&path).unwrap();
    let replacement_inode = fs::metadata(&path).unwrap().ino();
    assert_ne!(replacement_inode, original_inode);
    fixture.release();
    let report = fixture.finish(false);
    server.join().unwrap();
    phase_order(&report, 5);
    assert_eq!(report["completed"], true);
    assert_eq!(report["socket_removed"], false);
    assert_eq!(
        report["socket_cleanup_error"],
        "relay_socket_replaced_cleanup_refused"
    );
    assert_eq!(fs::metadata(&path).unwrap().ino(), replacement_inode);
    drop(replacement);
}
