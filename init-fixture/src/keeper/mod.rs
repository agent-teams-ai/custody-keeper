//! Closed host TEST owner with one original intent and cleanup-only recovery.
mod client_protocol;
mod docker;
mod identity_reader;
mod io;
mod io_probe;
mod journal;
use custody_init_fixture::{clock, control::Control, protocol};
use docker::{Binding, CreateSpec, Docker, ReadOnlySource, RelayRoute};
use io::{ChildIo, FRAME_LIMIT, FRONT_LIMIT, Lines, Queue};
pub use io_probe::run as run_child_io_probe;
use journal::{Journal, Point};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::{self as stdio, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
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
    #[serde(default)]
    preparation_profile: journal::PreparationProfile,
    #[serde(default)]
    journal_fault: Option<journal::Fault>,
    #[serde(default)]
    create_relay: Option<String>,
    #[serde(default)]
    read_only_source: bool,
    #[serde(default)]
    recovery: Option<String>,
    #[serde(default)]
    recovery_hold_lock: bool,
    #[serde(default)]
    reply_loss: ReplyLoss,
}
#[derive(Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum ReplyLoss {
    #[default]
    None,
    Start,
    InputProgress,
}
#[derive(Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum HandshakeFault {
    #[default]
    None,
    IncompatibleHello,
    DropHelloAck,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Permit {
    attempt: String,
    purpose: String,
    binding: Binding,
    deadline: clock::Deadline,
}
fn config_identity(c: &Config) -> journal::ConfigIdentity {
    journal::ConfigIdentity {
        schema: "keeper-test-config-v1".into(),
        attempt: c.attempt.clone(),
        purpose: "synthetic-workload".into(),
        docker: c.docker.clone(),
        curl: c.curl.clone(),
        endpoint: c.endpoint.clone(),
        evidence: c.evidence.clone(),
        image: c.image.clone(),
        mode: c.mode.clone(),
        read_only_source: c.read_only_source,
        preparation_profile: c.preparation_profile,
        create_relay: c.create_relay.clone(),
    }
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
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClientRequest {
    protocol_version: u16,
    request: Request,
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
fn load(path: &Path) -> stdio::Result<(Config, String)> {
    // Refuse special files before a potentially blocking read. The caller's
    // pathname preflight cannot establish the identity of this reopened file.
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() > 8192 {
        return Err(stdio::Error::other(
            "bounded_regular_configuration_required",
        ));
    }
    let mut bytes = Vec::new();
    file.take(8193).read_to_end(&mut bytes)?;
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
        || !config.docker.is_absolute()
        || !config.curl.is_absolute()
        || !config.evidence.is_absolute()
        || config.recovery.as_ref().is_some_and(|value| {
            !protocol::valid_key(value) || value.contains('/') || value == "." || value == ".."
        })
        || !matches!(
            config.mode.as_str(),
            "echo" | "hold" | "flood" | "tree" | "ignore_eof" | "node_document"
        )
    {
        return Err(stdio::Error::other("closed_test_configuration_required"));
    }
    if let Some(fault) = config.journal_fault
        && fault.action == journal::Action::HoldReservationAck
        && (fault.point != Point::Reservation
            || config.preparation_profile != journal::PreparationProfile::HeldAck1s)
    {
        return Err(stdio::Error::other("closed_reservation_ack_fault_required"));
    }
    // Bind the exact bytes actually parsed, never a second pathname read.
    Ok((config, journal::bytes_fingerprint(&bytes)))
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
    write_frames: usize,
    handshake_refused: bool,
    ack_discarded: bool,
    reply_discarded: bool,
    workload_observed: bool,
    request_failure: Option<Value>,
    frontend: Queue,
    backend: Queue,
    frontend_input: Lines,
    preparation_pending: VecDeque<Value>,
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
            write_frames: 0,
            handshake_refused: false,
            ack_discarded: false,
            reply_discarded: false,
            workload_observed: false,
            request_failure: None,
            frontend: Queue::new(FRONT_LIMIT),
            backend: Queue::new(FRAME_LIMIT),
            frontend_input: Lines::default(),
            preparation_pending: VecDeque::new(),
            stdout: Lines::default(),
            stderr: Lines::default(),
        }
    }
    fn send(&mut self, value: &Value) {
        let mut value = value.clone();
        value["protocol_version"] = json!(client_protocol::VERSION);
        if !self.frontend_connected || self.frontend.json(&value).is_err() {
            self.frontend_incomplete = true;
        }
    }
    fn refuse(&mut self, reason: &'static str) {
        self.refused += 1;
        self.send(&json!({"kind":"refused", "reason":reason}));
    }
    fn stop(
        &mut self,
        backend: &mut ChildIo,
        reason: &'static str,
        now: u64,
        journal: &mut Journal,
    ) {
        journal.record.cutoff = true;
        if self.stop_ms.is_none() {
            self.stop_ms = Some(now);
            self.stop_reason = Some(reason);
            self.backend_incomplete |= self.backend.pending();
            // EOF first. Docker CLI TERM would forward a signal to the container.
            backend.input.take();
        }
    }
    fn lose_controller(&mut self, backend: &mut ChildIo, now: u64, journal: &mut Journal) {
        self.frontend_connected = false;
        self.frontend_incomplete = true;
        self.controller_lost_ms.get_or_insert(now);
        self.stop(backend, "controller_loss", now, journal);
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

    fn preparation_control(
        &mut self,
        control: &mut Control,
        journal: &mut Journal,
    ) -> stdio::Result<()> {
        let result = (|| {
            journal.preparation_authority()?;
            loop {
                let before = self.frontend_input.total;
                let frame = self.frontend_input.next(control)?;
                // Bound all bytes read during preparation, including partial
                // input and buffered frames, rather than only parsed values.
                if self.frontend_input.total > FRAME_LIMIT as u64 {
                    return Err(stdio::Error::other("preparation_input_limit"));
                }
                if self.frontend_input.eof {
                    return Err(stdio::Error::other("original_controller_lost"));
                }
                if let Some(value) = frame {
                    if self.preparation_pending.len() >= 64 {
                        return Err(stdio::Error::other("frontend_command_limit"));
                    }
                    if let Ok(envelope) = serde_json::from_value::<ClientRequest>(value.clone())
                        && envelope.protocol_version == client_protocol::VERSION
                        && matches!(envelope.request, Request::Stop)
                    {
                        return Err(stdio::Error::new(
                            stdio::ErrorKind::Interrupted,
                            "controller_stop",
                        ));
                    }
                    self.preparation_pending.push_back(value);
                } else if self.frontend_input.total == before {
                    break;
                }
                // Drain queued complete Stop even behind Query/partial reads.
                // The lifetime count/byte bounds make this nonblocking finite work.
            }
            journal.preparation_authority()
        })();
        if result.is_err() {
            journal.record.cutoff = true;
        }
        result
    }

    fn request(
        &mut self,
        value: Value,
        binding: &Binding,
        config: &Config,
        journal: &mut Journal,
    ) -> stdio::Result<()> {
        self.commands += 1;
        if self.commands > 64 {
            return Err(stdio::Error::other("frontend_command_limit"));
        }
        let request = match serde_json::from_value::<ClientRequest>(value) {
            Ok(envelope) if envelope.protocol_version == client_protocol::VERSION => {
                envelope.request
            }
            Ok(_) => {
                self.refuse("client_protocol_version_mismatch");
                return Ok(());
            }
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
                    let remaining =
                        clock::remaining(&permit.deadline, &binding.daemon.peer.boot_id);
                    if !remaining.is_ok_and(|value| (100..=5000).contains(&value)) {
                        self.refuse("original_deadline_refused");
                    } else {
                        journal.preparation_authority()?;
                        let accepted_ms = clock::now_ms()?;
                        journal.record.workload = Some(journal::WorkloadIntent {
                            accepted_ms,
                            permit: (*permit).clone(),
                            launch_fingerprint: journal::fingerprint(&(&config.mode, &permit))?,
                        });
                        journal.commit(Point::WorkloadIntent)?;
                        journal.preparation_authority()?;
                        journal.workload_authority()?;
                        self.backend.json(&json!({"protocol_version":2,"request_id":"original-start","attempt":config.attempt,
                            "purpose":"synthetic-workload","body":{"kind":"start_before","launch":{"mode":config.mode,
                            "lifetime_ms":5000,"cleanup_ms":800},"deadline":permit.deadline}}))?;
                        self.accepted_ms = Some(accepted_ms);
                        self.permit = Some(permit);
                        self.start_frames = 1;
                    }
                }
            }
            Request::Write {
                request_id,
                bytes_hex,
            } => {
                if self.permit.is_none() {
                    self.refuse("dispatch_required");
                } else if !protocol::valid_key(&request_id)
                    || protocol::decode_hex(&bytes_hex).is_none()
                {
                    self.refuse("invalid_input");
                } else {
                    let bytes = protocol::decode_hex(&bytes_hex).expect("validated input");
                    match journal.input_intent(&request_id, &bytes)? {
                    journal::InputDecision::Conflict => self.refuse("original_input_conflict"),
                    journal::InputDecision::Limit => self.refuse("retained_input_limit"),
                    journal::InputDecision::Retained => self.send(&json!({"kind":"input_retained","request_id":request_id,"observation":self.latest})),
                    journal::InputDecision::New => {
                        journal.workload_authority()?;
                        self.backend.json(&json!({"protocol_version":2,"request_id":request_id,"attempt":config.attempt,
                            "purpose":"synthetic-workload","body":{"kind":"write","bytes_hex":bytes_hex}}))?;
                        self.write_frames += 1;
                    }
                }
                }
            }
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
        journal: &mut Journal,
    ) -> stdio::Result<()> {
        self.backend.json(&json!({"kind":"protocol_hello","handshake_version":2,
            "supported_protocol_versions":if config.handshake_fault == HandshakeFault::IncompatibleHello {vec![99]} else {vec![2,1]}}))?;
        let opened = Instant::now();
        let mut request_error = None;
        loop {
            let now = clock::now_ms()?;
            // Deadlines are checked before every bounded IO iteration, even
            // with unread frontend replies or a completely stalled attach.
            if self
                .permit
                .as_ref()
                .is_some_and(|value| now >= value.deadline.expires_ms)
            {
                self.stop(child, "original_deadline", now, journal);
            }
            if self.permit.is_none() && opened.elapsed() >= Duration::from_secs(2) {
                self.stop(child, "preparation_timeout", now, journal);
            }
            if self.permit.is_none() && now >= journal.record.preparation.deadline.expires_ms {
                self.stop(child, "original_preparation_deadline", now, journal);
            }
            if self.frontend_connected {
                if self.frontend.flush(control).is_err() {
                    self.lose_controller(child, now, journal);
                } else {
                    let frame = match self.preparation_pending.pop_front() {
                        Some(value) => Ok(Some(value)),
                        None => self.frontend_input.next(control),
                    };
                    match frame {
                        Ok(Some(value)) => {
                            if let Err(error) = self.request(value, binding, config, journal) {
                                if error.kind() == stdio::ErrorKind::Interrupted {
                                    self.stop(child, "requested", now, journal);
                                } else {
                                    if request_error.is_none() {
                                        self.request_failure = Some(
                                            json!({"kind":format!("{:?}",error.kind()),
                                            "errno":error.raw_os_error(),"message":error.to_string()}),
                                        );
                                        request_error = Some(error);
                                    }
                                    self.stop(child, "frontend_refused", now, journal);
                                }
                            }
                        }
                        Ok(None) => {}
                        Err(_) => self.lose_controller(child, now, journal),
                    }
                    if self.frontend_input.eof {
                        self.lose_controller(child, now, journal);
                    }
                }
            }
            if let Some(input) = child.input.as_mut()
                && self.backend.flush(input).is_err()
            {
                self.stop(child, "backend_input_lost", now, journal);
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
                self.stop(child, "incomplete_hello_ack", now, journal);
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
                        self.stop(child, "protocol_refused", now, journal);
                    }
                    Some("result") if self.hello => {
                        if !self.original_observation(&value["observation"], config) {
                            return Err(stdio::Error::other("init_observation_identity_mismatch"));
                        }
                        self.latest = Some(value["observation"].clone());
                        if value["observation"]["launches"] == 1 && !self.workload_observed {
                            self.workload_observed = true;
                            journal.record.observations["first_workload_observation"] =
                                value["observation"].clone();
                            journal.commit(Point::WorkloadObserved)?;
                        }
                        let lost_reply = !self.reply_discarded
                            && match config.reply_loss {
                                ReplyLoss::None => false,
                                ReplyLoss::Start => {
                                    value["request_id"] == "original-start"
                                        && value["observation"]["launches"] == 1
                                }
                                ReplyLoss::InputProgress => value["observation"]["writes"]
                                    .as_array()
                                    .is_some_and(|writes| {
                                        writes.iter().any(|write| {
                                            write["pipe_written_bytes"]
                                                .as_u64()
                                                .is_some_and(|bytes| bytes > 0)
                                        })
                                    }),
                            };
                        if lost_reply {
                            self.reply_discarded = true;
                            save(&config.evidence, "actual-discarded-reply.json", &value)?;
                        } else {
                            self.send(&json!({"kind":"init_result","result":value}));
                        }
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
                self.send(
                    &json!({"kind":"prepared","binding":binding,"init_pid":self.init_pid,
                    "clock":"CLOCK_MONOTONIC","time_namespace":clock::time_namespace()?,
                    "clock_observation":{"clock":"CLOCK_MONOTONIC","boot_id":clock::boot_id()?,
                        "time_namespace":clock::time_namespace()?,"observed_ms":clock::now_ms()?},
                    "keeper_pid":std::process::id(),"attach_cli_pid":child.child.id()}),
                );
            }
            if let Some(status) = child.poll()?
                && self.stdout.eof
                && self.stderr.eof
            {
                return if status.success() {
                    match request_error {
                        Some(error) => Err(error),
                        None => Ok(()),
                    }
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

fn recover(config: &Config, identity: &journal::ConfigIdentity) -> stdio::Result<()> {
    let label = config.recovery.as_ref().expect("cleanup-only invocation");
    let evidence = config.evidence.join(format!("recovery-{label}"));
    fs::create_dir(&evidence)?;
    fs::set_permissions(&evidence, fs::Permissions::from_mode(0o700))?;
    let mut journal = match Journal::recover(identity) {
        Ok(journal) => journal,
        Err(error) => {
            let _ = save(
                &evidence,
                "report.json",
                &json!({
                "kind":"cleanup_only_recovery","lock_and_record_accepted":false,
                "lifecycle_effects":0,"cleanup_debt":true,"debt_reasons":["original_lock_or_record_refused"],
                "error_kind":format!("{:?}",error.kind()),"error":error.to_string()}),
            );
            return Err(error);
        }
    };
    let mut diagnostics = Vec::new();
    if let Err(error) = serde_json::to_value(&journal.record)
        .map_err(stdio::Error::from)
        .and_then(|value| save(&evidence, "original-journal.json", &value))
    {
        diagnostics.push(format!("original_journal_snapshot:{error}"));
    }
    // Recovery cannot manufacture an original wait from a removal or PID lookup.
    let facts = journal.record.facts.clone();
    let no_create_sent = facts.create_cli_wait == journal::WaitFact::NotStarted
        && journal.record.container_id.is_none();
    let waits_known = facts.probe_wait != journal::WaitFact::Unknown
        && facts.create_cli_wait != journal::WaitFact::Unknown
        && facts.attach_cli_wait != journal::WaitFact::Unknown
        && facts.init != journal::InitFact::Unknown;
    let retained_original_removal = facts.exact_removal_acknowledged
        && facts.exact_id_listing_empty
        && journal.record.validated_binding.is_some();
    let retained_release = waits_known && (no_create_sent || retained_original_removal);
    let retained_recovery_removal = journal.record.recovery_exact_removal.is_some();
    let retained_removal = retained_original_removal || retained_recovery_removal;
    let create = journal.record.create.clone();
    let mut cleanup_clock = Value::Null;
    let mut discovered = None;
    let retained_binding = journal.record.validated_binding.is_some();
    let mut validated = false;
    let mut removed = false;
    let mut empty_discovery = false;
    let mut probes_started = false;
    let mut persistence_error = None;
    let result = (|| -> stdio::Result<()> {
        let cleanup_started_ms = clock::now_ms()?;
        let cleanup_expires_ms = cleanup_started_ms
            .checked_add(45_000)
            .ok_or_else(|| stdio::Error::other("cleanup_budget_overflow"))?;
        cleanup_clock = json!({"clock":"CLOCK_MONOTONIC","boot_id":clock::boot_id()?,
            "time_namespace":clock::time_namespace()?,"accepted_ms":cleanup_started_ms,
            "expires_ms":cleanup_expires_ms,"workload_authority":false});
        if config.recovery_hold_lock {
            if let Err(error) = save(
                &evidence,
                "lock-held.json",
                &json!({
                "pid":std::process::id(),"cleanup_clock":cleanup_clock}),
            ) {
                diagnostics.push(format!("lock_held_snapshot:{error}"));
            }
            while !evidence.join("release").exists() {
                if clock::now_ms()? >= cleanup_expires_ms {
                    return Err(stdio::Error::new(
                        stdio::ErrorKind::TimedOut,
                        "cleanup_lock_gate_expired",
                    ));
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        // Query retained evidence without observing or touching a later
        // same-name resource. Original missing process receipts remain debt.
        if no_create_sent || retained_removal {
            return Ok(());
        }
        let Some(create) = &create else {
            return Ok(());
        };
        if clock::now_ms()? >= cleanup_expires_ms {
            return Err(stdio::Error::new(
                stdio::ErrorKind::TimedOut,
                "cleanup_budget_expired",
            ));
        }
        probes_started = true;
        let docker = Docker::reopen(
            &config.docker,
            &config.curl,
            &create.target,
            &config.evidence,
            &evidence,
            cleanup_expires_ms,
        )?;
        if let Some(error) = docker.diagnostic_error() {
            diagnostics.push(error.to_owned());
        }
        let id = match journal.record.container_id.clone() {
            Some(id) => id,
            None => {
                let ids = docker.discover(&create.spec)?;
                if ids.is_empty() {
                    // A late original request can still arrive after this read.
                    empty_discovery = true;
                    return Ok(());
                }
                discovered = Some(ids[0].clone());
                ids[0].clone()
            }
        };
        let inspected = docker.inspect(&id)?;
        if let Err(error) = save(&evidence, "original-container.json", &inspected) {
            diagnostics.push(format!("original_container_snapshot:{error}"));
        }
        let binding = docker.bind(&inspected, &id, &create.spec)?;
        validated = true;
        journal.record.container_id = Some(id.clone());
        journal.record.validated_binding = Some(binding);
        // Stronger positive custody in memory permits exact cleanup even if
        // retaining that observation fails; no effect is replayed after ACK loss.
        if let Err(error) = journal.commit(Point::Created) {
            persistence_error = Some(error.to_string());
        }
        docker.remove(&id)?;
        removed = true;
        journal.record.cutoff = true;
        journal.record.recovery_exact_removal = journal.record.validated_binding.clone();
        Ok(())
    })();
    let original_cli_wait = match facts.attach_cli_wait {
        journal::WaitFact::Joined => "retained_join",
        journal::WaitFact::NotStarted => "not_started",
        journal::WaitFact::Unknown => "unknown",
    };
    let original_init = match facts.init {
        journal::InitFact::Settled => "retained_settlement",
        journal::InitFact::NotStarted => "not_started",
        journal::InitFact::Unknown => "unknown",
    };
    let mut debts: Vec<&str> = Vec::new();
    for (unknown, reason) in [
        (
            facts.probe_wait == journal::WaitFact::Unknown,
            "original_probe_wait_unknown",
        ),
        (
            facts.create_cli_wait == journal::WaitFact::Unknown,
            "original_create_cli_wait_unknown",
        ),
        (
            facts.attach_cli_wait == journal::WaitFact::Unknown,
            "original_attach_wait_unknown",
        ),
        (
            facts.init == journal::InitFact::Unknown,
            "original_init_settlement_unknown",
        ),
    ] {
        if unknown {
            debts.push(reason);
        }
    }
    if !no_create_sent && !retained_removal && !removed {
        debts.push(if journal.record.container_id.is_none() {
            "original_create_outcome_unknown"
        } else {
            "original_container_removal_unproved"
        });
    }
    if !retained_release && !no_create_sent {
        debts.push("daemon_generation_unqualified_for_recovery_absence");
    }
    if result.is_err() {
        debts.push("cleanup_io_failed");
    }
    if !diagnostics.is_empty() {
        debts.push("evidence_write_failed");
    }
    if persistence_error.is_some() {
        debts.push("positive_binding_persistence_failed");
    }
    let mut report = json!({"kind":"cleanup_only_recovery","lock_and_record_accepted":true,
        "attempt":journal.record.attempt,"nonce":journal.record.nonce,
        "original_preparation":journal.record.preparation,
        "original_workload_deadline":journal.record.workload.as_ref().map(|value| &value.permit.deadline),
        "original_create_fingerprint":create.as_ref().map(|value| &value.fingerprint),
        "cleanup_io_clock":cleanup_clock,"preparation_or_workload_renewed":false,
        "create_commands":0,"init_start_commands":0,"workload_start_frames":0,"input_frames":0,
        "original_full_id":journal.record.container_id,"discovered_full_id":discovered,
        "matching_immutable_projection":validated,"retained_validated_binding":retained_binding,
        "empty_discovery_observed":empty_discovery,
        "exact_removal_acknowledged":removed || retained_removal,
        "removal_executed_this_recovery":removed,"retained_release":retained_release,
        "retained_removal":retained_removal,"docker_probes_started":probes_started,
        "original_cli_wait":original_cli_wait,"original_init_settlement":original_init,
        "original_facts":facts,"original_carrier_error":journal.record.observations["live"]["carrier_error"],
        "daemon_generation_qualified":false,"absence_after_reconnect_qualified":false,
        "cleanup_debt":!debts.is_empty(),"debt_reasons":debts,
        "diagnostic_errors":diagnostics,"positive_binding_persistence_error":persistence_error,
        "error_kind":result.as_ref().err().map(|error| format!("{:?}",error.kind())),
        "error":result.as_ref().err().map(ToString::to_string)});
    let terminal = journal.reconcile(report.clone());
    if terminal.is_err() {
        debts.push("terminal_journal_acknowledgement_failed");
        report["cleanup_debt"] = json!(true);
        report["debt_reasons"] = json!(debts);
    }
    report["terminal_journal_acknowledged"] = json!(terminal.is_ok());
    report["retired_transient_files"] = json!(terminal.as_ref().ok());
    report["terminal_error"] = json!(terminal.as_ref().err().map(ToString::to_string));
    save(&evidence, "report.json", &report)?;
    if report["cleanup_debt"] == true {
        Err(stdio::Error::other(
            "cleanup_only_recovery_retains_unknown_or_debt",
        ))
    } else {
        Ok(())
    }
}

pub fn run() -> stdio::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 4 || args[0] != "--config" || args[2] != "--control-fd" || args[3] != "3" {
        return Err(stdio::Error::other(
            "explicit_test_configuration_and_fd_required",
        ));
    }
    let (config, configuration_sha256) = load(Path::new(&args[1]))?;
    let mut control = Control::inherited(3)?;
    // Full native ACK write precedes allocation, recovery lock admission and
    // Docker discovery/effects. A client's missing ACK remains ambiguous: the
    // native owner may already have written it and acquired the original key.
    client_protocol::negotiate(
        &mut control,
        &config.attempt,
        config.recovery.is_some(),
        &configuration_sha256,
    )?;
    let identity = config_identity(&config);
    if config.recovery.is_some() {
        return recover(&config, &identity);
    }
    let control_fd = match &control {
        Control::Inherited(s) => std::os::fd::AsRawFd::as_raw_fd(s),
        _ => unreachable!(),
    };
    let mut journal = match Journal::allocate(identity, config.journal_fault, control_fd) {
        Ok(journal) => journal,
        Err(error) => {
            let _ = save(
                &config.evidence,
                "admission-refusal.json",
                &json!({"new_effects":false,
                "namespace_remains_spent":true,"error_kind":format!("{:?}",error.kind()),"error":error.to_string()}),
            );
            return Err(error);
        }
    };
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
            let _ = journal.terminal(
                json!({"create_attempted":false,"bootstrap_error":error.to_string(),
                "original_probe_settlement":"see_original_error_not_inferred"}),
            );
            return Err(error);
        }
    };
    journal.record.facts.probe_wait = journal::WaitFact::Joined;
    let source = if config.read_only_source {
        Some(ReadOnlySource::observe(
            &config.evidence.join("source-sentinel"),
        )?)
    } else {
        None
    };
    let spec = CreateSpec::selected(
        &config.image,
        &config.attempt,
        &journal.record.nonce,
        source,
    );
    let relay = config
        .create_relay
        .as_deref()
        .map(RelayRoute::observe)
        .transpose()?;
    journal.preparation_authority()?;
    journal.record.create = Some(journal::CreateIntent {
        target: docker.daemon.clone(),
        spec: spec.clone(),
        fingerprint: journal::fingerprint(&spec)?,
        relay: relay.clone(),
    });
    journal.record.facts.create_cli_wait = journal::WaitFact::Unknown;
    if let Err(error) = journal
        .commit(Point::CreateIntent)
        .and_then(|()| journal.preparation_authority())
    {
        let _ = save(
            &config.evidence,
            "intent-refusal.json",
            &json!({"create_attempted":false,"error":error.to_string()}),
        );
        journal.record.facts.create_cli_wait = journal::WaitFact::NotStarted;
        let _ =
            journal.terminal(json!({"create_attempted":false,"intent_error":error.to_string()}));
        return Err(error);
    }
    let preparation_deadline = journal.record.preparation.deadline.clone();
    let mut session = Session::new();
    let id = match docker.create(&spec, relay.as_ref(), &preparation_deadline, |event| {
        match event {
            io::CaptureEvent::Poll => session.preparation_control(&mut control, &mut journal),
            io::CaptureEvent::Cutoff => {
                // In-memory latch precedes original-handle cleanup. No ACK,
                // probe or secondary error can replace the capture failure.
                journal.record.cutoff = true;
                Ok(())
            }
        }
    }) {
        Ok(id) => id,
        Err(error) => {
            let report = json!({"kind":"host_keeper_test_observation","scope":"journal-test",
                "attempt":config.attempt,"create_outcome":"unknown","cleanup_debt":true,
                "original_preparation":journal.record.preparation,"create_intent":journal.record.create,
                "daemon":docker.daemon,"error_kind":format!("{:?}", error.kind()),"error":error.to_string()});
            let _ = journal.terminal(report.clone());
            save(&config.evidence, "report.json", &report)?;
            return Err(error);
        }
    };
    let mut binding = None;
    let mut backend: Option<ChildIo> = None;
    let mut attach_attempted = false;
    let result = (|| -> stdio::Result<()> {
        journal.record.container_id = Some(id.clone());
        journal.record.facts.create_cli_wait = journal::WaitFact::Joined;
        journal.commit(Point::Created)?;
        save(
            &config.evidence,
            "created.json",
            &json!({"container_id":id,"image_id":config.image,
            "daemon":docker.daemon,"attempt":config.attempt,"journal_schema":journal.record.schema,
            "create_fingerprint":journal::fingerprint(&spec)?}),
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
        binding = Some(docker.bind(&inspected, &id, &spec)?);
        journal.record.validated_binding = binding.clone();
        journal.commit(Point::Created)?;
        journal.record.init_start_intent = true;
        journal.record.facts.attach_cli_wait = journal::WaitFact::Unknown;
        journal.record.facts.init = journal::InitFact::Unknown;
        journal.commit(Point::InitStartIntent)?;
        docker.same_daemon()?;
        session.preparation_control(&mut control, &mut journal)?;
        // Docker CLI v28's start -ai establishes attach before ContainerStart.
        // No signal forwarding is invoked by this owner: stdin EOF comes first.
        attach_attempted = true;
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
            &mut journal,
        )
    })();
    if result.is_err() {
        journal.record.cutoff = true;
    }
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
    let removal = match &final_inspect {
        Ok(inspected) => docker.bind(inspected, &id, &spec).and_then(|matched| {
            journal.record.validated_binding = Some(matched.clone());
            binding = Some(matched);
            docker.remove(&id)
        }),
        Err(error) => Err(stdio::Error::new(
            error.kind(),
            format!("original_final_identity_unavailable:{error}"),
        )),
    };
    let cli_joined = match backend.as_mut() {
        Some(child) => child.kill_and_join().unwrap_or(false),
        None => !attach_attempted,
    };
    let init_settled = !attach_attempted
        || session.init_final.as_ref().is_some_and(|value| {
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
    let release = json!({"attach_cli_spawn_attempted":attach_attempted,"attach_cli_pid":backend.as_ref().map(|value| value.child.id()),"attach_cli_joined":cli_joined,
        "attach_cli_exit_code":backend.as_ref().and_then(|value| value.status.and_then(|status| status.code())),
        "container_final_state":final_inspect.as_ref().ok().map(|value| &value["State"]),
        "exact_removal_acknowledged":removal.is_ok(),"original_absent_from_exact_id_listing":removal.is_ok(),
        "init_settled":init_settled,"cleanup_debt":debt});
    let mut report = json!({"kind":"host_keeper_test_observation","scope":"live-owner-journal-test",
        "keeper_pid":std::process::id(),"attempt":config.attempt,"purpose":"synthetic-workload",
        "binding":binding,"container_id":id,"image_id":config.image,
        "carrier":"docker_cli_start_attach_interactive","clock":"CLOCK_MONOTONIC",
        "same_boot_only":true,"time_namespace":clock::time_namespace().ok(),"suspend_time_qualified":false,
        "journal_schema":journal.record.schema,"original_preparation":journal.record.preparation,
        "create_intent":journal.record.create,"input_intents":journal.record.inputs,
        "daemon_generation_qualified":false,
        "accepted_deadline":session.permit.as_ref().map(|value| &value.deadline),
        "accepted_ms":session.accepted_ms,"stop_ms":session.stop_ms,"stop_reason":session.stop_reason,
        "controller_lost_ms":session.controller_lost_ms,"init_pid":session.init_pid,
        "init_observation":session.init_final,"latest_observation":session.latest,
        "start_frames_queued":session.start_frames,"write_frames_queued":session.write_frames,
        "refused_requests":session.refused,"frontend_requests":session.commands,
        "handshake_refused":session.handshake_refused,"ack_discarded_after_actual_byte":session.ack_discarded,
        "actual_reply_discarded":session.reply_discarded,
        "request_failure":session.request_failure,
        "io":io_report,"release":release,"diagnostic_write_failed":diagnostic.is_err(),
        "carrier_error":result.as_ref().err().map(|error| format!("{:?}:{}", error.kind(), error)),
        "cleanup_error":removal.as_ref().err().map(|error| format!("{:?}:{}", error.kind(), error))});
    journal.record.facts.attach_cli_wait = if !attach_attempted {
        journal::WaitFact::NotStarted
    } else if cli_joined {
        journal::WaitFact::Joined
    } else {
        journal::WaitFact::Unknown
    };
    journal.record.facts.init = if !attach_attempted {
        journal::InitFact::NotStarted
    } else if init_settled {
        journal::InitFact::Settled
    } else {
        journal::InitFact::Unknown
    };
    journal.record.facts.exact_removal_acknowledged = removal.is_ok();
    journal.record.facts.exact_id_listing_empty = removal.is_ok();
    let terminal = journal.terminal(report.clone());
    report["terminal_journal_acknowledged"] = json!(terminal.is_ok());
    report["retired_transient_files"] = json!(terminal.as_ref().ok());
    report["terminal_error"] = json!(terminal.as_ref().err().map(ToString::to_string));
    save(&config.evidence, "report.json", &report)?;
    if debt || result.is_err() || diagnostic.is_err() || terminal.is_err() {
        return Err(stdio::Error::other("test_scope_failed_or_cleanup_debt"));
    }
    Ok(())
}
