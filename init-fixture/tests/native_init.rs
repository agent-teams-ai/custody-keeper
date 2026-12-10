//! Independent literal client and OS observations of disposable native subjects.
//! No production DTOs, provider, workspace, or host-wide process lookup is used.
#![cfg(target_os = "linux")]
use serde_json::{Value, json};
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const HELLO: &[u8] = b"{\"kind\":\"protocol_hello\",\"handshake_version\":2,\"supported_protocol_versions\":[2,1]}\n";

fn binary() -> PathBuf {
    std::env::var_os("NATIVE_INIT_BINARY")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_custody-init-fixture")))
}

fn proc_fields(pid: u32) -> Option<Vec<String>> {
    match fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(stat) => Some(
            stat.rsplit_once(") ")
                .unwrap()
                .1
                .split_whitespace()
                .map(str::to_owned)
                .collect(),
        ),
        Err(error) if matches!(error.raw_os_error(), Some(libc::ENOENT | libc::ESRCH)) => None,
        Err(error) => panic!("original process observation failed: {error}"),
    }
}

struct Holder {
    pid: u32,
    birth: String,
    pidfd: OwnedFd,
}
impl Holder {
    fn observe(pid: u32, parent: u32) -> Self {
        let fields = proc_fields(pid).expect("actual child exists");
        assert_eq!(fields[1], parent.to_string(), "actual process parent");
        assert_eq!(
            fs::read_link(format!("/proc/{pid}/exe")).unwrap(),
            fs::canonicalize(binary()).unwrap()
        );
        // SAFETY: this pid came from the original controlled launch. Its pidfd
        // binds any later rescue to this particular process incarnation.
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
        assert!(fd >= 0, "pidfd_open: {}", io::Error::last_os_error());
        let holder = Self {
            pid,
            birth: fields[19].clone(),
            pidfd: unsafe { OwnedFd::from_raw_fd(fd as i32) },
        };
        assert!(
            holder.present(),
            "birth identity remains unchanged during capture"
        );
        holder
    }

    fn present(&self) -> bool {
        proc_fields(self.pid).is_some_and(|fields| fields[19] == self.birth)
    }

