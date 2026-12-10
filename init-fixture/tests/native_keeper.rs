//! Literal-wire tests on the host, against an actual Docker daemon and image.
//! No daemon mock, provider, user workspace, or production transport claim.
#![cfg(target_os = "linux")]
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Output, Stdio};
use std::time::{Duration, Instant};

fn now() -> u64 {
    let mut value: libc::timespec = unsafe { std::mem::zeroed() };
    assert_eq!(
        unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut value) },
        0
    );
    u64::try_from(value.tv_sec).unwrap() * 1000 + u64::try_from(value.tv_nsec).unwrap() / 1_000_000
}
fn proc_stat(pid: u32) -> (String, u32) {
    let text = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let fields: Vec<_> = text
        .rsplit_once(") ")
        .unwrap()
        .1
        .split_whitespace()
        .collect();
    (fields[19].to_owned(), fields[1].parse().unwrap())
}
fn wait_json(path: &Path, timeout: Duration) -> Value {
    let until = Instant::now() + timeout;
    loop {
        if let Ok(bytes) = fs::read(path) {
            assert!(bytes.len() <= 65536);
            if let Ok(value) = serde_json::from_slice(&bytes) {
                return value;
            }
        }
        assert!(
            Instant::now() < until,
            "no complete receipt {}",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}
// Literal independent frontend contract; no production encoder is reused.
fn client_hello(attempt: &str, recovery: bool, path: &Path) -> Value {
    json!({"kind":"keeper_client_hello","schema":"custody-keeper-client-fixture",
        "versions":[1],"selection":"development-fixture","profile":"closed-native-keeper-test-v2",
        "attempt":attempt,"purpose":"synthetic-workload",
        "mode":if recovery { "cleanup_only_recovery" } else { "create_new" },
        "configuration_sha256":Sha256::digest(fs::read(path).unwrap()).iter().map(|byte| format!("{byte:02x}")).collect::<String>()})
}
fn acknowledge_client(socket: &mut UnixStream, attempt: &str, recovery: bool, path: &Path) {
    socket
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    socket
        .set_write_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut bytes = serde_json::to_vec(&client_hello(attempt, recovery, path)).unwrap();
    bytes.push(b'\n');
    socket.write_all(&bytes).unwrap();
    let mut frame = Vec::new();
    loop {
        let mut byte = [0];
        socket.read_exact(&mut byte).unwrap();
        frame.push(byte[0]);
        assert!(frame.len() <= 4096);
        if byte[0] == b'\n' {
            break;
        }
    }
    let ack: Value = serde_json::from_slice(&frame).unwrap();
    assert_eq!(ack["kind"], "keeper_client_hello_ack");
    assert_eq!(ack["protocol_version"], 1);
    assert_eq!(ack["attempt"], attempt);
    assert_eq!(
        ack["mode"],
        if recovery {
            "cleanup_only_recovery"
        } else {
            "create_new"
        }
    );
}
fn wait_child(child: &mut Child, timeout: Duration) -> std::process::ExitStatus {
    let until = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        assert!(
            Instant::now() < until,
            "original child {} did not join",
            child.id()
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}
struct Witness {
    pid: u32,
    birth: String,
    fd: OwnedFd,
}
impl Witness {
    fn wait_exit(&self, timeout: Duration) {
        let until = Instant::now() + timeout;
        loop {
            let mut fd = libc::pollfd {
                fd: self.fd.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            assert!(unsafe { libc::poll(&mut fd, 1, 2) } >= 0);
            if fd.revents & libc::POLLIN != 0 {
                return;
            }
            assert!(
                Instant::now() < until,
                "original pidfd {} birth {} did not exit",
                self.pid,
                self.birth
            );
        }
    }
    fn open(pid: u32) -> Self {
        let (birth, _) = proc_stat(pid);
        let raw = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
        assert!(raw >= 0, "pidfd_open: {}", std::io::Error::last_os_error());
        let fd = unsafe { OwnedFd::from_raw_fd(raw as i32) };
        assert_eq!(proc_stat(pid).0, birth);
        Self { pid, birth, fd }
    }
    fn signal(&self, signal: i32) {
        assert_eq!(
            unsafe {
                libc::syscall(
                    libc::SYS_pidfd_send_signal,
                    self.fd.as_raw_fd(),
                    signal,
                    std::ptr::null::<libc::siginfo_t>(),
                    0,
                )
            },
            0,
            "signal original {} birth {}",
            self.pid,
            self.birth
        );
    }
    fn record(&self) -> Value {
        json!({"pid":self.pid,"birth":self.birth,"ppid":proc_stat(self.pid).1,
            "exe":fs::read_link(format!("/proc/{}/exe", self.pid)).unwrap(),
            "pid_namespace":fs::read_link(format!("/proc/{}/ns/pid", self.pid)).unwrap()})
    }
}
fn bound(fd: i32) {
    assert_eq!(unsafe { libc::fcntl(fd, libc::F_SETPIPE_SZ, 4096) }, 4096);
    assert_eq!(unsafe { libc::fcntl(fd, libc::F_GETPIPE_SZ) }, 4096);
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    assert!(flags >= 0);
    assert_eq!(
        unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) },
        0
    );
}
fn inherited(command: &mut Command, socket: &UnixStream) {
    let raw = socket.as_raw_fd();
    unsafe {
        command.pre_exec(move || {
            if libc::dup2(raw, 3) < 0 || libc::fcntl(3, libc::F_SETFD, 0) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}
struct Fixture {
    keeper: Child,
    controller: Child,
    input: ChildStdin,
    output: ChildStdout,
    buffer: Vec<u8>,
    workload_stdout: Vec<u8>,
    root: PathBuf,
    docker: String,
    endpoint: String,
    id: Option<String>,
    finished: bool,
}
fn rescue_original_child(child: &mut Child) -> Value {
    let before = child.try_wait();
    let signal_attempted = matches!(before, Ok(None));
    let signal_error = if signal_attempted {
        child.kill().err().map(|error| error.to_string())
    } else {
        None
    };
    let mut status = before.as_ref().ok().copied().flatten();
    let mut wait_error = before.err().map(|error| error.to_string());
    let until = Instant::now() + Duration::from_secs(3);
    while status.is_none() && wait_error.is_none() && Instant::now() < until {
        match child.try_wait() {
            Ok(value) => status = value,
            Err(error) => wait_error = Some(error.to_string()),
        }
        if status.is_none() && wait_error.is_none() {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    json!({"original_pid":child.id(),"original_child_wait_observed":status.is_some(),
        "code":status.and_then(|value| value.code()),"signal":status.and_then(|value| value.signal()),
        "rescue_signal_attempted":signal_attempted,"signal_error":signal_error,"wait_error":wait_error,
        "wait_deadline_reached":status.is_none() && wait_error.is_none(),"not_keeper_release":true})
}
struct ControllerBootstrap {
    child: Option<Child>,
    root: PathBuf,
}
impl Drop for ControllerBootstrap {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let report = rescue_original_child(child);
            let _ = fs::write(
                self.root.join("controller-bootstrap-failure.json"),
                serde_json::to_vec_pretty(&report).unwrap(),
            );
            eprintln!("test_rescue controller_bootstrap={report}");
        }
    }
}
struct Recovery {
    root: PathBuf,
    child: Child,
    _control: UnixStream,
}
impl Recovery {
    fn finish(&mut self) -> Value {
        let status = wait_child(&mut self.child, Duration::from_secs(50));
        let report = wait_json(&self.root.join("report.json"), Duration::from_secs(1));
        assert_eq!(
            status.success(),
            report["cleanup_debt"] == false,
            "recovery outcome: {report}"
        );
        println!(
            "host_keeper_recovery {} {}",
            self.root.file_name().unwrap().to_str().unwrap(),
            report
        );
        report
    }
}
impl Drop for Recovery {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
            eprintln!(
                "test_rescue recovery_original={} not_keeper_release=true",
                self.child.id()
            );
        }
    }
}
fn cold_keeper_executable(case: &str) -> PathBuf {
    let Some(selection) = std::env::var_os("CUSTODY_COLD_CREATE_CASE") else {
        return PathBuf::from(env!("CARGO_BIN_EXE_custody-keeper-fixture"));
    };
    assert_eq!(selection, "cold-node-pass-v1");
    assert_eq!(case, "c02-relay-pass");
    let bounded = |path: &Path, limit: u64| {
        assert_eq!(fs::canonicalize(path).unwrap().as_path(), path);
        let file = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)
            .unwrap();
        assert!(file.metadata().unwrap().is_file());
        let mut bytes = Vec::new();
        file.take(limit + 1).read_to_end(&mut bytes).unwrap();
        assert!(bytes.len() as u64 <= limit);
        bytes
    };
    let manifest_path = PathBuf::from(std::env::var_os("CUSTODY_COLD_EXPORT_MANIFEST").unwrap());
    let bytes = bounded(&manifest_path, 65536);
    let digest = |bytes: &[u8]| -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    };
    assert_eq!(
        digest(&bytes),
        std::env::var("CUSTODY_COLD_EXPORT_MANIFEST_SHA256").unwrap()
    );
    let manifest: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(manifest["schema"], "closed-native-development-export-v1");
    assert_eq!(manifest["productionArtifact"], false);
    let path = PathBuf::from(std::env::var_os("NATIVE_KEEPER_EXECUTABLE").unwrap());
    assert_eq!(path, manifest_path.parent().unwrap().join("keeper"));
    let keeper = bounded(&path, 64 * 1024 * 1024);
    assert_eq!(manifest["files"]["keeper"]["bytes"], keeper.len());
    assert_eq!(manifest["files"]["keeper"]["sha256"], digest(&keeper));
    assert_eq!(
        manifest["keeperSha256"],
        manifest["files"]["keeper"]["sha256"]
    );
    assert_eq!(
        manifest["tuple"]["imageId"],
        std::env::var("NATIVE_KEEPER_IMAGE").unwrap()
    );
    path
}

impl Fixture {
    fn crash_keeper(&mut self) {
        let witness = Witness::open(self.keeper.id());
        let before = witness.record();
        let signal_requested_ms = now();
        witness.signal(libc::SIGKILL);
        let status = wait_child(&mut self.keeper, Duration::from_secs(3));
        assert_eq!(status.signal(), Some(libc::SIGKILL));
        fs::write(
            self.root.join("actual-keeper-crash.json"),
            serde_json::to_vec_pretty(&json!({"original":before,
            "signal":status.signal(),"signal_requested_ms":signal_requested_ms,
            "original_wait_observed_ms":now(),"original_parent_wait":true}))
            .unwrap(),
        )
        .unwrap();
    }
    fn settle_after_crash(&mut self) {
        assert!(self.keeper.try_wait().unwrap().is_some());
        if self.controller.try_wait().unwrap().is_none() {
            self.controller.kill().unwrap();
        }
        self.controller.wait().unwrap();
        if let Some(id) = &self.id {
            assert!(
                self.docker(&[
                    "container",
                    "ls",
                    "--all",
                    "--no-trunc",
                    "--filter",
                    &format!("id={id}"),
                    "--format",
                    "{{.ID}}"
                ])
                .iter()
                .all(u8::is_ascii_whitespace)
            );
        }
        self.finished = true;
    }
    fn recover(&self, label: &str, hold_lock: bool) -> Recovery {
        let mut config: Value =
            serde_json::from_slice(&fs::read(self.root.join("config.json")).unwrap()).unwrap();
        config["recovery"] = json!(label);
        config["recovery_hold_lock"] = json!(hold_lock);
        let path = self.root.join(format!("recovery-{label}-config.json"));
        fs::write(&path, serde_json::to_vec(&config).unwrap()).unwrap();
        let (owner, mut client) = UnixStream::pair().unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_custody-keeper-fixture"));
        command
            .arg("--config")
            .arg(&path)
            .args(["--control-fd", "3"])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(File::create(self.root.join(format!("recovery-{label}-stderr.log"))).unwrap());
        inherited(&mut command, &owner);
        let child = command.spawn().unwrap();
        drop(owner);
        acknowledge_client(
            &mut client,
            config["attempt"].as_str().unwrap(),
            true,
            &path,
        );
        Recovery {
            root: self.root.join(format!("recovery-{label}")),
            child,
            _control: client,
        }
    }
    fn start(case: &str, mode: &str, fault: Option<&str>) -> Self {
        Self::start_config(case, mode, |_, config| {
            if let Some(fault) = fault {
                config["handshake_fault"] = json!(fault);
            }
        })
    }
    fn start_config(case: &str, mode: &str, configure: impl FnOnce(&Path, &mut Value)) -> Self {
        Self::start_config_with_controller_pause(case, mode, Duration::ZERO, configure)
    }
    fn start_config_with_controller_pause(
        case: &str,
        mode: &str,
        controller_pause: Duration,
        configure: impl FnOnce(&Path, &mut Value),
    ) -> Self {
        let keeper_executable = cold_keeper_executable(case);
        let root = PathBuf::from(
            std::env::var_os("NATIVE_KEEPER_EVIDENCE")
                .expect("actual host fixture evidence path required"),
        )
        .join(case);
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let docker = std::env::var("NATIVE_KEEPER_DOCKER").expect("actual Docker CLI required");
        let curl = std::env::var("NATIVE_KEEPER_CURL").expect("actual curl executable required");
        let endpoint = std::env::var("NATIVE_KEEPER_ENDPOINT")
            .expect("actual explicit Docker endpoint required");
        let image = std::env::var("NATIVE_KEEPER_IMAGE").expect("actual built image ID required");
        let mut config = json!({"docker":docker,"curl":curl,"endpoint":endpoint,"image":image,"evidence":root,"attempt":case,"mode":mode});
        configure(&root, &mut config);
        let path = root.join("config.json");
        fs::write(&path, serde_json::to_vec(&config).unwrap()).unwrap();
        let hello = client_hello(case, false, &path);
        let (owner, client) = UnixStream::pair().unwrap();
        let mut keeper = Command::new(&keeper_executable);
        keeper
            .args(["--config"])
            .arg(&path)
            .args(["--control-fd", "3"])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(File::create(root.join("keeper-stderr.log")).unwrap())
            .process_group(0);
        inherited(&mut keeper, &owner);
        let mut controller = Command::new(env!("CARGO_BIN_EXE_custody-controller-fixture"));
        controller
            .args(["--control-fd", "3"])
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(File::create(root.join("controller-stderr.log")).unwrap())
            .process_group(0);
        inherited(&mut controller, &client);
        // Parent-side diagnostics distinguish a stalled exec handshake from
        // the finite protocol waits. These observations are not release facts.
        let mut bootstrap_log = File::create_new(root.join("bootstrap-progress.log")).unwrap();
        writeln!(
            bootstrap_log,
            "{} controller_spawn_requested host_pid={}",
            now(),
            std::process::id()
        )
        .unwrap();
        // Complete the auxiliary process setup before starting the keeper's
        // finite hello budget. This guard owns the original Child on failure.
        let mut bootstrap = ControllerBootstrap {
            child: Some(controller.spawn().unwrap()),
            root: root.clone(),
        };
        let controller = bootstrap.child.as_mut().unwrap();
        writeln!(
            bootstrap_log,
            "{} controller_spawned pid={}",
            now(),
            controller.id()
        )
        .unwrap();
        let input = controller.stdin.take().unwrap();
        let output = controller.stdout.take().unwrap();
        bound(input.as_raw_fd());
        bound(output.as_raw_fd());
        let c = Witness::open(controller.id());
        assert_eq!(proc_stat(c.pid).1, std::process::id());
        let host_namespace = fs::read_link("/proc/self/ns/pid").unwrap();
        assert_eq!(
            fs::read_link(format!("/proc/{}/ns/pid", c.pid)).unwrap(),
            host_namespace
        );
        let controller_record = c.record();
        let controller_captured_ms = now();
        writeln!(
            bootstrap_log,
            "{} controller_identity_captured pid={}",
            now(),
            controller.id()
        )
        .unwrap();
        if !controller_pause.is_zero() {
            let pause_started = Instant::now();
            std::thread::sleep(controller_pause);
            assert!(pause_started.elapsed() >= controller_pause);
            assert!(controller.try_wait().unwrap().is_none());
            assert_eq!(c.record(), controller_record);
            fs::write(
                root.join("controller-only-bootstrap.json"),
                serde_json::to_vec_pretty(&json!({"controller":controller_record,
                    "keeper_spawned":false,"pause_ms":controller_pause.as_millis(),
                    "observed_pause_ms":pause_started.elapsed().as_millis()}))
                .unwrap(),
            )
            .unwrap();
        }
        writeln!(bootstrap_log, "{} keeper_spawn_requested", now()).unwrap();
        let keeper_spawn_started_ms = now();
        let keeper = keeper.spawn().unwrap();
        // Ownership is retained before any keeper identity or hello check.
        let mut fixture = Self {
            keeper,
            controller: bootstrap.child.take().unwrap(),
            input,
            output,
            buffer: Vec::new(),
            workload_stdout: Vec::new(),
            root,
            docker,
            endpoint,
            id: None,
            finished: false,
        };
        writeln!(
            bootstrap_log,
            "{} keeper_spawned pid={}",
            now(),
            fixture.keeper.id()
        )
        .unwrap();
        drop(owner);
        drop(client);
        let k = Witness::open(fixture.keeper.id());
        assert_eq!(proc_stat(k.pid).1, std::process::id());
        assert_eq!(
            fs::read_link(format!("/proc/{}/ns/pid", k.pid)).unwrap(),
            host_namespace
        );
        let keeper_record = k.record();
        if std::env::var_os("CUSTODY_COLD_CREATE_CASE").is_some() {
            assert_eq!(keeper_record["exe"], json!(keeper_executable));
        }
        let keeper_captured_ms = now();
        writeln!(
            bootstrap_log,
            "{} keeper_identity_captured pid={}",
            now(),
            fixture.keeper.id()
        )
        .unwrap();
        fixture.send_wire(&hello);
        writeln!(bootstrap_log, "{} hello_written", now()).unwrap();
        let ack = fixture.next();
        assert_eq!(ack["kind"], "keeper_client_hello_ack");
        assert_eq!(ack["protocol_version"], 1);
        assert_eq!(ack["attempt"], case);
        writeln!(bootstrap_log, "{} hello_acknowledged", now()).unwrap();
        fs::write(
            fixture.root.join("external-processes.json"),
            serde_json::to_vec_pretty(&json!({"host_pid":std::process::id(),
                "keeper":keeper_record,"controller":controller_record,
                "bootstrap":{"controller_captured_ms":controller_captured_ms,
                    "keeper_spawn_started_ms":keeper_spawn_started_ms,"keeper_captured_ms":keeper_captured_ms,
                    "hello_ack_observed_ms":now(),"native_hello_budget_ms":2000}})).unwrap(),
        ).unwrap();
        fixture
    }
    fn send(&mut self, value: &Value) {
        self.send_wire(&json!({"protocol_version":1,"request":value}));
    }
    fn send_wire(&mut self, value: &Value) {
        let mut bytes = serde_json::to_vec(value).unwrap();
        bytes.push(b'\n');
        self.send_bytes(&bytes);
    }
    fn send_bytes(&mut self, bytes: &[u8]) {
        let until = Instant::now() + Duration::from_secs(3);
        let mut offset = 0;
        while offset < bytes.len() {
            assert!(Instant::now() < until, "controller input stalled");
            match self.input.write(&bytes[offset..]) {
                Ok(0) => panic!("controller input closed"),
                Ok(count) => offset += count,
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                    ) =>
                {
                    std::thread::sleep(Duration::from_millis(2))
                }
                Err(error) => panic!("controller input: {error}"),
            }
        }
    }
    fn next(&mut self) -> Value {
        self.next_until(Instant::now() + Duration::from_secs(8))
    }
    fn next_until(&mut self, until: Instant) -> Value {
        loop {
            if let Some(end) = self.buffer.iter().position(|byte| *byte == b'\n') {
                let value: Value =
                    serde_json::from_slice(&self.buffer.drain(..=end).collect::<Vec<_>>()).unwrap();
                if value["kind"] == "init_output" && value["output"]["stream"] == "stdout" {
                    let hex = value["output"]["bytes_hex"].as_str().unwrap();
                    assert!(hex.len().is_multiple_of(2));
                    for offset in (0..hex.len()).step_by(2) {
                        self.workload_stdout
                            .push(u8::from_str_radix(&hex[offset..offset + 2], 16).unwrap());
                    }
                    assert!(self.workload_stdout.len() <= 8192);
                }
                return value;
            }
            assert!(
                Instant::now() < until,
                "no actual keeper reply; stderr={}",
                fs::read_to_string(self.root.join("keeper-stderr.log")).unwrap()
            );
            let mut bytes = [0; 4096];
            match self.output.read(&mut bytes) {
                Ok(0) => panic!(
                    "controller output closed; stderr={}",
                    fs::read_to_string(self.root.join("keeper-stderr.log")).unwrap()
                ),
                Ok(count) => {
                    self.buffer.extend_from_slice(&bytes[..count]);
                    assert!(self.buffer.len() <= 65536);
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                    ) =>
                {
                    std::thread::sleep(Duration::from_millis(2))
                }
                Err(error) => panic!("controller read: {error}"),
            }
        }
    }
    fn matching(&mut self, predicate: impl Fn(&Value) -> bool) -> Value {
        let until = Instant::now() + Duration::from_secs(8);
        loop {
            let value = self.next();
            if predicate(&value) {
                return value;
            }
            assert!(Instant::now() < until);
        }
    }
    fn output_until(&mut self, expected: &[u8]) {
        let until = Instant::now() + Duration::from_secs(3);
        while !self
            .workload_stdout
            .windows(expected.len())
            .any(|bytes| bytes == expected)
        {
            assert!(Instant::now() < until, "missing actual workload stdout");
            self.next();
        }
        fs::write(
            self.root.join("independent-workload-stdout.txt"),
            &self.workload_stdout,
        )
        .unwrap();
    }
    fn prepared(&mut self) -> Value {
        // Preparation observation, not authority renewal or a general reply wait.
        let until = Instant::now() + Duration::from_secs(35);
        let value = loop {
            let value = self.next_until(until);
            if value["kind"] == "prepared" {
                break value;
            }
        };
        assert_eq!(value["protocol_version"], 1);
        assert_eq!(value["clock_observation"]["clock"], "CLOCK_MONOTONIC");
        assert_eq!(
            value["clock_observation"]["boot_id"],
            value["binding"]["daemon"]["peer"]["boot_id"]
        );
        assert_eq!(
            value["clock_observation"]["time_namespace"],
            value["time_namespace"]
        );
        let sample = value["clock_observation"]["observed_ms"].as_u64().unwrap();
        assert!(sample > 0 && sample <= now());
        self.id = Some(
            value["binding"]["container_id"]
                .as_str()
                .unwrap()
                .to_owned(),
        );
        let inspected: Value = serde_json::from_slice(&self.docker(&[
            "container",
            "inspect",
            self.id.as_ref().unwrap(),
        ]))
        .unwrap();
        let object = &inspected[0];
        assert_eq!(object["Id"], self.id.as_ref().unwrap().as_str());
        assert_eq!(object["Image"], value["binding"]["image_id"]);
        assert_eq!(object["State"]["Running"], true);
        assert_eq!(object["Config"]["Tty"], false);
        assert_eq!(object["Config"]["StdinOnce"], true);
        assert_eq!(object["Config"]["Entrypoint"], json!(["/fixture/tini"]));
        let init_pid = value["init_pid"].as_u64().unwrap();
        assert!(init_pid > 1);
        let init_exe = format!("/proc/{init_pid}/exe");
        let executables = self.docker(&[
            "exec",
            self.id.as_ref().unwrap(),
            "/usr/bin/readlink",
            "/proc/1/exe",
            &init_exe,
        ]);
        assert_eq!(
            std::str::from_utf8(&executables).unwrap(),
            "/fixture/tini\n/fixture/custody-init-fixture\n"
        );
        let init_stat = format!("/proc/{init_pid}/stat");
        let stat = self.docker(&["exec", self.id.as_ref().unwrap(), "/bin/cat", &init_stat]);
        let stat = std::str::from_utf8(&stat).unwrap();
        let fields: Vec<_> = stat
            .rsplit_once(") ")
            .unwrap()
            .1
            .split_whitespace()
            .collect();
        assert_eq!(
            fields[1], "1",
            "original init must be the direct child of Tini PID1"
        );
        fs::write(self.root.join("independent-init-identity.json"), serde_json::to_vec_pretty(&json!({
            "init_pid":init_pid,"init_ppid":1,"init_birth":fields[19],"executables":std::str::from_utf8(&executables).unwrap()})).unwrap()).unwrap();
        // Read through the actual container with its selected UID. Host procfs
        // ptrace restrictions on UID 65532 are not weakened for observation.
        let namespaces = self.docker(&[
            "exec",
            self.id.as_ref().unwrap(),
            "/usr/bin/readlink",
            "/proc/1/ns/pid",
            "/proc/1/ns/time",
        ]);
        let namespaces: Vec<_> = std::str::from_utf8(&namespaces).unwrap().lines().collect();
        assert_ne!(
            namespaces[0],
            fs::read_link("/proc/self/ns/pid")
                .unwrap()
                .to_str()
                .unwrap()
        );
        assert_eq!(
            namespaces[1],
            fs::read_link("/proc/self/ns/time")
                .unwrap()
                .to_str()
                .unwrap()
        );
        let top = self.docker(&[
            "top",
            self.id.as_ref().unwrap(),
            "-eo",
            "pid,ppid,comm,args",
        ]);
        let text = std::str::from_utf8(&top).unwrap();
        assert!(text.contains("/fixture/custody-init-fixture --docker-stdio-test"));
        assert!(
            !text.contains("--fixture-child"),
            "unpermitted workload: {text}"
        );
        fs::write(
            self.root.join("independent-before-dispatch.json"),
            serde_json::to_vec_pretty(&object).unwrap(),
        )
        .unwrap();
        fs::write(self.root.join("independent-before-dispatch-top.txt"), top).unwrap();
        value
    }
    fn permit(&self, prepared: &Value, lifetime: u64) -> Value {
        json!({"kind":"dispatch","permit":{"attempt":self.root.file_name().unwrap().to_str().unwrap(),"purpose":"synthetic-workload",
            "binding":prepared["binding"],"deadline":{"clock":"CLOCK_MONOTONIC",
            "boot_id":fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap().trim(),
            "time_namespace":fs::read_link("/proc/self/ns/time").unwrap(),"expires_ms":now()+lifetime}}})
    }
    fn start_workload(&mut self, permit: &Value) -> Value {
        self.send(permit);
        let value = self.matching(|value| {
            value["kind"] == "init_result" && value["result"]["request_id"] == "original-start"
        });
        assert_eq!(value["result"]["result"], "ok");
        assert_eq!(value["result"]["observation"]["launches"], 1);
        assert_eq!(
            value["result"]["observation"]["absolute_deadline"],
            permit["permit"]["deadline"]
        );
        let top = self.docker(&[
            "top",
            self.id.as_ref().unwrap(),
            "-eo",
            "pid,ppid,comm,args",
        ]);
        assert_eq!(
            std::str::from_utf8(&top)
                .unwrap()
                .lines()
                .filter(|line| line.contains("--fixture-child"))
                .count(),
            1
        );
        fs::write(self.root.join("independent-started-top.txt"), top).unwrap();
        value
    }
    fn docker_result(&self, args: &[&str]) -> Output {
        let output = Command::new("/usr/bin/timeout")
            .args(["--signal=KILL", "5"])
            .arg(&self.docker)
            .args(["--host", &self.endpoint, "--config"])
            .arg(self.root.join("docker-config"))
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .output()
            .unwrap();
        assert!(output.stdout.len() <= 65536 && output.stderr.len() <= 65536);
        output
    }
    fn docker(&self, args: &[&str]) -> Vec<u8> {
        let output = self.docker_result(args);
        assert!(
            output.status.success(),
            "independent Docker observation failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stdout.len() <= 65536);
        output.stdout
    }
    fn finish(&mut self, success: bool) -> Value {
        let until = Instant::now() + Duration::from_secs(25);
        let status = loop {
            if let Some(status) = self.keeper.try_wait().unwrap() {
                break status;
            }
            assert!(Instant::now() < until, "original keeper did not join");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(
            status.success(),
            success,
            "keeper stderr={}",
            fs::read_to_string(self.root.join("keeper-stderr.log")).unwrap()
        );
        if self.controller.try_wait().unwrap().is_none() {
            self.controller.kill().unwrap();
        }
        self.controller.wait().unwrap();
        let report: Value =
            serde_json::from_slice(&fs::read(self.root.join("report.json")).unwrap()).unwrap();
        let reader: Value =
            serde_json::from_slice(&fs::read(self.root.join("identity-reader.json")).unwrap())
                .unwrap();
        let observed_hash =
            fs::read_to_string(self.root.parent().unwrap().join("curl-sha256.txt")).unwrap();
        let observed_version =
            fs::read_to_string(self.root.parent().unwrap().join("curl-version.txt")).unwrap();
        assert_eq!(
            reader["executable"],
            json!(fs::canonicalize(std::env::var_os("NATIVE_KEEPER_CURL").unwrap()).unwrap())
        );
        assert_eq!(
            reader["sha256"],
            observed_hash.split_whitespace().next().unwrap()
        );
        assert_eq!(reader["version_output"], observed_version);
        assert_eq!(reader["unix_sockets"], true);
        assert_eq!(reader["http_status_required"], 200);
        assert_eq!(reader["owner_timeout_ms"], 3000);
        assert_eq!(reader["body_limit_bytes"], 65536);
        assert_eq!(reader["hermetic_dynamic_library_closure"], false);
        let id = report["container_id"].as_str().unwrap();
        let filter = format!("id={id}");
        assert!(
            self.docker(&[
                "container",
                "ls",
                "--all",
                "--no-trunc",
                "--filter",
                &filter,
                "--format",
                "{{.ID}}"
            ])
            .is_empty()
        );
        assert_eq!(report["release"]["exact_removal_acknowledged"], true);
        assert_eq!(
            report["release"]["original_absent_from_exact_id_listing"],
            true
        );
        assert_eq!(report["release"]["attach_cli_joined"], true);
        if success {
            assert_eq!(report["release"]["attach_cli_exit_code"], 0);
        }
        assert!(report["io"]["frontend_queue_peak_bytes"].as_u64().unwrap() <= 16384);
        assert!(report["io"]["backend_queue_peak_bytes"].as_u64().unwrap() <= 65536);
        assert!(report["io"]["frontend_input_peak_bytes"].as_u64().unwrap() <= 65536);
        assert!(report["io"]["backend_output_peak_bytes"].as_u64().unwrap() <= 65536);
        assert!(report["io"]["backend_stderr_peak_bytes"].as_u64().unwrap() <= 65536);
        self.finished = true;
        println!(
            "host_keeper_case {} {}",
            self.root.file_name().unwrap().to_str().unwrap(),
            report
        );
        report
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        let controller = rescue_original_child(&mut self.controller);
        let until = Instant::now() + Duration::from_secs(3);
        while self.keeper.try_wait().ok().flatten().is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let keeper = rescue_original_child(&mut self.keeper);
        let _ = fs::write(
            self.root.join("original-process-rescue.json"),
            serde_json::to_vec_pretty(&json!({"controller":controller,"keeper":keeper,
                "not_keeper_release":true}))
            .unwrap(),
        );
        let original_id = self.id.clone().or_else(|| {
            let bytes = fs::read(self.root.join("created.json")).ok()?;
            let value: Value = serde_json::from_slice(&bytes).ok()?;
            value["container_id"].as_str().map(str::to_owned)
        });
        if let Some(id) = original_id
            && id.len() == 64
            && id.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            // TEST rescue is separately retained and never converts this panic
            // or a missing keeper release receipt into a passing native result.
            let output = Command::new("/usr/bin/timeout")
                .args(["--signal=KILL", "5"])
                .arg(&self.docker)
                .args(["--host", &self.endpoint, "--config"])
                .arg(self.root.join("docker-config"))
                .args(["rm", "--force", &id])
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .output();
            eprintln!("test_rescue original_container={id} not_keeper_release=true");
            let _ = fs::write(self.root.join("test-rescue.json"), serde_json::to_vec_pretty(&json!({"container_id":id,
                "not_keeper_release":true,"command_success":output.as_ref().is_ok_and(|out| out.status.success())})).unwrap());
        }
    }
}

#[test]
fn b01_real_carrier_identity_handshake_and_late_start_refusals() {
    let mut fixture = Fixture::start("carrier-positive", "echo", None);
    let prepared = fixture.prepared();
    let denied = fixture.permit(&prepared, 2000);
    fixture.send_wire(&json!({"protocol_version":2,"request":denied}));
    let refusal = fixture.matching(|value| value["kind"] == "refused");
    assert_eq!(refusal["protocol_version"], 1);
    assert_eq!(refusal["reason"], "client_protocol_version_mismatch");
    for invalid in [
        client_hello("carrier-positive", false, &fixture.root.join("config.json")),
        denied.clone(),
        json!({"protocol_version":1,"request":denied,"unknown":true}),
    ] {
        fixture.send_wire(&invalid);
        assert_eq!(
            fixture.matching(|value| value["kind"] == "refused")["reason"],
            "invalid_request"
        );
    }
    for (field, wrong) in [
        ("container_id", "0".repeat(64)),
        ("image_id", format!("sha256:{}", "0".repeat(64))),
    ] {
        let mut permit = fixture.permit(&prepared, 2000);
        permit["permit"]["binding"][field] = json!(wrong);
        fixture.send(&permit);
        assert_eq!(
            fixture.matching(|value| value["kind"] == "refused")["reason"],
            "dispatch_identity_mismatch"
        );
    }
    let mut wrong = fixture.permit(&prepared, 2000);
    wrong["permit"]["binding"]["daemon"]["engine_id"] = json!("another-daemon");
    fixture.send(&wrong);
    assert_eq!(
        fixture.matching(|value| value["kind"] == "refused")["reason"],
        "dispatch_identity_mismatch"
    );
    let mut wrong = fixture.permit(&prepared, 2000);
    wrong["permit"]["deadline"]["time_namespace"] = json!("time:[1]");
    fixture.send(&wrong);
    assert_eq!(
        fixture.matching(|value| value["kind"] == "refused")["reason"],
        "original_deadline_refused"
    );
    let mut wrong = fixture.permit(&prepared, 2000);
    wrong["permit"]["deadline"]["boot_id"] = json!("00000000-0000-0000-0000-000000000000");
    fixture.send(&wrong);
    assert_eq!(
        fixture.matching(|value| value["kind"] == "refused")["reason"],
        "original_deadline_refused"
    );
    let permit = fixture.permit(&prepared, 2000);
    let started = fixture.start_workload(&permit);
    fixture.output_until(b"control_closed:true");
    fixture.send(&permit);
    let replay = fixture.matching(|value| value["kind"] == "dispatch_retained");
    assert_eq!(
        replay["observation"]["child_pid"],
        started["result"]["observation"]["child_pid"]
    );
    let mut changed = permit.clone();
    changed["permit"]["deadline"]["expires_ms"] =
        json!(permit["permit"]["deadline"]["expires_ms"].as_u64().unwrap() + 1000);
    fixture.send(&changed);
    assert_eq!(
        fixture.matching(|value| value["kind"] == "refused")["reason"],
        "original_dispatch_conflict"
    );
    fixture.send(&json!({"kind":"write","request_id":"input-one","bytes_hex":"666978747572650a"}));
    fixture.output_until(b"fixture\n");
    for _ in 0..8 {
        fixture.send(&json!({"kind":"query"}));
        let response = fixture.matching(|value| {
            value["kind"] == "init_result" && value["result"]["request_id"] == "observe"
        });
        if response["result"]["observation"]["writes"][0]["pipe_written_bytes"] == 8 {
            break;
        }
    }
    fixture.send(&json!({"kind":"stop"}));
    let report = fixture.finish(true);
    assert_eq!(report["release"]["cleanup_debt"], false);
    assert_eq!(report["start_frames_queued"], 1);
    assert_eq!(report["init_observation"]["launches"], 1);
    assert_eq!(
        report["init_observation"]["absolute_deadline"],
        permit["permit"]["deadline"]
    );
    assert_eq!(report["init_observation"]["stop_reason"], "peer_loss");
    assert_eq!(report["init_observation"]["root_exit_code"], 0);
    assert_eq!(
        report["init_observation"]["writes"][0]["pipe_written_bytes"],
        8
    );
    assert_eq!(
        report["init_observation"]["writes"][0]["effect_outcome"],
        "unknown"
    );

    for (case, fault, field) in [
        (
            "carrier-bad-hello",
            "incompatible_hello",
            "handshake_refused",
        ),
        (
            "carrier-short-ack",
            "drop_hello_ack",
            "ack_discarded_after_actual_byte",
        ),
    ] {
        let mut fixture = Fixture::start(case, "hold", Some(fault));
        let report = fixture.finish(true);
        assert_eq!(report[field], true);
        assert_eq!(report["start_frames_queued"], 0);
        assert_eq!(report["init_observation"]["launches"], 0);
        assert_eq!(report["release"]["cleanup_debt"], false);
    }
    let mut late = Fixture::start("carrier-late-start", "hold", None);
    let prepared = late.prepared();
    let cli = Witness::open(prepared["attach_cli_pid"].as_u64().unwrap() as u32);
    cli.signal(libc::SIGSTOP);
    let permit = late.permit(&prepared, 250);
    late.send(&permit);
    let expiry = permit["permit"]["deadline"]["expires_ms"].as_u64().unwrap();
    while now() <= expiry + 100 {
        std::thread::sleep(Duration::from_millis(2));
    }
    cli.signal(libc::SIGCONT);
    let report = late.finish(true);
    assert_eq!(report["start_frames_queued"], 1);
    assert_eq!(report["init_observation"]["launches"], 0);
    assert_eq!(
        report["init_observation"]["start_outcome"],
        "original_deadline_refused"
    );
    assert_eq!(report["accepted_deadline"], permit["permit"]["deadline"]);
    assert_eq!(report["stop_reason"], "original_deadline");
}

#[test]
fn b02_external_controller_death_preserves_partial_input_and_original_custody() {
    let mut fixture = Fixture::start("controller-death", "hold", None);
    let prepared = fixture.prepared();
    let permit = fixture.permit(&prepared, 4000);
    fixture.start_workload(&permit);
    fixture.send(&json!({"kind":"write","request_id":"original-partial-input","bytes_hex":"61".repeat(16384)}));
    let mut observed = 0;
    for _ in 0..12 {
        fixture.send(&json!({"kind":"query"}));
        let response = fixture.matching(|value| {
            value["kind"] == "init_result" && value["result"]["request_id"] == "observe"
        });
        observed = response["result"]["observation"]["writes"][0]["pipe_written_bytes"]
            .as_u64()
            .unwrap_or(0);
        if observed == 4096 {
            break;
        }
    }
    assert_eq!(observed, 4096);
    assert!(fixture.keeper.try_wait().unwrap().is_none());
    fixture.controller.kill().unwrap();
    assert_eq!(
        fixture.controller.wait().unwrap().signal(),
        Some(libc::SIGKILL)
    );
    let report = fixture.finish(true);
    assert_eq!(report["stop_reason"], "controller_loss");
    assert!(
        report["controller_lost_ms"].as_u64().unwrap()
            < permit["permit"]["deadline"]["expires_ms"].as_u64().unwrap()
    );
    assert_eq!(report["accepted_deadline"], permit["permit"]["deadline"]);
    assert_eq!(report["init_observation"]["stop_reason"], "peer_loss");
    assert_eq!(report["init_observation"]["stdin_closed"], true);
    assert_eq!(report["init_observation"]["root_reaped"], true);
    assert_eq!(report["init_observation"]["group_gone"], true);
    assert_eq!(
        report["init_observation"]["writes"][0]["requested_bytes"],
        16384
    );
    assert_eq!(
        report["init_observation"]["writes"][0]["pipe_written_bytes"],
        observed
    );
    assert_eq!(
        report["init_observation"]["writes"][0]["outcome"],
        "partial"
    );
    assert_eq!(
        report["init_observation"]["writes"][0]["effect_outcome"],
        "unknown"
    );
    assert!(
        report["io"]["backend_transport_written_bytes"]
            .as_u64()
            .unwrap()
            > 16384
    );
    assert_eq!(report["io"]["frontend_delivery_incomplete"], true);
    assert_eq!(report["release"]["cleanup_debt"], false);
}

#[test]
fn b03_stalled_frontend_and_backend_keep_original_deadline_and_visible_debt() {
    let mut fixture = Fixture::start("controller-stall", "ignore_eof", None);
    let prepared = fixture.prepared();
    let permit = fixture.permit(&prepared, 1800);
    fixture.start_workload(&permit);
    let cli = Witness::open(prepared["attach_cli_pid"].as_u64().unwrap() as u32);
    assert_eq!(proc_stat(cli.pid).1, fixture.keeper.id());
    fs::write(
        fixture.root.join("stalled-original-cli.json"),
        serde_json::to_vec_pretty(&cli.record()).unwrap(),
    )
    .unwrap();
    cli.signal(libc::SIGSTOP);
    // The external controller remains alive. Its stdout is not consumed, while
    // this many actual observations saturate all bounded frontend buffers.
    for _ in 0..56 {
        fixture.send(&json!({"kind":"query"}));
    }
    let expiry = permit["permit"]["deadline"]["expires_ms"].as_u64().unwrap();
    while now() <= expiry + 350 {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(fixture.controller.try_wait().unwrap().is_none());
    assert!(fixture.keeper.try_wait().unwrap().is_none());
    let inspected: Value = serde_json::from_slice(&fixture.docker(&[
        "container",
        "inspect",
        fixture.id.as_ref().unwrap(),
    ]))
    .unwrap();
    assert_eq!(
        inspected[0]["State"]["Running"], false,
        "init absolute deadline must work with attach stopped"
    );
    assert_eq!(inspected[0]["State"]["Pid"], 0);
    fs::write(
        fixture
            .root
            .join("independent-deadline-while-cli-stopped.json"),
        serde_json::to_vec_pretty(&inspected).unwrap(),
    )
    .unwrap();
    cli.signal(libc::SIGCONT);
    let report = fixture.finish(true);
    assert_eq!(report["stop_reason"], "original_deadline");
    let stopped = report["stop_ms"].as_u64().unwrap();
    assert!((expiry..=expiry + 250).contains(&stopped));
    assert_eq!(
        report["init_observation"]["absolute_deadline"],
        permit["permit"]["deadline"]
    );
    assert_eq!(report["init_observation"]["stop_reason"], "deadline");
    assert_eq!(report["io"]["frontend_delivery_incomplete"], true);
    assert_eq!(report["release"]["cleanup_debt"], false);

    let mut debt = Fixture::start("attach-stall-debt", "ignore_eof", None);
    let prepared = debt.prepared();
    let permit = debt.permit(&prepared, 700);
    debt.start_workload(&permit);
    let cli = Witness::open(prepared["attach_cli_pid"].as_u64().unwrap() as u32);
    cli.signal(libc::SIGSTOP);
    let report = debt.finish(false);
    assert_eq!(report["stop_reason"], "original_deadline");
    assert_eq!(report["accepted_deadline"], permit["permit"]["deadline"]);
    assert_eq!(report["release"]["cleanup_debt"], true);
    assert_eq!(report["release"]["init_settled"], false);
    assert!(report["init_observation"].is_null());
    assert!(
        report["carrier_error"]
            .as_str()
            .unwrap()
            .contains("attach_cleanup_deadline")
    );
    // Removal and the original CLI join do not manufacture an init wait receipt.
    assert_eq!(report["release"]["exact_removal_acknowledged"], true);
    assert_eq!(report["release"]["attach_cli_joined"], true);

    let mut diagnostic = Fixture::start("diagnostic-write-failure", "echo", None);
    let prepared = diagnostic.prepared();
    let permit = diagnostic.permit(&prepared, 2000);
    diagnostic.start_workload(&permit);
    fs::write(
        diagnostic.root.join("container-final.json"),
        b"{\"test_injected_create_new_collision\":true}\n",
    )
    .unwrap();
    diagnostic.send(&json!({"kind":"stop"}));
    let report = diagnostic.finish(false);
    assert_eq!(report["diagnostic_write_failed"], true);
    assert_eq!(report["release"]["cleanup_debt"], false);
    assert_eq!(report["release"]["exact_removal_acknowledged"], true);
    assert_eq!(report["release"]["attach_cli_joined"], true);
}
#[path = "native_keeper/isolation.rs"]
mod isolation;
#[path = "native_keeper/live_ack.rs"]
mod live_ack;

#[path = "native_keeper/create_ack.rs"]
mod create_ack;
#[path = "native_keeper/lifecycle.rs"]
mod lifecycle;
