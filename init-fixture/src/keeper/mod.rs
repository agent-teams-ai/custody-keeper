//! One live host TEST owner. These snapshots are not a recovery journal.
mod docker;
mod identity_reader;
mod io;
use custody_init_fixture::{clock, control::Control, protocol};
use docker::{Binding, Docker};
use io::{ChildIo, FRAME_LIMIT, FRONT_LIMIT, Lines, Queue};
use serde::Deserialize;
use serde_json::{Value, json};
use std::fs::{self, File, OpenOptions};
use std::io::{self as stdio, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    docker: PathBuf,
    curl: PathBuf,
    endpoint: String,
    image: String,
    evidence: PathBuf,
    attempt: String,
    mode: String,
    #[serde(default)]
    handshake_fault: HandshakeFault,
}
#[derive(Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum HandshakeFault {
    #[default]
    None,
    IncompatibleHello,
    DropHelloAck,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Permit {
    attempt: String,
    purpose: String,
    binding: Binding,
    deadline: clock::Deadline,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Dispatch {
        permit: Box<Permit>,
    },
    Write {
        request_id: String,
        bytes_hex: String,
    },
    Query,
    Stop,
}
fn save(root: &Path, name: &str, value: &Value) -> stdio::Result<()> {
    let bytes = serde_json::to_vec_pretty(value)?;
    if bytes.len() > FRAME_LIMIT {
        return Err(stdio::Error::other("evidence_limit"));
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(root.join(name))?;
    file.write_all(&bytes)?;
    file.write_all(b"\n")
}
fn load(path: &Path) -> stdio::Result<Config> {
    let mut bytes = Vec::new();
    File::open(path)?.take(8193).read_to_end(&mut bytes)?;
    if bytes.len() > 8192 {
        return Err(stdio::Error::other("configuration_limit"));
    }
    let config: Config = serde_json::from_slice(&bytes)?;
    let metadata = fs::symlink_metadata(&config.evidence)?;
    if !metadata.is_dir()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o077 != 0
        || !docker::image_id(&config.image)
        || !protocol::valid_key(&config.attempt)
        || !matches!(
            config.mode.as_str(),
            "echo" | "hold" | "flood" | "tree" | "ignore_eof"
        )
    {
        return Err(stdio::Error::other("closed_test_configuration_required"));
    }
    Ok(config)
}
struct Session {
    permit: Option<Box<Permit>>,
    hello: bool,
    prepared: bool,
    init_pid: Option<u64>,
    init_final: Option<Value>,
    latest: Option<Value>,
    stop_reason: Option<&'static str>,
    stop_ms: Option<u64>,
    accepted_ms: Option<u64>,
    controller_lost_ms: Option<u64>,
    frontend_incomplete: bool,
    backend_incomplete: bool,
    frontend_connected: bool,
    refused: usize,
    commands: usize,
    start_frames: usize,
    handshake_refused: bool,
    ack_discarded: bool,
    frontend: Queue,
    backend: Queue,
    frontend_input: Lines,
    stdout: Lines,
    stderr: Lines,
}
impl Session {
    fn new() -> Self {
        Self {
            permit: None,
            hello: false,
            prepared: false,
            init_pid: None,
            init_final: None,
            latest: None,
            stop_reason: None,
            stop_ms: None,
            accepted_ms: None,
            controller_lost_ms: None,
            frontend_incomplete: false,
            backend_incomplete: false,
            frontend_connected: true,
            refused: 0,
            commands: 0,
            start_frames: 0,
            handshake_refused: false,
            ack_discarded: false,
            frontend: Queue::new(FRONT_LIMIT),
            backend: Queue::new(FRAME_LIMIT),
            frontend_input: Lines::default(),
            stdout: Lines::default(),
            stderr: Lines::default(),
        }
    }
    fn send(&mut self, value: &Value) {
        if !self.frontend_connected || self.frontend.json(value).is_err() {
            self.frontend_incomplete = true;
        }
    }
    fn refuse(&mut self, reason: &'static str) {
        self.refused += 1;
        self.send(&json!({"kind":"refused", "reason":reason}));
    }
    fn stop(&mut self, backend: &mut ChildIo, reason: &'static str, now: u64) {
        if self.stop_ms.is_none() {
            self.stop_ms = Some(now);
            self.stop_reason = Some(reason);
            self.backend_incomplete |= self.backend.pending();
            // EOF first. Docker CLI TERM would forward a signal to the container.
            backend.input.take();
        }
    }
    fn lose_controller(&mut self, backend: &mut ChildIo, now: u64) {
        self.frontend_connected = false;
        self.frontend_incomplete = true;
        self.controller_lost_ms.get_or_insert(now);
        self.stop(backend, "controller_loss", now);
    }

    fn original_observation(&self, value: &Value, config: &Config) -> bool {
        if self.init_pid.is_none()
            || value["init_pid"] != json!(self.init_pid)
            || !value["launches"].as_u64().is_some_and(|count| count <= 1)
        {
            return false;
        }
        match &self.permit {
            Some(permit) => {
                value["attempt"] == config.attempt
                    && value["purpose"] == "synthetic-workload"
                    && value["absolute_deadline"] == json!(permit.deadline)
            }
            None => {
                value["launches"] == 0
                    && value["attempt"].is_null()
                    && value["absolute_deadline"].is_null()
            }
        }
    }

    fn request(&mut self, value: Value, binding: &Binding, config: &Config) -> stdio::Result<()> {
        self.commands += 1;
        if self.commands > 64 {
            return Err(stdio::Error::other("frontend_command_limit"));
        }
        let request = match serde_json::from_value::<Request>(value) {
            Ok(request) => request,
            Err(_) => {
                self.refuse("invalid_request");
                return Ok(());
            }
        };
        if self.stop_ms.is_some() {
            self.refuse("owner_stopped");
            return Ok(());
        }
        match request {
            Request::Dispatch { permit } => {
                if !self.prepared {
                    self.refuse("init_not_prepared");
                } else if permit.binding != *binding
                    || permit.attempt != config.attempt
                    || permit.purpose != "synthetic-workload"
                {
                    self.refuse("dispatch_identity_mismatch");
                } else if let Some(original) = &self.permit {
                    if original != &permit {
                        self.refuse("original_dispatch_conflict");
                    } else {
                        self.send(&json!({"kind":"dispatch_retained","deadline":original.deadline,"observation":self.latest}));
                    }
                } else {
                    let remaining = permit.deadline.remaining(&binding.daemon.peer.boot_id);
                    if !remaining.is_ok_and(|value| (100..=5000).contains(&value)) {
                        self.refuse("original_deadline_refused");
                    } else {
                        self.backend.json(&json!({"protocol_version":2,"request_id":"original-start","attempt":config.attempt,
                            "purpose":"synthetic-workload","body":{"kind":"start_before","launch":{"mode":config.mode,
                            "lifetime_ms":5000,"cleanup_ms":800},"deadline":permit.deadline}}))?;
                        self.accepted_ms = Some(clock::now_ms()?);
                        self.permit = Some(permit);
                        self.start_frames = 1;
                    }
                }
            }
            Request::Write {
                request_id,
                bytes_hex,
            } => if self.permit.is_none() {
                self.refuse("dispatch_required");
            } else if !protocol::valid_key(&request_id)
                || protocol::decode_hex(&bytes_hex).is_none()
            {
                self.refuse("invalid_input");
            } else if self
                .backend
                .json(
                    &json!({"protocol_version":2,"request_id":request_id,"attempt":config.attempt,
                    "purpose":"synthetic-workload","body":{"kind":"write","bytes_hex":bytes_hex}}),
                )
                .is_err()
            {
                self.refuse("backend_queue_full");
            },
            Request::Query => {
                self.send(&json!({"kind":"keeper_observation","observation":self.latest,
                    "deadline":self.permit.as_ref().map(|value| &value.deadline),"start_frames":self.start_frames}));
                if self.permit.is_some() {
                    let _ = self.backend.json(&json!({"protocol_version":2,"request_id":"observe","attempt":config.attempt,
                        "purpose":"synthetic-workload","body":{"kind":"query"}}));
                }
            }
            Request::Stop => {
                return Err(stdio::Error::new(
                    stdio::ErrorKind::Interrupted,
                    "controller_stop",
                ));
            }
        }
        Ok(())
    }

    fn serve(
        &mut self,
        control: &mut Control,
        child: &mut ChildIo,
        binding: &Binding,
        config: &Config,
    ) -> stdio::Result<()> {
        self.backend.json(&json!({"kind":"protocol_hello","handshake_version":2,
            "supported_protocol_versions":if config.handshake_fault == HandshakeFault::IncompatibleHello {vec![99]} else {vec![2,1]}}))?;
        let opened = Instant::now();
        loop {
            let now = clock::now_ms()?;
            // Deadlines are checked before every bounded IO iteration, even
            // with unread frontend replies or a completely stalled attach.
            if self
                .permit
                .as_ref()
                .is_some_and(|value| now >= value.deadline.expires_ms)
            {
                self.stop(child, "original_deadline", now);
            }
            if self.permit.is_none() && opened.elapsed() >= Duration::from_secs(2) {
                self.stop(child, "preparation_timeout", now);
            }
            if self.frontend_connected {
                if self.frontend.flush(control).is_err() {
                    self.lose_controller(child, now);
                } else {
                    match self.frontend_input.next(control) {
                        Ok(Some(value)) => {
                            if let Err(error) = self.request(value, binding, config) {
                                if error.kind() == stdio::ErrorKind::Interrupted {
                                    self.stop(child, "requested", now);
                                } else {
                                    self.stop(child, "frontend_refused", now);
                                }
                            }
                        }
                        Ok(None) => {}
                        Err(_) => self.lose_controller(child, now),
                    }
                    if self.frontend_input.eof {
                        self.lose_controller(child, now);
                    }
                }
            }
            if let Some(input) = child.input.as_mut()
                && self.backend.flush(input).is_err()
            {
                self.stop(child, "backend_input_lost", now);
            }
            let read_limit =
                if config.handshake_fault == HandshakeFault::DropHelloAck && !self.ack_discarded {
                    1
                } else {
                    4096
                };
            let frame = self.stdout.next_with_limit(&mut child.output, read_limit)?;
            if config.handshake_fault == HandshakeFault::DropHelloAck
                && self.stdout.total > 0
                && !self.ack_discarded
            {
                self.ack_discarded = true;
                self.stop(child, "incomplete_hello_ack", now);
            }
            if let Some(value) = frame {
                match value["kind"].as_str() {
                    Some("protocol_hello_ack")
                        if !self.hello && value["selected_protocol_version"] == 2 =>
                    {
                        if !self.ack_discarded {
                            self.hello = true;
                        }
                    }
                    Some("protocol_hello_rejected") => {
                        self.handshake_refused = true;
                        self.stop(child, "protocol_refused", now);
                    }
                    Some("result") if self.hello => {
                        if !self.original_observation(&value["observation"], config) {
                            return Err(stdio::Error::other("init_observation_identity_mismatch"));
                        }
                        self.latest = Some(value["observation"].clone());
                        self.send(&json!({"kind":"init_result","result":value}));
                    }
                    Some("output") if self.hello => {
                        self.send(&json!({"kind":"init_output","output":value}))
                    }
                    _ => return Err(stdio::Error::other("unexpected_init_frame")),
                }
            }
            if let Some(value) = self.stderr.next(&mut child.error)? {
                match value["kind"].as_str() {
                    Some("native_init_process") if self.init_pid.is_none() => {
                        if value["clock"] != "CLOCK_MONOTONIC"
                            || value["boot_id"] != binding.daemon.peer.boot_id
                            || value["time_namespace"] != clock::time_namespace()?
                        {
                            return Err(stdio::Error::other("init_clock_domain_mismatch"));
                        }
                        self.init_pid = value["init_pid"]
                            .as_u64()
                            .filter(|pid| *pid > 1 && *pid <= u64::from(u32::MAX));
                        if self.init_pid.is_none() {
                            return Err(stdio::Error::other("invalid_init_identity"));
                        }
                    }
                    Some("native_init_observation") if self.init_final.is_none() => {
                        if !self.original_observation(&value, config) {
                            return Err(stdio::Error::other("final_init_identity_mismatch"));
                        }
                        self.init_final = Some(value)
                    }
                    _ => return Err(stdio::Error::other("unexpected_init_diagnostic")),
                }
            }
            if self.hello && self.init_pid.is_some() && !self.prepared && self.stop_ms.is_none() {
                self.prepared = true;
                self.send(&json!({"kind":"prepared","binding":binding,"init_pid":self.init_pid,
                    "clock":"CLOCK_MONOTONIC","time_namespace":clock::time_namespace()?,"keeper_pid":std::process::id(),"attach_cli_pid":child.child.id()}));
            }
            if let Some(status) = child.poll()?
                && self.stdout.eof
                && self.stderr.eof
            {
                return if status.success() {
                    Ok(())
                } else {
                    Err(stdio::Error::other("original_attach_failed"))
                };
            }
            if self
                .stop_ms
                .is_some_and(|at| now.saturating_sub(at) >= 1500)
            {
                return Err(stdio::Error::new(
                    stdio::ErrorKind::TimedOut,
                    "attach_cleanup_deadline",
                ));
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

pub fn run() -> stdio::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 4 || args[0] != "--config" || args[2] != "--control-fd" || args[3] != "3" {
        return Err(stdio::Error::other(
            "explicit_test_configuration_and_fd_required",
        ));
    }
    let config = load(Path::new(&args[1]))?;
    let mut control = Control::inherited(3)?;
    let docker = match Docker::open(
        &config.docker,
        &config.curl,
        &config.endpoint,
        &config.evidence,
    ) {
        Ok(docker) => docker,
        Err(error) => {
            // No create has been attempted. Failure to retain diagnostics must
            // not replace the original bounded command failure.
            let _ = save(
                &config.evidence,
                "bootstrap-failure.json",
                &json!({"stage":"open_original_docker_endpoint",
                "create_attempted":false,"error_kind":format!("{:?}",error.kind()),"error":error.to_string()}),
            );
            return Err(error);
        }
    };
    // This first carrier experiment has a live owner and disposable resources.
    // Lost-create/recovery windows require the next process-crash journal slice.
    let id = match docker.create(&config.image, &config.attempt) {
        Ok(id) => id,
        Err(error) => {
            save(
                &config.evidence,
                "report.json",
                &json!({"kind":"host_keeper_test_observation",
                "attempt":config.attempt,"create_outcome":"unknown","cleanup_debt":true,
                "daemon":docker.daemon,"error_kind":format!("{:?}", error.kind())}),
            )?;
            return Err(error);
        }
    };
    let mut session = Session::new();
    let mut binding = None;
    let mut backend: Option<ChildIo> = None;
    let result = (|| -> stdio::Result<()> {
        save(
            &config.evidence,
            "created.json",
            &json!({"container_id":id,"image_id":config.image,
            "daemon":docker.daemon,"attempt":config.attempt,"journal_qualified":false}),
        )?;
        let inspected = docker.inspect(&id)?;
        save(&config.evidence, "container-before.json", &inspected)?;
        if inspected["State"]["Status"] != "created"
            || inspected["State"]["Running"] != false
            || inspected["State"]["Pid"] != 0
        {
            return Err(stdio::Error::other(
                "attach_requires_original_created_container",
            ));
        }
        binding = Some(docker.bind(&inspected, &id, &config.image)?);
        // Docker CLI v28's start -ai establishes attach before ContainerStart.
        // No signal forwarding is invoked by this owner: stdin EOF comes first.
        backend = Some(ChildIo::spawn(docker.command(&[
            "start",
            "--attach",
            "--interactive",
            &id,
        ]))?);
        session.serve(
            &mut control,
            backend.as_mut().expect("owned original CLI"),
            binding.as_ref().expect("checked binding"),
            &config,
        )
    })();
    if let Some(child) = backend.as_mut() {
        if result.is_err() {
            session.backend_incomplete |= session.backend.pending();
            if session.stop_reason.is_none() {
                session.stop_reason = Some("carrier_error");
                session.stop_ms = clock::now_ms().ok();
            }
        }
        child.input.take();
    }
    let final_inspect = docker.inspect(&id);
    let diagnostic = match &final_inspect {
        Ok(value) => save(&config.evidence, "container-final.json", value),
        Err(_) => Ok(()),
    };
    // Removal may stop an unsettled namespace. That remains separate from an
    // init receipt; it cannot repair a missing original wait or lost observation.
    let removal = docker.remove(&id);
    let cli_joined = match backend.as_mut() {
        Some(child) => child.kill_and_join().unwrap_or(false),
        None => true,
    };
    let init_settled = session.init_final.as_ref().is_some_and(|value| {
        value["cleanup_debt"] == false
            && (value["launches"] == 0
                || (value["root_reaped"] == true
                    && value["group_gone"] == true
                    && value["stdin_closed"] == true))
    });
    let debt = !init_settled || !cli_joined || removal.is_err();
    session.frontend_incomplete |= session.frontend.pending();
    session.backend_incomplete |= session.backend.pending();
    let io_report = json!({"frontend_queue_peak_bytes":session.frontend.peak,"backend_queue_peak_bytes":session.backend.peak,
        "frontend_input_peak_bytes":session.frontend_input.peak,"backend_output_peak_bytes":session.stdout.peak,
        "backend_stderr_peak_bytes":session.stderr.peak,"frontend_written_bytes":session.frontend.written,
        "backend_transport_written_bytes":session.backend.written,"backend_stdout_read_bytes":session.stdout.total,
        "backend_stderr_read_bytes":session.stderr.total,"frontend_delivery_incomplete":session.frontend_incomplete,
        "backend_delivery_incomplete":session.backend_incomplete,"backend_stdin_closed":backend.as_ref().is_none_or(|value| value.input.is_none())});
    let release = json!({"attach_cli_pid":backend.as_ref().map(|value| value.child.id()),"attach_cli_joined":cli_joined,
        "attach_cli_exit_code":backend.as_ref().and_then(|value| value.status.and_then(|status| status.code())),
        "container_final_state":final_inspect.as_ref().ok().map(|value| &value["State"]),
        "exact_removal_acknowledged":removal.is_ok(),"original_absent_from_exact_id_listing":removal.is_ok(),
        "init_settled":init_settled,"cleanup_debt":debt});
    let report = json!({"kind":"host_keeper_test_observation","scope":"live-owner-carrier-test",
        "keeper_pid":std::process::id(),"attempt":config.attempt,"purpose":"synthetic-workload",
        "binding":binding,"container_id":id,"image_id":config.image,
        "carrier":"docker_cli_start_attach_interactive","clock":"CLOCK_MONOTONIC",
        "same_boot_only":true,"time_namespace":clock::time_namespace().ok(),"suspend_time_qualified":false,"recovery_qualified":false,
        "daemon_generation_qualified":false,
        "accepted_deadline":session.permit.as_ref().map(|value| &value.deadline),
        "accepted_ms":session.accepted_ms,"stop_ms":session.stop_ms,"stop_reason":session.stop_reason,
        "controller_lost_ms":session.controller_lost_ms,"init_pid":session.init_pid,
        "init_observation":session.init_final,"latest_observation":session.latest,
        "start_frames_queued":session.start_frames,"refused_requests":session.refused,"frontend_requests":session.commands,
        "handshake_refused":session.handshake_refused,"ack_discarded_after_actual_byte":session.ack_discarded,
        "io":io_report,"release":release,"diagnostic_write_failed":diagnostic.is_err(),
        "carrier_error":result.as_ref().err().map(|error| format!("{:?}:{}", error.kind(), error)),
        "cleanup_error":removal.as_ref().err().map(|error| format!("{:?}:{}", error.kind(), error))});
    save(&config.evidence, "report.json", &report)?;
    if debt || result.is_err() || diagnostic.is_err() {
        return Err(stdio::Error::other("test_scope_failed_or_cleanup_debt"));
    }
    Ok(())
}