    fn rescue(&self) {
        // TEST-only rescue follows original init/Tini exit. It is separately
        // logged and never credited as the native owner's successful cleanup.
        eprintln!(
            "test_rescue original_pid={} birth={} signal=SIGKILL not_native_release=true",
            self.pid, self.birth
        );
        let result = unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                self.pidfd.as_raw_fd(),
                libc::SIGKILL,
                std::ptr::null::<libc::siginfo_t>(),
                0,
            )
        };
        if result < 0 {
            assert_eq!(io::Error::last_os_error().raw_os_error(), Some(libc::ESRCH));
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        while self.present() {
            let mut status = 0;
            let waited = unsafe { libc::waitpid(self.pid as i32, &mut status, libc::WNOHANG) };
            assert!(waited >= 0 || io::Error::last_os_error().raw_os_error() == Some(libc::ECHILD));
            assert!(
                Instant::now() < deadline,
                "test rescue failed to join original holder"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

struct Fixture {
    tini: Child,
    init: u32,
    client: Option<UnixStream>,
    reader: Option<BufReader<UnixStream>>,
    output: Vec<u8>,
    holders: Vec<Holder>,
    finished: bool,
}

impl Fixture {
    fn new(block_ack: bool) -> (Self, usize) {
        Self::with_descriptor_limit(block_ack, None)
    }

    fn with_descriptor_limit(block_ack: bool, descriptor_limit: Option<u64>) -> (Self, usize) {
        // This outer TEST owner adopts only its created subjects, to explicitly
        // join the negative case's retained holder after original Tini exit.
        assert_eq!(
            unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) },
            0
        );
        let (client, mut child_channel) = UnixStream::pair().unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        client
            .set_write_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut prefilled = 0;
        if block_ack {
            child_channel.set_nonblocking(true).unwrap();
            let size = 4096_i32;
            assert_eq!(
                unsafe {
                    libc::setsockopt(
                        child_channel.as_raw_fd(),
                        libc::SOL_SOCKET,
                        libc::SO_SNDBUF,
                        std::ptr::from_ref(&size).cast(),
                        std::mem::size_of_val(&size) as libc::socklen_t,
                    )
                },
                0
            );
            loop {
                match child_channel.write(&[b'x'; 4096]) {
                    Ok(count) => {
                        prefilled += count;
                        assert!(prefilled < 65536);
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                    other => panic!("cannot saturate test control socket: {other:?}"),
                }
            }
        }
        let inherited = child_channel.as_raw_fd();
        let tini_path = std::env::var_os("NATIVE_INIT_TINI")
            .expect("real pinned Tini is required; this lane must not skip");
        let mut command = Command::new(tini_path);
        command
            .args(["-s", "--"])
            .arg(binary())
            .args(["--control-fd", "3"])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // SAFETY: only async-signal-safe descriptor operations occur in the
        // child between fork and exec; the borrowed socket remains live here.
        unsafe {
            command.pre_exec(move || {
                if libc::dup2(inherited, 3) < 0 || libc::fcntl(3, libc::F_SETFD, 0) < 0 {
                    return Err(io::Error::last_os_error());
                }
                if let Some(limit) = descriptor_limit {
                    let limit = libc::rlimit {
                        rlim_cur: limit,
                        rlim_max: limit,
                    };
                    if libc::setrlimit(libc::RLIMIT_NOFILE, &limit) < 0 {
                        return Err(io::Error::last_os_error());
                    }
                }
                Ok(())
            });
        }
        let tini = command.spawn().unwrap();
        // Retain the original owner before any fallible bootstrap observation,
        // so a rejected/failed init is still joined during assertion unwind.
        let mut fixture = Self {
            tini,
            init: 0,
            client: Some(client),
            reader: None,
            output: Vec::new(),
            holders: Vec::new(),
            finished: false,
        };
        drop(child_channel);
        let mut line = String::new();
        BufReader::new(fixture.tini.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let startup: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(startup["kind"], "native_init_process");
        let init = startup["init_pid"].as_u64().unwrap() as u32;
        assert_eq!(proc_fields(init).unwrap()[1], fixture.tini.id().to_string());
        assert_eq!(
            fs::read_link(format!("/proc/{init}/exe")).unwrap(),
            fs::canonicalize(binary()).unwrap()
        );
        fixture.init = init;
        fixture.reader = Some(BufReader::new(
            fixture.client.as_ref().unwrap().try_clone().unwrap(),
        ));
        (fixture, prefilled)
    }

    fn send(&mut self, value: &Value) {
        let stream = self.client.as_mut().unwrap();
        serde_json::to_writer(&mut *stream, value).unwrap();
        stream.write_all(b"\n").unwrap();
    }

    fn next(&mut self) -> Value {
        let mut line = String::new();
        assert!(
            self.reader.as_mut().unwrap().read_line(&mut line).unwrap() > 0,
            "unexpected control EOF"
        );
        assert!(line.len() <= 65536);
        serde_json::from_str(&line).unwrap()
    }

    fn response(&mut self, id: &str) -> Value {
        loop {
            let frame = self.next();
            if frame["kind"] == "output" {
                let hex = frame["bytes_hex"].as_str().unwrap();
                self.output
                    .extend(hex.as_bytes().chunks_exact(2).map(|pair| {
                        u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
                    }));
                assert!(self.output.len() <= 16384);
            } else if frame["request_id"] == id {
                return frame;
            } else {
                panic!("unexpected frame: {frame}");
            }
        }
    }

    fn command(&mut self, id: &str, body: Value) -> Value {
        self.send(
            &json!({"protocol_version":2,"request_id":id,"attempt":"attempt-a",
            "purpose":"synthetic-workload","body":body}),
        );
        self.response(id)
    }

    fn hello(&mut self) {
        self.client.as_mut().unwrap().write_all(HELLO).unwrap();
        let ack = self.next();
        assert_eq!(ack["kind"], "protocol_hello_ack");
        assert_eq!(ack["selected_protocol_version"], 2);
    }

    fn launch(&mut self, mode: &str, lifetime: u64, cleanup: u64) -> Value {
        let frame = self.command(
            "start",
            json!({"kind":"start","launch":{
            "mode":mode,"lifetime_ms":lifetime,"cleanup_ms":cleanup}}),
        );
        assert_eq!(frame["result"], "ok", "{frame}");
        let pid = frame["observation"]["child_pid"].as_u64().unwrap() as u32;
        self.holders.push(Holder::observe(pid, self.init));
        assert_eq!(
            proc_fields(pid).unwrap()[2],
            pid.to_string(),
            "original process group"
        );
        assert!(
            matches!(fs::read_link(format!("/proc/{pid}/fd/3")), Err(error) if error.kind() == io::ErrorKind::NotFound),
            "control descriptor is absent from actual child"
        );
        frame
    }

    fn output_until(&mut self, marker: &str) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while !String::from_utf8_lossy(&self.output).contains(marker) {
            self.command("observe", json!({"kind":"query"}));
            assert!(
                Instant::now() < deadline,
                "missing native output {marker:?}"
            );
        }
    }

    fn disconnect(&mut self) {
        self.reader.take();
        self.client.take();
    }

    fn finish(&mut self) -> (ExitStatus, Value) {
        let deadline = Instant::now() + Duration::from_secs(7);
        let status = loop {
            if let Some(status) = self.tini.try_wait().unwrap() {
                break status;
            }
            assert!(
                Instant::now() < deadline,
                "original Tini handle did not finish"
            );
            std::thread::sleep(Duration::from_millis(2));
        };
        let mut stderr = String::new();
        self.tini
            .stderr
            .take()
            .unwrap()
            .take(8192)
            .read_to_string(&mut stderr)
            .unwrap();
        let observation: Value =
            serde_json::from_str(stderr.trim()).expect("one bounded native observation");
        assert_eq!(observation["kind"], "native_init_observation");
        assert_eq!(observation["init_pid"], self.init);
        eprintln!("native_observation {observation}");
        self.finished = true;
        (status, observation)
    }

    fn assert_released(&self, report: &Value) {
        assert_eq!(report["cleanup_debt"], false);
        assert_eq!(report["root_reaped"], true);
        assert_eq!(report["group_gone"], true);
        for holder in &self.holders {
            assert!(
                !holder.present(),
                "original holder still present: {}",
                holder.pid
            );
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.disconnect();
        if !self.finished {
            let deadline = Instant::now() + Duration::from_secs(3);
            while self.tini.try_wait().ok().flatten().is_none() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(2));
            }
            if self.tini.try_wait().ok().flatten().is_none() {
                eprintln!("test_rescue original_tini_handle=true not_native_release=true");
                let _ = self.tini.kill();
                let _ = self.tini.wait();
            }
        }
        for holder in &self.holders {
            if holder.present() {
                holder.rescue();
            }
        }
    }
}

#[test]
fn a01_rejection_and_blocked_hello_ack_cannot_launch() {
    let (mut invalid, _) = Fixture::new(false);
    invalid
        .client
        .as_mut()
        .unwrap()
        .write_all(b"{\"kind\":\"start\"}\n")
        .unwrap();
    assert_eq!(invalid.next()["kind"], "protocol_hello_rejected");
    let (status, report) = invalid.finish();
    assert!(status.success());
    assert_eq!(report["launches"], 0);

    let (mut blocked, prefilled) = Fixture::new(true);
    blocked.client.as_mut().unwrap().write_all(HELLO).unwrap();
    blocked.send(&json!({"protocol_version":2,"request_id":"pipelined","attempt":"attempt-a",
        "purpose":"synthetic-workload","body":{"kind":"start","launch":{"mode":"hold","lifetime_ms":1000,"cleanup_ms":800}}}));
    std::thread::sleep(Duration::from_millis(40));
    let descriptors: Vec<u32> = fs::read_dir(format!("/proc/{}/fd", blocked.init))
        .unwrap()
        .map(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_str()
                .unwrap()
                .parse()
                .unwrap()
        })
        .collect();
    assert!(
        descriptors.iter().all(|fd| *fd <= 3),
        "no child pipes are owned while the ACK is blocked: {descriptors:?}"
    );
    let mut drain = vec![0; prefilled];
    blocked
        .reader
        .as_mut()
        .unwrap()
        .read_exact(&mut drain)
        .unwrap();
    assert!(drain.iter().all(|byte| *byte == b'x'));
    assert_eq!(blocked.next()["kind"], "protocol_hello_ack");
    let start = blocked.response("pipelined");
    assert_eq!(start["result"], "ok");
    blocked.holders.push(Holder::observe(
        start["observation"]["child_pid"].as_u64().unwrap() as u32,
        blocked.init,
    ));
    let child_pipes = fs::read_dir(format!("/proc/{}/fd", blocked.init))
        .unwrap()
        .filter_map(|entry| {
            let entry = entry.unwrap();
            let fd: u32 = entry.file_name().to_str().unwrap().parse().unwrap();
            (fd > 3).then(|| fs::read_link(entry.path()).unwrap())
        })
        .filter(|path| path.to_string_lossy().starts_with("pipe:["))
        .count();
    assert_eq!(
        child_pipes, 3,
        "the paired positive launch establishes actual owned pipes"
    );
    blocked.disconnect();
    let (status, report) = blocked.finish();
    assert!(status.success());
    blocked.assert_released(&report);

    let (mut bad_config, _) = Fixture::new(false);
    bad_config.hello();
    for _ in 0..2 {
        let result = bad_config.command(
            "bad",
            json!({"kind":"start","launch":{"mode":"hold","lifetime_ms":0,"cleanup_ms":800}}),
        );
        assert_eq!(result["result"], "invalid_configuration");
        assert_eq!(
            result["observation"]["start_outcome"],
            "invalid_configuration"
        );
        assert_eq!(result["observation"]["launches"], 0);
    }
    bad_config.disconnect();
    assert_eq!(bad_config.finish().1["launches"], 0);

    // The fixed Node mode is available only through Docker StartBefore. This
    // actual inherited-FD carrier must refuse it before any child acquisition.
    let (mut node_carrier, _) = Fixture::new(false);
    node_carrier.hello();
    let refused = node_carrier.command(
        "node-carrier",
        json!({"kind":"start","launch":{
        "mode":"node_document","lifetime_ms":1000,"cleanup_ms":800}}),
    );
    assert_eq!(
        refused["result"],
        "node_document_requires_docker_test_carrier"
    );
    assert_eq!(refused["observation"]["launches"], 0);
    assert_eq!(refused["observation"]["child_pid"], Value::Null);
    node_carrier.disconnect();
    let (status, report) = node_carrier.finish();
    assert!(status.success());
    assert_eq!(report["launches"], 0);
    assert_eq!(report["child_pid"], Value::Null);
    assert_eq!(report["cleanup_debt"], false);

    // Real EMFILE during pre-spawn pipe preparation, not a mocked spawn result.
    // A repeated identity retains this failure and cannot become ready.
    let (mut no_pipes, _) = Fixture::with_descriptor_limit(false, Some(6));
    no_pipes.hello();
    for _ in 0..2 {
        let failed = no_pipes.command(
            "no-pipes",
            json!({"kind":"start","launch":{
            "mode":"hold","lifetime_ms":1000,"cleanup_ms":800}}),
        );
        assert_eq!(failed["result"], "pipe_configuration_failed");
        assert_eq!(
            failed["observation"]["start_outcome"],
            "pipe_configuration_failed"
        );
        assert_eq!(failed["observation"]["launches"], 0);
    }
    no_pipes.disconnect();
    assert_eq!(no_pipes.finish().1["launches"], 0);

    let tini = std::env::var_os("NATIVE_INIT_TINI").unwrap();
    let output = Command::new(tini)
        .args(["-s", "--"])
        .arg(binary())
        .args(["--control-fd", "3"])
        .env_clear()
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let report: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(report["launches"], 0);
    assert!(
        report["native_error"].as_str().unwrap().contains("9"),
        "unavailable inherited descriptor is refused"
    );
}

