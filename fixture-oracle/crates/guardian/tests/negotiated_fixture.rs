//! Linux development-fixture acceptance, using literal wire inputs and real
//! disposable child processes. This is not hostile Docker or production proof.

#![cfg(target_os = "linux")]

use boundary_protocol::{GuardianCommand, RequestEnvelope};
use execution_guardian::{DispatchOutcome, Guardian, GuardianErrorCode, GuardianResult};
use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tempfile::TempDir;

const TIMEOUT: Duration = Duration::from_secs(10);
const RESPONSE_LIMIT: u64 = 64 * 1024;
const FRAME_COUNT_LIMIT: usize = 16;
const OPERATION: &str = "operation-1";
const FORBIDDEN_OPERATION: &str = "forbidden-operation";
const FENCE: &str = "fence-a";

fn fixture_child() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_fixture-child"))
}

fn hello(versions: &[u16]) -> Value {
    json!({"kind":"protocol_hello", "handshake_version":2,
        "supported_protocol_versions":versions})
}

fn request(version: u16, id: &str, command: Value) -> Value {
    json!({"protocol_version":version, "request_id":id, "command":command})
}

fn spawn(id: &str, operation: &str, drop_response: bool) -> Value {
    request(
        2,
        id,
        json!({"kind":"spawn", "operation_id":operation,
        "opaque_fence":FENCE, "fixture_mode":"tree", "drop_response":drop_response}),
    )
}

fn query(version: u16, id: &str, operation: &str) -> Value {
    request(
        version,
        id,
        json!({"kind":"query", "operation_id":operation}),
    )
}

struct Session {
    directory: Option<TempDir>,
    root: PathBuf,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    frames: Receiver<Result<Value, String>>,
    reader: Option<JoinHandle<()>>,
}