#[test]
fn a02_one_native_launch_private_descriptors_and_exact_replay() {
    let (mut fixture, _) = Fixture::new(false);
    fixture.hello();
    let first = fixture.launch("echo", 2000, 800);
    fixture.output_until("control_closed:true");
    let repeated = fixture.command(
        "start-again",
        json!({"kind":"start","launch":{"mode":"echo","lifetime_ms":2000,"cleanup_ms":800}}),
    );
    assert_eq!(repeated["result"], "ok");
    assert_eq!(
        repeated["observation"]["child_pid"],
        first["observation"]["child_pid"]
    );
    assert_eq!(repeated["observation"]["launches"], 1);
    let changed = fixture.command(
        "changed",
        json!({"kind":"start","launch":{"mode":"hold","lifetime_ms":2000,"cleanup_ms":800}}),
    );
    assert_eq!(changed["result"], "attempt_conflict");
    let written = fixture.command(
        "input-a",
        json!({"kind":"write","bytes_hex":"61637475616c2d706970650a"}),
    );
    assert_eq!(written["result"], "ok");
    fixture.output_until("actual-pipe\n");
    fixture.command("stop", json!({"kind":"stop"}));
    let (status, report) = fixture.finish();
    assert!(status.success());
    assert_eq!(report["launches"], 1);
    assert_eq!(report["writes"][0]["pipe_written_bytes"], 12);
    assert_eq!(report["writes"][0]["effect_outcome"], "unknown");
    fixture.assert_released(&report);
}

#[test]
fn a03_partial_input_peer_loss_preserves_original_written_bytes() {
    let (mut fixture, _) = Fixture::new(false);
    fixture.hello();
    fixture.launch("hold", 2000, 800);
    let bytes = "61".repeat(16384);
    assert_eq!(
        fixture.command("large-input", json!({"kind":"write","bytes_hex":bytes}))["result"],
        "ok"
    );
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
        let query = fixture.command("query", json!({"kind":"query"}));
        if query["observation"]["writes"][0]["pipe_written_bytes"] == 4096 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "expected real blocked bounded pipe"
        );
    }
    let replay = fixture.command("large-input", json!({"kind":"write","bytes_hex":bytes}));
    assert_eq!(replay["result"], "ok");
    assert_eq!(replay["observation"]["writes"].as_array().unwrap().len(), 1);
    assert_eq!(
        fixture.command("large-input", json!({"kind":"write","bytes_hex":"62"}))["result"],
        "write_conflict"
    );
    assert_eq!(
        fixture.command("another", json!({"kind":"write","bytes_hex":"62"}))["result"],
        "input_busy"
    );
    fixture.disconnect();
    let (status, report) = fixture.finish();
    assert!(status.success());
    assert_eq!(report["launches"], 1);
    assert_eq!(report["stop_reason"], "peer_loss");
    assert_eq!(report["writes"][0]["requested_bytes"], 16384);
    assert_eq!(report["writes"][0]["pipe_written_bytes"], 4096);
    assert_eq!(report["writes"][0]["outcome"], "partial");
    assert_eq!(report["writes"][0]["effect_outcome"], "unknown");
    assert_eq!(report["output_delivery_incomplete"], true);
    fixture.assert_released(&report);
}