impl Session {
    fn start() -> Self {
        let directory = match std::env::var_os("NATIVE_FIXTURE_DEBT_ROOT") {
            Some(root) => TempDir::new_in(root),
            None => TempDir::new(),
        }
        .expect("disposable fixture directory under the selected test root");
        let root = directory.path().join("owner-state");
        let mut child = Command::new(env!("CARGO_BIN_EXE_negotiated-guardian-fixture"))
            .arg("--root")
            .arg(&root)
            .arg("--fixture-child")
            .arg(fixture_child())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("native fixture starts");
        let stdin = child.stdin.take().expect("fixture stdin pipe");
        let stdout = child.stdout.take().expect("fixture stdout pipe");
        let (send, frames) = mpsc::channel();
        let reader = thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            for _ in 0..FRAME_COUNT_LIMIT {
                let mut bytes = Vec::new();
                let result = (&mut reader)
                    .take(RESPONSE_LIMIT + 1)
                    .read_until(b'\n', &mut bytes);
                match result {
                    Ok(0) => return,
                    Ok(_)
                        if bytes.len() as u64 <= RESPONSE_LIMIT && bytes.last() == Some(&b'\n') => {
                    }
                    Ok(_) => {
                        let _ = send.send(Err("response exceeds the test frame bound".to_owned()));
                        return;
                    }
                    Err(error) => {
                        let _ = send.send(Err(format!("response read failed: {error}")));
                        return;
                    }
                }
                let frame = serde_json::from_slice(&bytes).map_err(|error| error.to_string());
                if send.send(frame).is_err() {
                    return;
                }
            }
            let _ = send.send(Err("response count exceeds the test bound".to_owned()));
        });
        Self {
            directory: Some(directory),
            root,
            child: Some(child),
            stdin: Some(stdin),
            frames,
            reader: Some(reader),
        }
    }

    fn send(&mut self, value: &Value) {
        let mut bytes = serde_json::to_vec(value).expect("literal request serializes");
        bytes.push(b'\n');
        self.send_bytes(&bytes);
    }

    fn send_bytes(&mut self, bytes: &[u8]) {
        let stdin = self.stdin.as_mut().expect("open fixture input");
        let fd = stdin.as_raw_fd();
        // The original process handle is already retained by Session. Making
        // this owned pipe nonblocking bounds even the oversized negative case.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        assert!(flags >= 0, "fixture input flags are readable");
        assert_eq!(
            unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) },
            0
        );
        let deadline = Instant::now() + TIMEOUT;
        let mut accepted = 0;
        while accepted < bytes.len() {
            assert!(
                Instant::now() < deadline,
                "fixture input write exceeded its bound"
            );
            match stdin.write(&bytes[accepted..]) {
                Ok(0) => panic!("fixture input closed during a write"),
                Ok(written) => accepted += written,
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                    ) =>
                {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(error) => panic!("fixture input failed after {accepted} bytes: {error}"),
            }
        }
        stdin.flush().expect("request flushes");
    }

    fn retain_unresolved_root(&mut self) {
        if let Some(directory) = self.directory.take() {
            eprintln!(
                "failed-test cleanup debt retained at {}",
                directory.keep().display()
            );
        }
    }

    fn receive(&self) -> Value {
        let value = self
            .frames
            .recv_timeout(TIMEOUT)
            .expect("bounded response arrives")
            .expect("bounded response parses");
        eprintln!("native fixture response: {value}");
        value
    }

    fn negotiate(&mut self, versions: &[u16], selected: u16) {
        self.send(&hello(versions));
        assert_eq!(
            self.receive(),
            json!({"kind":"protocol_hello_ack",
            "handshake_version":2, "selected_protocol_version":selected,
            "server_supported_protocol_versions":[2,1]})
        );
    }

    fn terminate(&mut self, operation: &str) {
        self.send(&request(
            2,
            "terminate-1",
            json!({"kind":"terminate",
            "operation_id":operation, "opaque_fence":FENCE}),
        ));
        let response = self.receive();
        assert_eq!(response["request_id"], "terminate-1");
        assert_eq!(response["result"]["status"], "terminated");
    }

    fn finish(&mut self) {
        self.stdin.take();
        let deadline = Instant::now() + TIMEOUT;
        let child = self
            .child
            .as_mut()
            .expect("original fixture process handle");
        let status = loop {
            if let Some(status) = child.try_wait().expect("original fixture wait") {
                break status;
            }
            assert!(
                Instant::now() < deadline,
                "fixture did not exit within the bound"
            );
            thread::sleep(Duration::from_millis(10));
        };
        child.wait().expect("original fixture join");
        self.child.take();
        self.reader
            .take()
            .expect("original reader")
            .join()
            .expect("reader join");
        assert!(status.success(), "fixture exit: {status}");
        assert!(
            self.frames.try_iter().next().is_none(),
            "unexpected trailing response"
        );
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // On a failed assertion, settle the original owner before attempting
        // recovery through the SAME Guardian implementation. Never signal an
        // arbitrary PID, start a second owner, or turn rescue into a test PASS.
        let rescue = self.child.is_some() || thread::panicking();
        self.stdin.take();
        if let Some(mut child) = self.child.take() {
            if let Err(error) = child.kill() {
                eprintln!("failed-test original owner stop: {error}");
            }
            let deadline = Instant::now() + TIMEOUT;
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    outcome => {
                        eprintln!("original owner settlement unresolved: {outcome:?}");
                        self.retain_unresolved_root();
                        return;
                    }
                }
            }
            if let Err(error) = child.wait() {
                eprintln!("original owner join failed: {error}");
                self.retain_unresolved_root();
                return;
            }
        }
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        if !rescue || !self.root.exists() {
            return;
        }
        match Guardian::open(&self.root, fixture_child()) {
            Ok(mut owner) => {
                for operation in [OPERATION, FORBIDDEN_OPERATION] {
                    let outcome = owner.dispatch(RequestEnvelope {
                        protocol_version: 2,
                        request_id: format!("failed-test-cleanup-{operation}"),
                        command: GuardianCommand::Terminate {
                            operation_id: operation.to_owned(),
                            opaque_fence: FENCE.to_owned(),
                        },
                    });
                    eprintln!("failed-test owner cleanup {operation}: {outcome:?}");
                    if !matches!(
                        outcome,
                        DispatchOutcome::Respond(
                            GuardianResult::Terminated { .. }
                                | GuardianResult::ReconcileGone { .. }
                                | GuardianResult::Rejected {
                                    code: GuardianErrorCode::OperationNotFound,
                                    ..
                                }
                        )
                    ) {
                        eprintln!("failed-test cleanup remains unresolved for {operation}");
                        self.retain_unresolved_root();
                    }
                }
            }
            Err(error) => {
                eprintln!("failed-test cleanup owner could not reopen: {error}");
                self.retain_unresolved_root();
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ObservedIdentity {
    pid: u32,
    start_ticks: u64,
}

fn observed_identity(pid: u32) -> Option<ObservedIdentity> {
    let stat = match fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(stat) => stat,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(error) => panic!("cannot inspect fixture process {pid}: {error}"),
    };
    let end_name = stat.rfind(')').expect("Linux process name terminator");
    let fields: Vec<_> = stat[end_name + 1..].split_whitespace().collect();
    let start_ticks = fields
        .get(19)
        .expect("Linux process start field")
        .parse()
        .expect("numeric process start");
    Some(ObservedIdentity { pid, start_ticks })
}

fn observe_live_tree(session: &Session, observation: &Value) -> Vec<ObservedIdentity> {
    let pid = u32::try_from(observation["pid"].as_u64().expect("original PID")).expect("PID range");
    let parent = observed_identity(pid).expect("fixture is actually running");
    assert_eq!(
        fs::read_link(format!("/proc/{pid}/exe")).expect("fixture image"),
        fs::canonicalize(fixture_child()).expect("original fixture image")
    );
    let operation_root = session.root.join("operations").join(OPERATION);
    let identity: Value = serde_json::from_slice(
        &fs::read(operation_root.join("identity.json")).expect("fixture identity proof"),
    )
    .expect("identity JSON");
    assert_eq!(identity["pid"], pid);
    assert_eq!(identity["birth_identity"]["kind"], "linux_proc_start_time");
    assert_eq!(
        identity["birth_identity"]["start_time_ticks"],
        parent.start_ticks
    );
    assert_eq!(
        identity["birth_identity"]["boot_id"],
        fs::read_to_string("/proc/sys/kernel/random/boot_id")
            .expect("boot identity")
            .trim()
    );
    let descendant_path = operation_root.join("descendant.pid");
    let deadline = Instant::now() + TIMEOUT;
    while !descendant_path.exists() {
        assert!(Instant::now() < deadline, "owned descendant did not appear");
        thread::sleep(Duration::from_millis(10));
    }
    let descendant_pid = fs::read_to_string(descendant_path)
        .expect("descendant PID")
        .trim()
        .parse()
        .expect("numeric descendant PID");
    let descendant = observed_identity(descendant_pid).expect("real descendant exists");
    assert_eq!(
        fs::read_link(format!("/proc/{descendant_pid}/exe")).expect("descendant image"),
        fs::canonicalize(fixture_child()).expect("original fixture image")
    );
    eprintln!("independent Linux identities: parent={parent:?}, descendant={descendant:?}");
    vec![parent, descendant]
}

fn assert_settled(identities: &[ObservedIdentity]) {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        if identities
            .iter()
            .all(|identity| observed_identity(identity.pid).as_ref() != Some(identity))
        {
            eprintln!("independent cleanup: original parent and descendant identities absent");
            return;
        }
        assert!(
            Instant::now() < deadline,
            "original fixture tree remains after termination"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_spawn_before_hello_cannot_open_state_or_launch_a_process() {
    let mut session = Session::start();
    session.send(&spawn("pre-hello", OPERATION, false));
    let rejection = session.receive();
    assert_eq!(rejection["kind"], "protocol_hello_rejected");
    assert_eq!(rejection["code"], "malformed_frame");
    session.finish();
    assert!(
        !session.root.exists(),
        "pre-hello request touched custody state"
    );
}

#[test]
fn unsupported_or_malformed_hello_never_opens_state() {
    for first in [
        hello(&[99]),
        json!({"kind":"protocol_hello", "handshake_version":2,
        "supported_protocol_versions":[2], "unexpected":true}),
    ] {
        let mut session = Session::start();
        session.send(&first);
        assert_eq!(session.receive()["kind"], "protocol_hello_rejected");
        session.finish();
        assert!(
            !session.root.exists(),
            "rejected hello touched custody state"
        );
    }
}

#[test]
fn eof_before_hello_never_opens_state() {
    let mut session = Session::start();
    session.finish();
    assert!(!session.root.exists());
}

#[test]
fn oversized_first_frame_is_rejected_before_opening_state() {
    let mut session = Session::start();
    let mut frame = vec![b'x'; 64 * 1024 + 1];
    frame.push(b'\n');
    session.send_bytes(&frame);
    let rejection = session.receive();
    assert_eq!(rejection["kind"], "protocol_hello_rejected");
    assert_eq!(rejection["code"], "frame_too_large");
    session.finish();
    assert!(!session.root.exists());
}

#[test]
fn negotiated_version_cannot_be_changed_by_a_later_request() {
    let mut session = Session::start();
    session.negotiate(&[1], 1);
    session.send(&spawn("wrong-version", FORBIDDEN_OPERATION, false));
    let rejection = session.receive();
    assert_eq!(rejection["protocol_version"], 1);
    assert_eq!(rejection["result"]["status"], "protocol_rejected");
    assert_eq!(rejection["result"]["code"], "negotiated_version_mismatch");
    session.send(&query(1, "query-denied", FORBIDDEN_OPERATION));
    assert_eq!(session.receive()["result"]["status"], "not_found");
    session.finish();
    assert!(
        !session
            .root
            .join("operations")
            .join(FORBIDDEN_OPERATION)
            .exists()
    );
}

#[test]
fn negotiated_replay_and_repeated_hello_keep_one_real_process_owner() {
    let mut session = Session::start();
    session.negotiate(&[2, 1], 2);
    let original = spawn("spawn-1", OPERATION, false);
    session.send(&original);
    let spawned = session.receive();
    assert_eq!(spawned["result"]["status"], "spawned");
    let observation = &spawned["result"]["observation"];
    assert_eq!(observation["spawn_attempts"], 1);
    let identities = observe_live_tree(&session, observation);
    session.send(&original);
    let replay = session.receive();
    assert_eq!(replay["result"]["status"], "replay");
    assert_eq!(&replay["result"]["observation"], observation);
    session.send(&hello(&[1]));
    let repeated = session.receive();
    assert_eq!(repeated["protocol_version"], 2);
    assert_eq!(repeated["result"]["status"], "protocol_rejected");
    session.send(&query(2, "query-1", OPERATION));
    let found = session.receive();
    assert_eq!(found["result"]["status"], "reconcile_verified_live");
    assert_eq!(&found["result"]["observation"], observation);
    session.terminate(OPERATION);
    assert_settled(&identities);
    session.finish();
}

#[test]
fn lost_spawn_acknowledgement_is_reconciled_without_another_launch() {
    let mut session = Session::start();
    session.negotiate(&[2], 2);
    session.send(&spawn("dropped-ack", OPERATION, true));
    session.send(&query(2, "query-after-loss", OPERATION));
    let found = session.receive();
    assert_eq!(found["request_id"], "query-after-loss");
    assert_eq!(found["result"]["status"], "reconcile_verified_live");
    let observation = &found["result"]["observation"];
    let identities = observe_live_tree(&session, observation);
    session.send(&spawn("new-request-same-operation", OPERATION, false));
    let existing = session.receive();
    assert_eq!(existing["result"]["status"], "operation_already_exists");
    assert_eq!(&existing["result"]["observation"], observation);
    assert_eq!(existing["result"]["observation"]["spawn_attempts"], 1);
    session.terminate(OPERATION);
    assert_settled(&identities);
    session.finish();
}