#[test]
fn a04_stalled_output_and_input_limits_do_not_block_stop_or_wait() {
    let (mut oversized, _) = Fixture::new(false);
    oversized.hello();
    oversized.launch("hold", 1000, 800);
    let refusal = oversized.command(
        "oversized",
        json!({"kind":"write","bytes_hex":"61".repeat(16385)}),
    );
    assert_eq!(refusal["result"], "invalid_or_oversized_input");
    oversized.command("stop", json!({"kind":"stop"}));
    let (status, report) = oversized.finish();
    assert!(status.success());
    assert!(report["writes"].as_array().unwrap().is_empty());
    oversized.assert_released(&report);

    let (mut flood, _) = Fixture::new(false);
    flood.hello();
    flood.launch("flood", 400, 800);
    // Stop reading. Neither control nor child stdout progress is available to
    // the owner, but its accepted deadline and original signal/wait still run.
    let (status, report) = flood.finish();
    assert!(status.success());
    assert!(report["control_queue_peak_bytes"].as_u64().unwrap() <= 16384);
    assert!(report["stdout_queued_bytes"].as_u64().unwrap() <= 8192);
    assert!(report["stdout_bytes"].as_u64().unwrap() <= 8192 + 4096);
    assert_eq!(report["pipe_capacity_bytes"], 4096);
    assert!(matches!(
        report["stop_reason"].as_str(),
        Some("output_limit" | "deadline")
    ));
    assert_eq!(report["output_delivery_incomplete"], true);
    flood.assert_released(&report);
}

#[test]
fn a05_eof_first_tree_stop_uses_original_wait_and_tini_reaping() {
    let (mut fixture, _) = Fixture::new(false);
    fixture.hello();
    let started = fixture.launch("tree", 2000, 800);
    fixture.output_until("descendant:");
    let text = String::from_utf8(fixture.output.clone()).unwrap();
    let descendant: u32 = text
        .lines()
        .find_map(|line| line.strip_prefix("descendant:"))
        .unwrap()
        .parse()
        .unwrap();
    fixture.holders.push(Holder::observe(
        descendant,
        started["observation"]["child_pid"].as_u64().unwrap() as u32,
    ));
    let closed = fixture.command("close", json!({"kind":"close_input"}));
    assert_eq!(closed["observation"]["stdin_closed"], true);
    assert_eq!(closed["observation"]["root_reaped"], false);
    assert_eq!(closed["observation"]["group_gone"], false);
    let (status, report) = fixture.finish();
    assert!(status.success());
    assert_eq!(
        report["root_exit_code"], 0,
        "EOF allowed root exit before signals"
    );
    assert_eq!(report["root_exit_signal"], Value::Null);
    assert_eq!(report["signals_attempted"], json!(["SIGTERM", "SIGKILL"]));
    fixture.assert_released(&report);
}

#[test]
fn a06_original_deadline_controller_death_and_visible_cleanup_debt() {
    let (mut timed, _) = Fixture::new(false);
    timed.hello();
    let began = Instant::now();
    timed.launch("hold", 250, 800);
    std::thread::sleep(Duration::from_millis(160));
    let repeated = timed.command(
        "repeat",
        json!({"kind":"start","launch":{"mode":"hold","lifetime_ms":250,"cleanup_ms":800}}),
    );
    assert_eq!(repeated["result"], "ok");
    assert!(repeated["observation"]["elapsed_ms"].as_u64().unwrap() >= 150);
    let (status, report) = timed.finish();
    assert!(status.success());
    assert_eq!(report["stop_reason"], "deadline");
    assert_eq!(report["lifetime_ms"], 250);
    assert!(began.elapsed() < Duration::from_millis(1000));
    timed.assert_released(&report);

    let (mut loss, _) = Fixture::new(false);
    loss.hello();
    loss.launch("ignore_eof", 1000, 20);
    let inherited = loss.client.as_ref().unwrap().as_raw_fd();
    let parent = unsafe { libc::getpid() };
    // This controller performs only Linux descriptor/signal syscalls after
    // fork; it never touches the inherited Rust runtime. It owns the last copy.
    let controller = unsafe { libc::fork() };
    assert!(controller >= 0);
    if controller == 0 {
        unsafe {
            if libc::dup2(inherited, 3) < 0 {
                libc::_exit(91);
            }
            if libc::syscall(libc::SYS_close_range, 4_u32, u32::MAX, 0) < 0 {
                libc::_exit(92);
            }
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL, 0, 0, 0);
            if libc::getppid() != parent {
                libc::_exit(93);
            }
            loop {
                libc::pause();
            }
        }
    }
    loss.disconnect();
    assert_eq!(unsafe { libc::kill(controller, libc::SIGKILL) }, 0);
    let mut controller_status = 0;
    assert_eq!(
        unsafe { libc::waitpid(controller, &mut controller_status, 0) },
        controller
    );
    assert!(libc::WIFSIGNALED(controller_status));
    let (status, debt) = loss.finish();
    assert_eq!(status.code(), Some(2));
    assert_eq!(debt["stop_reason"], "peer_loss");
    assert_eq!(debt["lifetime_ms"], 1000);
    assert_eq!(debt["cleanup_debt"], true);
    assert_eq!(debt["root_reaped"], false);
    assert_eq!(debt["group_gone"], false);
    assert_eq!(debt["signals_attempted"], json!([]));
    assert!(
        loss.holders[0].present(),
        "actual failed cleanup retains the original live holder"
    );
    loss.holders[0].rescue();
    assert!(!loss.holders[0].present());
    assert_eq!(
        debt["cleanup_debt"], true,
        "test rescue cannot rewrite native debt"
    );
}
