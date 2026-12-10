//! c02 joins the closed relay to the real Docker target. Raw original HTTP,
//! independently observed resources and original process witnesses are retained.
//! Cleanup-only recovery never retries Create or reconstructs lost wait facts.
use super::lifecycle::Events;
use super::*;
use sha2::{Digest, Sha256};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::sync::atomic::{AtomicU32, Ordering};

const WIRE_LIMIT: usize = 65_536;

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn retain_bytes(root: &Path, name: &str, bytes: &[u8]) {
    let mut file = File::create_new(root.join(name)).unwrap();
    file.set_permissions(fs::Permissions::from_mode(0o600))
        .unwrap();
    file.write_all(bytes).unwrap();
}

fn retain(root: &Path, name: &str, value: &Value) {
    retain_bytes(root, name, &serde_json::to_vec_pretty(value).unwrap());
}

fn bounded_bytes(path: &Path) -> Vec<u8> {
    let file = File::open(path).unwrap();
    assert!(file.metadata().unwrap().is_file());
    let mut bytes = Vec::new();
    file.take(WIRE_LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= WIRE_LIMIT);
    bytes
}

fn full_id(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

// Independent closed Content-Length parsing for the actual original Create
// and the one direct-target 404. No response is manufactured here.
fn http_message(bytes: &[u8]) -> (&str, &[u8]) {
    assert!(bytes.len() <= WIRE_LIMIT);
    let boundary = bytes
        .windows(4)
        .position(|part| part == b"\r\n\r\n")
        .unwrap();
    assert!(boundary + 4 <= 16_384);
    let header = std::str::from_utf8(&bytes[..boundary]).unwrap();
    let mut lines = header.split("\r\n");
    let first = lines.next().unwrap();
    let mut length = None;
    for line in lines {
        let (key, value) = line.split_once(':').unwrap();
        assert!(
            !["transfer-encoding", "expect", "upgrade", "trailer"]
                .iter()
                .any(|name| key.eq_ignore_ascii_case(name))
        );
        if key.eq_ignore_ascii_case("content-length") {
            assert!(length.is_none());
            let value = value.trim();
            assert!(!value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()));
            length = Some(value.parse::<usize>().unwrap());
        }
    }
    let body = &bytes[boundary + 4..];
    assert_eq!(length.unwrap(), body.len());
    (first, body)
}

fn original_response(root: &Path) -> (String, Vec<u8>) {
    let bytes = bounded_bytes(&root.join("original-response.bin"));
    let (first, body) = http_message(&bytes);
    assert_eq!(first, "HTTP/1.1 201 Created");
    let response: Value = serde_json::from_slice(body).unwrap();
    let id = response["Id"].as_str().unwrap().to_owned();
    assert!(full_id(&id));
    (id, bytes)
}

fn record(fixture: &Fixture, name: &str) -> Value {
    let value = wait_json(
        &fixture.root.join("attempt-state/journal.json"),
        Duration::from_secs(1),
    );
    assert_eq!(value["schema"], "keeper-test-journal-v1");
    retain(&fixture.root, name, &value);
    value
}

fn pending_create(value: &Value) {
    assert!(value["create"].is_object());
    assert!(value["container_id"].is_null());
    assert!(value["validated_binding"].is_null());
    assert!(value["recovery_exact_removal"].is_null());
    assert_eq!(value["init_start_intent"], false);
    assert!(value["workload"].is_null());
    assert_eq!(value["inputs"], json!([]));
    assert_eq!(value["facts"]["probe_wait"], "joined");
    assert_eq!(value["facts"]["create_cli_wait"], "unknown");
    assert_eq!(value["facts"]["attach_cli_wait"], "not_started");
    assert_eq!(value["facts"]["init"], "not_started");
    assert_eq!(value["facts"]["exact_removal_acknowledged"], false);
    assert_eq!(value["facts"]["exact_id_listing_empty"], false);
}

fn original_preserved(after: &Value, before: &Value) {
    for field in [
        "schema",
        "attempt",
        "purpose",
        "config_fingerprint",
        "config",
        "lock",
        "nonce",
        "preparation",
        "create",
        "init_start_intent",
        "workload",
        "inputs",
        "facts",
    ] {
        assert_eq!(after[field], before[field], "original {field} changed");
    }
    assert_eq!(after["terminal"], true);
    assert_eq!(after["cutoff"], true);
}

fn recovery_facts(report: &Value, original: &Value) {
    assert_eq!(report["lock_and_record_accepted"], true);
    assert_eq!(report["attempt"], original["attempt"]);
    assert_eq!(report["nonce"], original["nonce"]);
    assert_eq!(report["original_preparation"], original["preparation"]);
    assert!(report["original_workload_deadline"].is_null());
    assert_eq!(
        report["original_create_fingerprint"],
        original["create"]["fingerprint"]
    );
    assert_eq!(report["original_facts"], original["facts"]);
    assert_eq!(report["original_facts"]["create_cli_wait"], "unknown");
    assert_eq!(report["original_cli_wait"], "not_started");
    assert_eq!(report["original_init_settlement"], "not_started");
    assert_eq!(report["preparation_or_workload_renewed"], false);
    for field in [
        "create_commands",
        "init_start_commands",
        "workload_start_frames",
        "input_frames",
    ] {
        assert_eq!(report[field], 0, "recovery dispatched {field}");
    }
    assert_eq!(report["cleanup_debt"], true);
    assert_eq!(report["retained_release"], false);
    assert_eq!(report["daemon_generation_qualified"], false);
    assert_eq!(report["absence_after_reconnect_qualified"], false);
    assert_eq!(report["terminal_journal_acknowledged"], true);
    let debts = report["debt_reasons"].as_array().unwrap();
    assert!(debts.contains(&json!("original_create_cli_wait_unknown")));
    assert!(debts.contains(&json!("daemon_generation_unqualified_for_recovery_absence")));
}

fn inspect(fixture: &Fixture, id: &str, name: &str) -> Value {
    assert!(full_id(id));
    let bytes = fixture.docker(&["container", "inspect", id]);
    let values: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(values.as_array().unwrap().len(), 1);
    assert_eq!(values[0]["Id"], id);
    retain_bytes(&fixture.root, name, &bytes);
    values[0].clone()
}

fn absent(fixture: &Fixture, id: &str, name: &str) {
    assert!(full_id(id));
    let bytes = fixture.docker(&[
        "container",
        "ls",
        "--all",
        "--no-trunc",
        "--filter",
        &format!("id={id}"),
        "--format",
        "{{.ID}}",
    ]);
    retain_bytes(&fixture.root, name, &bytes);
    assert!(bytes.iter().all(u8::is_ascii_whitespace));
}

fn labels(value: &Value, original: &Value) {
    for (name, expected) in [
        ("custody.test.attempt", &original["attempt"]),
        ("custody.test.nonce", &original["nonce"]),
        ("custody.test.create", &original["create"]["fingerprint"]),
    ] {
        assert_eq!(value[name], *expected);
    }
}

fn empty(value: &Value) -> bool {
    value.is_null() || value.as_array().is_some_and(Vec::is_empty)
}

// Literal external Docker fields, rather than the owner's bind() result.
fn selected_profile(config: &Value, host: &Value, original: &Value) {
    assert_eq!(config["Image"], original["config"]["image"]);
    assert_eq!(config["Entrypoint"], json!(["/fixture/tini"]));
    assert_eq!(
        config["Cmd"],
        json!(["--", "/fixture/custody-init-fixture", "--docker-stdio-test"])
    );
    assert_eq!(config["User"], "65532:65532");
    assert_eq!(config["Tty"], false);
    assert_eq!(config["OpenStdin"], true);
    assert_eq!(config["AttachStdin"], true);
    assert_eq!(config["StdinOnce"], true);
    assert_eq!(config["StopTimeout"], 3);
    labels(&config["Labels"], original);
    assert_eq!(host["NetworkMode"], "none");
    assert_eq!(host["ReadonlyRootfs"], true);
    assert_eq!(host["Privileged"], false);
    assert_eq!(host["CapDrop"], json!(["ALL"]));
    assert!(empty(&host["CapAdd"]));
    assert_eq!(host["SecurityOpt"], json!(["no-new-privileges"]));
    assert_eq!(host["Memory"], 134_217_728_u64);
    assert_eq!(host["PidsLimit"], 64);
    assert_eq!(host["NanoCpus"], 1_000_000_000_u64);
    assert_eq!(
        host["Tmpfs"],
        json!({"/tmp":"rw,noexec,nosuid,nodev,size=32m"})
    );
    for field in ["Binds", "Devices", "VolumesFrom", "Mounts"] {
        assert!(empty(&host[field]), "unexpected declared {field}");
    }
}

fn actual_created(value: &Value, id: &str, original: &Value) {
    assert_eq!(value["Id"], id);
    assert_eq!(value["Image"], original["config"]["image"]);
    assert_eq!(
        value["Name"],
        format!("/{}", original["create"]["spec"]["name"].as_str().unwrap())
    );
    selected_profile(&value["Config"], &value["HostConfig"], original);
    for mount in value["Mounts"].as_array().unwrap() {
        assert_eq!(mount["Type"], "tmpfs");
        assert_eq!(mount["Destination"], "/tmp");
    }
    assert_eq!(value["State"]["Status"], "created");
    assert_eq!(value["State"]["Running"], false);
    assert_eq!(value["State"]["Pid"], 0);
    assert_eq!(value["RestartCount"], 0);
}

fn actual_request(root: &Path, original: &Value, exchange: &Value) -> Value {
    let raw = bounded_bytes(&root.join("original-request.bin"));
    let (first, body) = http_message(&raw);
    let path = format!(
        "/v1.48/containers/create?name={}",
        original["create"]["spec"]["name"].as_str().unwrap()
    );
    assert_eq!(first, format!("POST {path} HTTP/1.1"));
    let parsed: Value = serde_json::from_slice(body).unwrap();
    selected_profile(&parsed, &parsed["HostConfig"], original);
    assert_eq!(exchange["method"], "POST");
    assert_eq!(exchange["path"], path);
    assert_eq!(exchange["request_bytes"], raw.len());
    assert_eq!(exchange["request_sha256"], digest(&raw));
    assert_eq!(exchange["body_bytes"], body.len());
    assert_eq!(exchange["body_sha256"], digest(body));
    json!({"request_bytes":raw.len(),"request_sha256":digest(&raw),
        "body_bytes":body.len(),"body_sha256":digest(body),"method":"POST","path":path})
}

fn socket_identity(path: &Path) -> Value {
    assert_eq!(fs::canonicalize(path).unwrap(), path);
    let metadata = fs::symlink_metadata(path).unwrap();
    assert!(metadata.file_type().is_socket());
    json!({"path":path,"device":metadata.dev(),"inode":metadata.ino(),
        "uid":metadata.uid(),"mode":metadata.mode() & 0o777})
}

struct SocketRoot {
    path: PathBuf,
    device: u64,
    inode: u64,
    removed: bool,
}
impl SocketRoot {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = PathBuf::from(format!(
            "/tmp/ca-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        let metadata = fs::symlink_metadata(&path).unwrap();
        let root = Self {
            path,
            device: metadata.dev(),
            inode: metadata.ino(),
            removed: false,
        };
        fs::set_permissions(&root.path, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(fs::canonicalize(&root.path).unwrap(), root.path);
        root
    }
    fn retire(&mut self) -> std::io::Result<()> {
        let metadata = fs::symlink_metadata(&self.path)?;
        if !metadata.is_dir() || metadata.dev() != self.device || metadata.ino() != self.inode {
            return Err(std::io::Error::other(
                "original_test_socket_directory_changed",
            ));
        }
        fs::remove_dir(&self.path)?;
        self.removed = true;
        Ok(())
    }
}
impl Drop for SocketRoot {
    fn drop(&mut self) {
        if !self.removed
            && let Err(error) = self.retire()
        {
            eprintln!(
                "test_rescue original relay directory unresolved {}: {error}",
                self.path.display()
            );
        }
    }
}

struct RelayActor {
    socket_root: SocketRoot,
    evidence: PathBuf,
    child: Child,
    original: Option<Witness>,
    listen: Option<Value>,
    ready: Value,
    finished: bool,
}

impl RelayActor {
    fn start(
        fixture: &Fixture,
        socket_root: SocketRoot,
        reservation: &Value,
        mode: &str,
        cold_observer: bool,
    ) -> Self {
        let evidence = fixture.root.join("relay");
        fs::create_dir(&evidence).unwrap();
        fs::set_permissions(&evidence, fs::Permissions::from_mode(0o700)).unwrap();
        let target = fs::canonicalize(fixture.endpoint.strip_prefix("unix://").unwrap()).unwrap();
        let target_identity = socket_identity(&target);
        let listen = socket_root.path.join("relay.sock");
        assert_ne!(listen, target);
        let path = format!(
            "/v1.48/containers/create?name=custody-test-{}",
            reservation["nonce"].as_str().unwrap()
        );
        let mut config = json!({"listen_socket":listen,"target_socket":target,"evidence":evidence,
            "mode":mode,"expected_create_path":path});
        if cold_observer {
            config["create_response_observation"] = json!("cold_pass_8s");
        }
        retain(&fixture.root, "relay-config.json", &config);
        let child = Command::new(env!("CARGO_BIN_EXE_custody-daemon-relay-fixture"))
            .arg("--config")
            .arg(fixture.root.join("relay-config.json"))
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(File::create(evidence.join("stderr.log")).unwrap())
            .process_group(0)
            .spawn()
            .unwrap();
        let mut actor = Self {
            socket_root,
            evidence,
            child,
            original: None,
            listen: None,
            ready: Value::Null,
            finished: false,
        };
        actor.original = Some(Witness::open(actor.child.id()));
        let observed = actor.original.as_ref().unwrap().record();
        assert_eq!(observed["ppid"], std::process::id());
        assert_eq!(
            observed["exe"],
            json!(fs::canonicalize(env!("CARGO_BIN_EXE_custody-daemon-relay-fixture")).unwrap())
        );
        retain(&fixture.root, "original-relay-process.json", &observed);
        actor.ready = wait_json(&actor.evidence.join("ready.json"), Duration::from_secs(3));
        actor.listen = Some(socket_identity(&listen));
        assert_eq!(actor.ready["listen"], *actor.listen.as_ref().unwrap());
        assert_eq!(actor.ready["target"], target_identity);
        assert_eq!(actor.ready["actor"]["pid"], actor.child.id());
        assert_eq!(
            actor.ready["actor"]["birth"].as_u64().unwrap().to_string(),
            actor.original.as_ref().unwrap().birth
        );
        assert_eq!(actor.ready["actor"]["uid"], unsafe { libc::geteuid() });
        assert_eq!(actor.ready["expected_create_path"], path);
        assert_eq!(actor.ready["mode"], mode);
        assert_eq!(
            actor.ready["limits"],
            json!({"lifetime_ms":30000,"io_ms":3000,
            "message_bytes":65536,"header_bytes":16384,"connections":8,"requests":4})
        );
        assert_eq!(actor.ready["daemon_generation_qualified"], false);
        let expected_observer = if cold_observer {
            json!({"profile":"cold_pass_8s",
                "deadline_rule":"min(original_forward_epoch + 8000ms, relay_lifetime)",
                "max_after_forward_ms":8000,
                "relay_lifetime_deadline_monotonic_ms":actor.ready["started_monotonic_ms"].as_u64().unwrap() + 30000,
                "deadline_monotonic_ms":null,"late_read_started":false,"error":null})
        } else {
            Value::Null
        };
        assert_eq!(
            actor.ready["create_response_observation"],
            expected_observer
        );
        actor
    }
    fn held(&self, stage: &str) -> Value {
        let held = wait_json(&self.evidence.join("held.json"), Duration::from_secs(3));
        assert_eq!(held["stage"], stage);
        assert_eq!(held["target"], self.ready["target"]);
        held
    }
    fn release(&self) {
        assert!(now() < self.ready["started_monotonic_ms"].as_u64().unwrap() + 30_000);
        retain_bytes(&self.evidence, "release.pending", b"release\n");
        fs::rename(
            self.evidence.join("release.pending"),
            self.evidence.join("release"),
        )
        .unwrap();
    }
    fn finish(&mut self) -> Value {
        let status = wait_child(&mut self.child, Duration::from_secs(8));
        assert!(
            status.success(),
            "relay stderr={}",
            fs::read_to_string(self.evidence.join("stderr.log")).unwrap()
        );
        self.original
            .as_ref()
            .unwrap()
            .wait_exit(Duration::from_secs(1));
        let report = wait_json(
            &self.evidence.join("relay-report.json"),
            Duration::from_secs(1),
        );
        assert_eq!(report["actor"], self.ready["actor"]);
        assert_eq!(report["listen"], self.ready["listen"]);
        assert_eq!(report["target"], self.ready["target"]);
        assert_eq!(
            report["expected_create_path"],
            self.ready["expected_create_path"]
        );
        assert_eq!(report["completed"], true);
        assert!(report["error"].is_null());
        assert_eq!(report["socket_removed"], true);
        assert!(report["socket_cleanup_error"].is_null());
        assert_eq!(report["daemon_generation_qualified"], false);
        assert_eq!(report["docker_qualified"], false);
        assert_eq!(
            fs::symlink_metadata(self.socket_root.path.join("relay.sock"))
                .unwrap_err()
                .kind(),
            std::io::ErrorKind::NotFound
        );
        self.socket_root.retire().unwrap();
        retain(
            &self.evidence,
            "independent-actor-settlement.json",
            &json!({
            "original_pid":self.child.id(),"original_birth":self.original.as_ref().unwrap().birth,
            "original_pidfd_exit":true,"original_parent_wait":true,"status":status.code(),
            "original_listen":self.listen,"socket_absent":true,"owned_directory_removed":true}),
        );
        self.finished = true;
        report
    }
}

impl Drop for RelayActor {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        if self.child.try_wait().ok().flatten().is_none() {
            if let Some(original) = &self.original {
                unsafe {
                    libc::syscall(
                        libc::SYS_pidfd_send_signal,
                        original.fd.as_raw_fd(),
                        libc::SIGKILL,
                        std::ptr::null::<libc::siginfo_t>(),
                        0,
                    );
                }
            }
            let until = Instant::now() + Duration::from_secs(3);
            while Instant::now() < until && self.child.try_wait().ok().flatten().is_none() {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        let joined = self.child.try_wait().ok().flatten().is_some();
        let path = self.socket_root.path.join("relay.sock");
        let mut removed = false;
        if joined
            && let Some(original) = &self.listen
            && let Ok(observed) = fs::symlink_metadata(&path)
            && observed.file_type().is_socket()
            && original["device"] == observed.dev()
            && original["inode"] == observed.ino()
            && original["uid"] == observed.uid()
        {
            removed = fs::remove_file(&path).is_ok();
        }
        let _ = fs::write(self.evidence.join("harness-rescue.json"), serde_json::to_vec_pretty(&json!({
            "not_keeper_release":true,"original_actor_joined":joined,"original_socket_rescue_removed":removed,
            "original_socket":self.listen})).unwrap());
        eprintln!("test_rescue relay actor only; original assertion remains failed");
    }
}

fn start(case: &str, mode: &str) -> (Fixture, RelayActor, Value) {
    start_with_observer(case, mode, false)
}

fn start_with_observer(
    case: &str,
    mode: &str,
    cold_observer: bool,
) -> (Fixture, RelayActor, Value) {
    start_profile(case, mode, cold_observer, false)
}

fn start_profile(
    case: &str,
    mode: &str,
    cold_observer: bool,
    short: bool,
) -> (Fixture, RelayActor, Value) {
    let socket_root = SocketRoot::new();
    let relay_endpoint = format!("unix://{}", socket_root.path.join("relay.sock").display());
    let fixture = Fixture::start_config(case, "hold", |_, config| {
        let target = fs::canonicalize(
            config["endpoint"]
                .as_str()
                .unwrap()
                .strip_prefix("unix://")
                .unwrap(),
        )
        .unwrap();
        config["endpoint"] = json!(format!("unix://{}", target.display()));
        config["create_relay"] = json!(relay_endpoint);
        config["journal_fault"] = json!({"point":"reservation","action":"pause_after_ack"});
        if short {
            config["preparation_profile"] = json!("held_ack_1s");
        }
    });
    let gate = wait_json(
        &fixture.root.join("fault-gate.json"),
        Duration::from_secs(3),
    );
    assert_eq!(gate["point"], "reservation");
    assert_eq!(gate["action"], "pause_after_ack");
    assert_eq!(gate["replacement_completed"], true);
    assert_eq!(gate["pid"], fixture.keeper.id());
    let reservation = record(&fixture, "c02-reservation.json");
    assert_eq!(reservation["preparation"], gate["original_preparation"]);
    assert_eq!(
        reservation["preparation"]["profile"],
        if short { "held_ack_1s" } else { "normal_30s" }
    );
    assert!(reservation["create"].is_null());
    assert!(reservation["container_id"].is_null());
    assert!(reservation["workload"].is_null());
    assert_eq!(reservation["facts"]["create_cli_wait"], "not_started");
    assert_eq!(reservation["config"]["create_relay"], relay_endpoint);
    let relay = RelayActor::start(&fixture, socket_root, &reservation, mode, cold_observer);
    retain_bytes(&fixture.root, "fault-release", b"release\n");
    (fixture, relay, reservation)
}

fn route(original: &Value, reservation: &Value, relay: &RelayActor, exchange: &Value) {
    assert_eq!(original["preparation"], reservation["preparation"]);
    assert_eq!(original["nonce"], reservation["nonce"]);
    assert_eq!(
        original["create"]["spec"]["name"],
        format!("custody-test-{}", original["nonce"].as_str().unwrap())
    );
    assert_eq!(
        original["create"]["target"]["endpoint"],
        format!("unix://{}", relay.ready["target"]["path"].as_str().unwrap())
    );
    assert_ne!(
        original["create"]["target"]["endpoint"],
        original["create"]["relay"]["endpoint"]
    );
    assert_eq!(
        original["create"]["relay"]["endpoint"],
        original["config"]["create_relay"]
    );
    let relay_peer = &original["create"]["relay"]["peer"];
    assert_eq!(relay_peer["pid"], relay.child.id());
    assert_eq!(
        relay_peer["process_birth"],
        relay.original.as_ref().unwrap().birth
    );
    assert_eq!(relay_peer["socket_device"], relay.ready["listen"]["device"]);
    assert_eq!(relay_peer["socket_inode"], relay.ready["listen"]["inode"]);
    let target_peer = &original["create"]["target"]["peer"];
    assert_eq!(
        target_peer["socket_device"],
        relay.ready["target"]["device"]
    );
    assert_eq!(target_peer["socket_inode"], relay.ready["target"]["inode"]);
    assert_eq!(target_peer["pid"], exchange["target_peer"]["pid"]);
    assert_eq!(target_peer["uid"], exchange["target_peer"]["uid"]);
    assert_eq!(
        target_peer["process_birth"],
        exchange["target_peer"]["birth"]
            .as_u64()
            .unwrap()
            .to_string()
    );
    assert_eq!(target_peer["boot_id"], relay.ready["boot_id"]);
    assert_eq!(
        target_peer["boot_id"],
        original["preparation"]["deadline"]["boot_id"]
    );
}

fn create_cli(fixture: &Fixture, held: &Value) -> Witness {
    let peer = &held["original_cli"];
    let witness = Witness::open(peer["pid"].as_u64().unwrap() as u32);
    let identity = witness.record();
    assert_eq!(identity["ppid"], fixture.keeper.id());
    assert_eq!(
        identity["birth"],
        peer["birth"].as_u64().unwrap().to_string()
    );
    assert_eq!(peer["uid"], unsafe { libc::geteuid() });
    assert_eq!(
        identity["exe"],
        json!(fs::canonicalize(std::env::var_os("NATIVE_KEEPER_DOCKER").unwrap()).unwrap())
    );
    witness.signal(0);
    retain(&fixture.root, "original-create-cli.json", &identity);
    witness
}

fn completed_wire(relay: &RelayActor, report: &Value, original: &Value) -> Value {
    let requests = report["requests"].as_array().unwrap();
    let creates: Vec<_> = requests
        .iter()
        .filter(|value| value["method"] == "POST")
        .collect();
    assert_eq!(creates.len(), 1);
    for request in requests {
        if request["method"] != "POST" {
            assert!(request["method"] == "HEAD" || request["method"] == "GET");
            assert_eq!(request["path"], "/_ping");
        }
    }
    let exchange = creates[0];
    let request = actual_request(&relay.evidence, original, exchange);
    let (id, response) = original_response(&relay.evidence);
    assert_eq!(report["create_request_count"], 1);
    assert_eq!(report["create_forward_count"], 1);
    assert_eq!(report["create_forward_bytes"], request["request_bytes"]);
    assert_eq!(report["create_forward_complete"], true);
    assert_eq!(report["create_response_complete"], true);
    assert_eq!(exchange["forward_bytes"], request["request_bytes"]);
    assert_eq!(exchange["forward_complete"], true);
    assert_eq!(exchange["response_status"], 201);
    assert_eq!(exchange["response_complete"], true);
    assert_eq!(exchange["response_bytes"], response.len());
    assert_eq!(exchange["response_sha256"], digest(&response));
    json!({"original_full_id":id,"original_cli":exchange["original_cli"],"request":request,
        "response_bytes":response.len(),"response_sha256":digest(&response),
        "actual_http_status":201,"create_forward_count":report["create_forward_count"]})
}

fn wait_response(relay: &mut RelayActor) -> (String, Vec<u8>) {
    let until = Instant::now() + Duration::from_secs(8);
    while !relay.evidence.join("original-response.bin").exists() {
        if relay.child.try_wait().unwrap().is_some() {
            // Publication can race exists() and the original wait. Read the
            // atomically published response before treating exit as loss.
            assert!(
                relay.evidence.join("original-response.bin").exists(),
                "relay exited before original response"
            );
            break;
        }
        assert!(Instant::now() < until, "no original daemon response");
        std::thread::sleep(Duration::from_millis(2));
    }
    original_response(&relay.evidence)
}

fn socket_wait(stream: &UnixStream, event: i16, until: Instant) -> std::io::Result<()> {
    loop {
        if Instant::now() >= until {
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "independent_http_deadline",
            ));
        }
        let mut descriptor = libc::pollfd {
            fd: stream.as_raw_fd(),
            events: event,
            revents: 0,
        };
        let result = unsafe { libc::poll(&mut descriptor, 1, 2) };
        if result < 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error);
        }
        if descriptor.revents & (libc::POLLERR | libc::POLLNVAL) != 0 {
            return Err(std::io::Error::other("independent_http_descriptor_error"));
        }
        if descriptor.revents & (event | libc::POLLHUP) != 0 {
            return Ok(());
        }
    }
}

fn direct_404(fixture: &Fixture, original: &Value) -> Value {
    let endpoint = original["create"]["target"]["endpoint"].as_str().unwrap();
    let path = PathBuf::from(endpoint.strip_prefix("unix://").unwrap());
    let before = socket_identity(&path);
    let target = &original["create"]["target"]["peer"];
    assert_eq!(before["device"], target["socket_device"]);
    assert_eq!(before["inode"], target["socket_inode"]);
    let name = original["create"]["spec"]["name"].as_str().unwrap();
    assert_eq!(
        name,
        format!("custody-test-{}", original["nonce"].as_str().unwrap())
    );
    let request = format!(
        "GET /v1.48/containers/{name}/json HTTP/1.1\r\nHost: docker\r\nConnection: close\r\n\r\n"
    )
    .into_bytes();
    retain_bytes(&fixture.root, "early-direct-request.bin", &request);
    let raw = unsafe {
        libc::socket(
            libc::AF_UNIX,
            libc::SOCK_STREAM | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK,
            0,
        )
    };
    assert!(raw >= 0, "{}", std::io::Error::last_os_error());
    let owned = unsafe { OwnedFd::from_raw_fd(raw) };
    let mut address: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    address.sun_family = libc::AF_UNIX as libc::sa_family_t;
    let bytes = path.as_os_str().as_bytes();
    assert!(bytes.len() < address.sun_path.len() && !bytes.contains(&0));
    for (destination, byte) in address.sun_path.iter_mut().zip(bytes) {
        *destination = *byte as libc::c_char;
    }
    let connected = unsafe {
        libc::connect(
            owned.as_raw_fd(),
            (&address as *const libc::sockaddr_un).cast(),
            std::mem::size_of_val(&address) as libc::socklen_t,
        )
    };
    assert_eq!(
        connected,
        0,
        "single nonblocking original-target connect: {}",
        std::io::Error::last_os_error()
    );
    let mut stream = UnixStream::from(owned);
    let mut credentials: libc::ucred = unsafe { std::mem::zeroed() };
    let mut size = std::mem::size_of_val(&credentials) as libc::socklen_t;
    assert_eq!(
        unsafe {
            libc::getsockopt(
                stream.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                (&mut credentials as *mut libc::ucred).cast(),
                &mut size,
            )
        },
        0
    );
    assert_eq!(size as usize, std::mem::size_of_val(&credentials));
    assert!(credentials.pid > 0);
    let peer = json!({"pid":credentials.pid,"uid":credentials.uid,
        "process_birth":proc_stat(credentials.pid as u32).0});
    for field in ["pid", "uid", "process_birth"] {
        assert_eq!(peer[field], target[field]);
    }
    let started = now();
    let until = Instant::now() + Duration::from_secs(3);
    let mut sent = 0;
    let mut response = Vec::new();
    let mut eof = false;
    let result = (|| -> std::io::Result<()> {
        while sent < request.len() {
            if Instant::now() >= until {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "independent_http_write_deadline",
                ));
            }
            match stream.write(&request[sent..]) {
                Ok(0) => return Err(std::io::Error::other("independent_http_zero_write")),
                Ok(count) => sent += count,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    socket_wait(&stream, libc::POLLOUT, until)?
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => (),
                Err(error) => return Err(error),
            }
        }
        let mut chunk = [0; 4096];
        loop {
            if Instant::now() >= until {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "independent_http_read_deadline",
                ));
            }
            match stream.read(&mut chunk) {
                Ok(0) => {
                    eof = true;
                    return Ok(());
                }
                Ok(count) => {
                    if response.len() + count > WIRE_LIMIT {
                        return Err(std::io::Error::other("independent_http_response_limit"));
                    }
                    response.extend_from_slice(&chunk[..count]);
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    socket_wait(&stream, libc::POLLIN, until)?
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => (),
                Err(error) => return Err(error),
            }
        }
    })();
    retain_bytes(&fixture.root, "early-direct-response.bin", &response);
    let observation = json!({"endpoint":endpoint,"socket":before,"peer":peer,"started_ms":started,"finished_ms":now(),
        "request_sha256":digest(&request),"request_bytes":request.len(),"written_bytes":sent,
        "response_sha256":digest(&response),"response_bytes":response.len(),"response_eof":eof,
        "error":result.as_ref().err().map(ToString::to_string),"daemon_generation_qualified":false});
    retain(&fixture.root, "early-direct-http.json", &observation);
    result.unwrap();
    assert_eq!(sent, request.len());
    assert!(eof);
    assert_eq!(socket_identity(&path), before);
    let (first, body) = http_message(&response);
    assert_eq!(first, "HTTP/1.1 404 Not Found");
    let body: Value = serde_json::from_slice(body).unwrap();
    assert!(body["message"].as_str().unwrap().contains(name));
    assert!(
        body["message"]
            .as_str()
            .unwrap()
            .contains("No such container")
    );
    observation
}

// Only the deliberately introduced lookalike belongs to this guard. The
// original actual Create ID is registered in Fixture's exact-ID rescue slot.
struct Lookalike {
    id: String,
    docker: String,
    endpoint: String,
    root: PathBuf,
    removed: bool,
}
impl Lookalike {
    fn create(fixture: &Fixture, original: &Value) -> Self {
        let name = original["create"]["spec"]["name"].as_str().unwrap();
        let image = original["config"]["image"].as_str().unwrap();
        let attempt = format!(
            "custody.test.attempt={}",
            original["attempt"].as_str().unwrap()
        );
        let nonce = format!("custody.test.nonce={}", original["nonce"].as_str().unwrap());
        let fingerprint = format!(
            "custody.test.create={}",
            original["create"]["fingerprint"].as_str().unwrap()
        );
        let output = fixture.docker(&[
            "create",
            "--network",
            "none",
            "--read-only",
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges",
            "--user",
            "65532:65532",
            "--memory",
            "32m",
            "--pids-limit",
            "8",
            "--cpus",
            "0.25",
            "--name",
            name,
            "--label",
            &attempt,
            "--label",
            &nonce,
            "--label",
            &fingerprint,
            "--entrypoint",
            "/usr/bin/sleep",
            image,
            "120",
        ]);
        let id = std::str::from_utf8(&output).unwrap().trim().to_owned();
        assert!(full_id(&id));
        let guard = Self {
            id,
            docker: fixture.docker.clone(),
            endpoint: fixture.endpoint.clone(),
            root: fixture.root.clone(),
            removed: false,
        };
        retain_bytes(&fixture.root, "lookalike-create.stdout", &output);
        guard
    }
    fn retire(&mut self, fixture: &Fixture) -> Value {
        let output = fixture.docker_result(&["rm", "--force", &self.id]);
        let observed = json!({"harness_cleanup_only":true,"id":self.id,"status":output.status.code(),
            "stdout":String::from_utf8_lossy(&output.stdout),"stderr":String::from_utf8_lossy(&output.stderr)});
        retain(&fixture.root, "lookalike-harness-cleanup.json", &observed);
        assert!(output.status.success());
        assert_eq!(std::str::from_utf8(&output.stdout).unwrap().trim(), self.id);
        absent(fixture, &self.id, "lookalike-harness-absence.txt");
        self.removed = true;
        observed
    }
}
impl Drop for Lookalike {
    fn drop(&mut self) {
        if self.removed {
            return;
        }
        let result = Command::new("/usr/bin/timeout")
            .args(["--signal=KILL", "5"])
            .arg(&self.docker)
            .args(["--host", &self.endpoint, "--config"])
            .arg(self.root.join("docker-config"))
            .args(["rm", "--force", &self.id])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .output();
        let _ = fs::write(self.root.join("lookalike-rescue.json"), serde_json::to_vec_pretty(&json!({
            "not_keeper_release":true,"exact_id":self.id,"command_success":result.as_ref().is_ok_and(|value|value.status.success())})).unwrap());
        eprintln!("test_rescue lookalike exact ID only; original assertion remains failed");
    }
}

fn candidates(fixture: &Fixture, original: &Value, name: &str) -> Vec<String> {
    let filter = format!(
        "label=custody.test.nonce={}",
        original["nonce"].as_str().unwrap()
    );
    let output = fixture.docker(&[
        "container",
        "ls",
        "--all",
        "--no-trunc",
        "--filter",
        &filter,
        "--format",
        "{{.ID}}",
    ]);
    retain_bytes(&fixture.root, name, &output);
    std::str::from_utf8(&output)
        .unwrap()
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            assert!(full_id(line));
            line.to_owned()
        })
        .collect()
}

fn event_ids(observation: &Value, creates: &[&str], starts: &[&str]) {
    for (action, expected) in [("create", creates), ("start", starts)] {
        let mut ids: Vec<_> = observation["selected_events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|event| event["Action"] == action)
            .map(|event| event["Actor"]["ID"].as_str().unwrap())
            .collect();
        let mut expected = expected.to_vec();
        ids.sort_unstable();
        expected.sort_unstable();
        assert_eq!(ids, expected, "actual {action} event IDs");
    }
}

fn timeout_original_create(fixture: &mut Fixture, cli: &Witness, original: &Value) -> Value {
    let observed = failed_original_create(
        fixture,
        cli,
        original,
        "TimedOut",
        &["original_cli_deadline"],
        10,
    );
    assert!(observed["capture"]["elapsed_ms"].as_u64().unwrap() >= 8000);
    observed
}

fn failed_original_create(
    fixture: &mut Fixture,
    cli: &Witness,
    original: &Value,
    kind: &str,
    reasons: &[&str],
    wait_seconds: u64,
) -> Value {
    let status = wait_child(&mut fixture.keeper, Duration::from_secs(wait_seconds));
    assert!(!status.success());
    let report = wait_json(&fixture.root.join("report.json"), Duration::from_secs(1));
    assert_eq!(report["create_outcome"], "unknown");
    assert_eq!(report["cleanup_debt"], true);
    assert_eq!(report["error_kind"], kind);
    assert_eq!(report["original_preparation"], original["preparation"]);
    assert_eq!(report["create_intent"], original["create"]);
    let error = report["error"].as_str().unwrap();
    assert!(error.starts_with("docker_command [\"create\","));
    let capture: Value = serde_json::from_str(&error[error.find('{').unwrap()..]).unwrap();
    let reason = capture["reason"].as_str().unwrap();
    assert!(
        reasons.contains(&reason),
        "original Create reason {reason:?}, expected one of {reasons:?}"
    );
    assert_eq!(capture["original_child_pid"], cli.pid);
    assert_eq!(capture["original_handle"], "child_self_pidfd_before_exec");
    assert!(capture["status_before_cleanup"].is_null());
    assert_eq!(capture["original_exit_observed_before_cleanup"], false);
    assert!(capture["original_wait_error_before_cleanup"].is_null());
    assert_eq!(capture["stdout_eof"], false);
    assert_eq!(capture["stderr_eof"], false);
    assert_eq!(capture["stdout_bytes"], 0);
    assert_eq!(capture["original_child_joined"], true);
    cli.wait_exit(Duration::from_secs(1));
    assert!(!fixture.root.join("created.json").exists());
    let after = record(fixture, "c02-after-original-timeout.json");
    pending_create(&after);
    original_preserved(&after, original);
    let observation = json!({"original_keeper_parent_wait":true,"keeper_status":status.code(),
        "original_cli_pid":cli.pid,"original_cli_birth":cli.birth,
        "independent_original_pidfd_exit":true,"observed_ms":now(),"capture":capture,
        "typed_original_create_wait":after["facts"]["create_cli_wait"],
        "raw_capture_join_is_not_typed_recovery_release":true,"report":report});
    retain(
        &fixture.root,
        "actual-create-capture-timeout.json",
        &observation,
    );
    observation
}

fn paired_pass(events: Option<&Events>) {
    let (mut fixture, mut relay, reservation) =
        start_with_observer("c02-relay-pass", "pass", events.is_none());
    let prepared = if events.is_none() {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fixture.prepared())) {
            Ok(prepared) => prepared,
            Err(original) => {
                // Only after failed Prepare: retain the original relay if possible.
                // Its existing finish waits are 8s child + 1s pidfd + 1s report.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| relay.finish()));
                std::panic::resume_unwind(original)
            }
        }
    } else {
        fixture.prepared()
    };
    let attach = Witness::open(prepared["attach_cli_pid"].as_u64().unwrap() as u32);
    retain(
        &fixture.root,
        "paired-original-attach.json",
        &attach.record(),
    );
    // The existing two-second prepared window is not spent on relay inspection.
    fixture.send(&json!({"kind":"stop"}));
    let release = fixture.finish(true);
    attach.wait_exit(Duration::from_secs(1));
    assert_eq!(release["release"]["cleanup_debt"], false);
    assert_eq!(release["release"]["init_settled"], true);
    assert_eq!(release["terminal_journal_acknowledged"], true);
    assert_eq!(release["start_frames_queued"], 0);
    assert_eq!(release["write_frames_queued"], 0);
    assert_eq!(release["init_observation"]["launches"], 0);
    assert!(release["accepted_deadline"].is_null());
    let original = record(&fixture, "paired-terminal-journal.json");
    assert_eq!(original["preparation"], reservation["preparation"]);
    assert!(original["workload"].is_null());
    assert_eq!(original["inputs"], json!([]));
    assert_eq!(original["facts"]["create_cli_wait"], "joined");
    assert_eq!(original["facts"]["attach_cli_wait"], "joined");
    assert_eq!(original["facts"]["init"], "settled");
    let relayed = relay.finish();
    let wire = completed_wire(&relay, &relayed, &original);
    let create = relayed["requests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|value| value["method"] == "POST")
        .unwrap();
    route(&original, &reservation, &relay, create);
    assert_eq!(
        wire["original_full_id"],
        prepared["binding"]["container_id"]
    );
    assert_eq!(original["container_id"], wire["original_full_id"]);
    assert_eq!(create["client_delivery_complete"], true);
    assert_eq!(create["client_delivery_bytes"], wire["response_bytes"]);
    assert!(relayed["held_stage"].is_null());
    assert_eq!(relayed["release_observed"], false);
    assert_eq!(relayed["response_discarded"], false);
    assert!(candidates(&fixture, &original, "paired-final-candidates.txt").is_empty());
    let actual_events = events.map(|events| {
        let observed = events.record(&fixture, "paired-final", 1, 1);
        let id = wire["original_full_id"].as_str().unwrap();
        event_ids(&observed, &[id], &[id]);
        observed
    });
    let observation = json!({"case":"paired_pass","wire":wire,"relay":relayed,
        "original_preparation":original["preparation"],"original_clean_release":release,
        "actual_docker_events":actual_events,"eventHistoryQualified":events.is_some()});
    retain(&fixture.root, "create-ack-observation.json", &observation);
    println!("host_keeper_create_ack {observation}");
}

fn lost_response(events: &Events, mismatching_replacement: bool) {
    let case = if mismatching_replacement {
        "c02-create-profile-refusal"
    } else {
        "c02-create-response-lost"
    };
    let (mut fixture, mut relay, reservation) = start(case, "hold_create_response");
    let held = relay.held("after_create_response");
    let (id, response_before) = original_response(&relay.evidence);
    // The response supplies an independently observed full ID even though the
    // keeper never received it. Register only that exact ID for failure rescue.
    fixture.id = Some(id.clone());
    let cli = create_cli(&fixture, &held);
    let original = record(&fixture, "c02-held-create-intent.json");
    pending_create(&original);
    route(&original, &reservation, &relay, &held["request"]);
    let request_before = actual_request(&relay.evidence, &original, &held["request"]);
    assert_eq!(held["create_forward_count"], 1);
    assert_eq!(held["create_forward_complete"], true);
    assert_eq!(held["create_response_complete"], true);
    assert_eq!(held["request"]["response_status"], 201);
    assert_eq!(held["request"]["response_sha256"], digest(&response_before));
    assert_eq!(held["request"]["client_delivery_bytes"], 0);
    assert_eq!(held["request"]["client_delivery_complete"], false);
    let created = inspect(&fixture, &id, "independent-created-while-reply-held.json");
    actual_created(&created, &id, &original);
    let timeout = timeout_original_create(&mut fixture, &cli, &original);
    // Both original processes are now observed terminated. Only now discard
    // the held real reply; discarding it cannot be mistaken for a fresh reply.
    let released_ms = now();
    assert!(released_ms >= timeout["observed_ms"].as_u64().unwrap());
    relay.release();
    let relayed = relay.finish();
    assert_eq!(relayed["client_eof_before_release"], true);
    assert_eq!(relayed["response_discarded"], true);
    assert_eq!(relayed["release_observed"], true);
    let wire = completed_wire(&relay, &relayed, &original);
    assert_eq!(wire["original_full_id"], id);
    assert_eq!(wire["request"], request_before);
    assert_eq!(wire["response_sha256"], digest(&response_before));

    let outcome = if mismatching_replacement {
        // Explicit input fault, not a keeper cleanup or release receipt.
        let removed = fixture.docker_result(&["rm", "--force", &id]);
        let fault = json!({"input_fault_only":true,"original_full_id":id,"status":removed.status.code(),
            "stdout":String::from_utf8_lossy(&removed.stdout),"stderr":String::from_utf8_lossy(&removed.stderr)});
        retain(&fixture.root, "input-fault-original-removal.json", &fault);
        assert!(removed.status.success());
        assert_eq!(std::str::from_utf8(&removed.stdout).unwrap().trim(), id);
        absent(&fixture, &id, "input-fault-original-absence.txt");
        let mut lookalike = Lookalike::create(&fixture, &original);
        assert_ne!(lookalike.id, id);
        let before = inspect(&fixture, &lookalike.id, "lookalike-before-recovery.json");
        assert_eq!(before["Name"], created["Name"]);
        labels(&before["Config"]["Labels"], &original);
        assert_eq!(before["Image"], created["Image"]);
        assert_eq!(before["State"]["Status"], "created");
        assert_eq!(before["State"]["Running"], false);
        assert_eq!(before["State"]["Pid"], 0);
        assert_eq!(before["Config"]["Entrypoint"], json!(["/usr/bin/sleep"]));
        assert_ne!(
            before["Config"]["Entrypoint"],
            created["Config"]["Entrypoint"]
        );
        assert_ne!(
            before["HostConfig"]["Memory"],
            created["HostConfig"]["Memory"]
        );
        let refused = fixture.recover("mismatching-candidate", false).finish();
        recovery_facts(&refused, &original);
        assert_eq!(refused["discovered_full_id"], lookalike.id);
        assert!(refused["original_full_id"].is_null());
        assert_eq!(refused["matching_immutable_projection"], false);
        assert_eq!(refused["exact_removal_acknowledged"], false);
        assert_eq!(refused["removal_executed_this_recovery"], false);
        assert!(
            refused["error"]
                .as_str()
                .unwrap()
                .contains("container_profile_mismatch")
        );
        let after = inspect(&fixture, &lookalike.id, "lookalike-after-recovery.json");
        assert_eq!(
            after, before,
            "foreign immutable and physical state changed"
        );
        assert_eq!(
            candidates(&fixture, &original, "lookalike-retained-candidates.txt"),
            [lookalike.id.clone()]
        );
        let journal = record(&fixture, "c02-profile-refusal-journal.json");
        original_preserved(&journal, &original);
        pending_create(&journal);
        let cleanup = lookalike.retire(&fixture);
        assert!(candidates(&fixture, &original, "lookalike-final-candidates.txt").is_empty());
        json!({"input_fault":fault,"foreign_full_id":lookalike.id,"foreign_unchanged":true,
            "recovery":refused,"separate_harness_cleanup":cleanup})
    } else {
        let recovered = fixture.recover("lost-response", false).finish();
        recovery_facts(&recovered, &original);
        assert_eq!(recovered["discovered_full_id"], id);
        assert_eq!(recovered["original_full_id"], id);
        assert_eq!(recovered["matching_immutable_projection"], true);
        assert_eq!(recovered["exact_removal_acknowledged"], true);
        assert_eq!(recovered["removal_executed_this_recovery"], true);
        let after = record(&fixture, "c02-reconciled-journal.json");
        original_preserved(&after, &original);
        assert_eq!(after["container_id"], id);
        assert_eq!(after["validated_binding"]["container_id"], id);
        assert_eq!(after["recovery_exact_removal"]["container_id"], id);
        assert!(candidates(&fixture, &original, "lost-response-final-candidates.txt").is_empty());
        recovered
    };
    absent(&fixture, &id, "original-final-absence.txt");
    let actual_events = events.record(
        &fixture,
        "response-loss-final",
        if mismatching_replacement { 2 } else { 1 },
        0,
    );
    let mut expected_ids = vec![id.as_str()];
    if mismatching_replacement {
        expected_ids.push(outcome["foreign_full_id"].as_str().unwrap());
    }
    event_ids(&actual_events, &expected_ids, &[]);
    assert_eq!(
        bounded_bytes(&relay.evidence.join("original-request.bin")).len(),
        request_before["request_bytes"].as_u64().unwrap() as usize
    );
    assert_eq!(
        digest(&bounded_bytes(&relay.evidence.join("original-request.bin"))),
        request_before["request_sha256"]
    );
    fixture.settle_after_crash();
    let observation = json!({"case":if mismatching_replacement {"mismatching_replacement"} else {"lost_response"},
        "original_full_id":id,"wire":wire,"relay":relayed,"actual_timeout":timeout,"outcome":outcome,
        "held_reply_released_ms":released_ms,"actual_docker_events":actual_events,
        "original_preparation":original["preparation"],"original_create_intent":original["create"]});
    retain(&fixture.root, "create-ack-observation.json", &observation);
    println!("host_keeper_create_ack {observation}");
}

fn late_request(events: &Events) {
    let (mut fixture, mut relay, reservation) =
        start("c02-create-request-late", "hold_create_request");
    let held = relay.held("before_create_forward");
    let cli = create_cli(&fixture, &held);
    let original = record(&fixture, "c02-held-create-intent.json");
    pending_create(&original);
    route(&original, &reservation, &relay, &held["request"]);
    let request_before = actual_request(&relay.evidence, &original, &held["request"]);
    let original_bytes = bounded_bytes(&relay.evidence.join("original-request.bin"));
    assert_eq!(held["create_forward_count"], 0);
    assert_eq!(held["create_forward_bytes"], 0);
    assert_eq!(held["create_forward_complete"], false);
    assert_eq!(held["create_response_complete"], false);
    assert!(!relay.evidence.join("original-response.bin").exists());
    assert!(fixture.keeper.try_wait().unwrap().is_none());
    fixture.crash_keeper();
    cli.wait_exit(Duration::from_secs(3));
    let cli_exit_ms = now();
    retain(
        &fixture.root,
        "late-original-cli-exit.json",
        &json!({
        "pid":cli.pid,"birth":cli.birth,"independent_original_pidfd_exit":true,
        "observed_ms":cli_exit_ms,"original_parent_wait":"unknown"}),
    );
    let absence = direct_404(&fixture, &original);
    assert!(absence["started_ms"].as_u64().unwrap() >= cli_exit_ms);
    let first = fixture.recover("early-empty", false).finish();
    let early_recovery_completed_ms = now();
    recovery_facts(&first, &original);
    assert_eq!(first["empty_discovery_observed"], true);
    assert!(first["original_full_id"].is_null());
    assert!(first["discovered_full_id"].is_null());
    assert_eq!(first["matching_immutable_projection"], false);
    assert_eq!(first["exact_removal_acknowledged"], false);
    assert_eq!(first["removal_executed_this_recovery"], false);
    let early = record(&fixture, "c02-early-empty-journal.json");
    original_preserved(&early, &original);
    pending_create(&early);
    let early_events = events.record(&fixture, "late-early-empty", 0, 0);
    event_ids(&early_events, &[], &[]);
    assert!(!relay.evidence.join("original-response.bin").exists());
    assert_eq!(
        bounded_bytes(&relay.evidence.join("original-request.bin")),
        original_bytes
    );
    assert!(relay.child.try_wait().unwrap().is_none());
    relay.original.as_ref().unwrap().signal(0);
    let released_ms = now();
    assert!(released_ms >= early_recovery_completed_ms);
    relay.release();
    let (id, _) = wait_response(&mut relay);
    let late_response_observed_ms = now();
    assert!(late_response_observed_ms >= released_ms);
    fixture.id = Some(id.clone());
    let relayed = relay.finish();
    assert_eq!(relayed["client_eof_before_release"], true);
    assert_eq!(relayed["release_observed"], true);
    assert_eq!(relayed["response_discarded"], false);
    let wire = completed_wire(&relay, &relayed, &original);
    assert_eq!(wire["original_cli"], held["original_cli"]);
    assert_eq!(wire["request"], request_before);
    assert_eq!(wire["original_full_id"], id);
    assert_eq!(
        bounded_bytes(&relay.evidence.join("original-request.bin")),
        original_bytes
    );
    let create = relayed["requests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|value| value["method"] == "POST")
        .unwrap();
    assert_eq!(create["client_delivery_complete"], false);
    assert!(create["client_delivery_error"].is_string());
    let created = inspect(&fixture, &id, "independent-late-created.json");
    actual_created(&created, &id, &original);
    let second = fixture.recover("late-original", false).finish();
    recovery_facts(&second, &original);
    assert_eq!(second["discovered_full_id"], id);
    assert_eq!(second["original_full_id"], id);
    assert_eq!(second["matching_immutable_projection"], true);
    assert_eq!(second["exact_removal_acknowledged"], true);
    assert_eq!(second["removal_executed_this_recovery"], true);
    let after = record(&fixture, "c02-late-reconciled-journal.json");
    original_preserved(&after, &original);
    assert_eq!(after["container_id"], id);
    assert_eq!(after["recovery_exact_removal"]["container_id"], id);
    assert_eq!(
        after["observations"]["recoveries"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    absent(&fixture, &id, "late-original-final-absence.txt");
    assert!(candidates(&fixture, &original, "late-original-final-candidates.txt").is_empty());
    let final_events = events.record(&fixture, "late-final", 1, 0);
    event_ids(&final_events, &[&id], &[]);
    fixture.settle_after_crash();
    let observation = json!({"case":"late_request","original_full_id":id,"wire":wire,"relay":relayed,
        "original_cli_exit_observed_ms":cli_exit_ms,"early_recovery_completed_ms":early_recovery_completed_ms,
        "same_request_released_ms":released_ms,"late_response_observed_ms":late_response_observed_ms,
        "early_docker_events":early_events,"final_docker_events":final_events,
        "early_direct_http":absence,"early_recovery":first,"late_recovery":second,
        "original_preparation":original["preparation"],"original_create_intent":original["create"]});
    retain(&fixture.root, "create-ack-observation.json", &observation);
    println!("host_keeper_create_ack {observation}");
}

fn delayed_response_keeps_pending_input(events: &Events) {
    let (mut fixture, mut relay, reservation) =
        start("c02-create-wait-delay", "hold_create_response_then_deliver");
    let held = relay.held("after_create_response");
    let (id, response) = original_response(&relay.evidence);
    fixture.id = Some(id.clone());
    let cli = create_cli(&fixture, &held);
    let original = record(&fixture, "c02-held-create-intent.json");
    pending_create(&original);
    route(&original, &reservation, &relay, &held["request"]);
    fixture.send(&json!({"kind":"query"}));
    fixture.send_wire(&json!({"protocol_version":99,"request":{"kind":"stop"}}));
    fixture.send(&json!({"kind":"write","request_id":"early","bytes_hex":"61"}));
    fixture.send_bytes(b"{\"protocol_version\":1,\"request\":{\"kind\":\"que");
    let held_at = Instant::now();
    std::thread::sleep(Duration::from_millis(3200));
    assert!(held_at.elapsed() >= Duration::from_millis(3200));
    assert!(fixture.keeper.try_wait().unwrap().is_none());
    cli.signal(0);
    let before = record(&fixture, "c02-after-old-create-cap.json");
    pending_create(&before);
    assert_eq!(before, original);
    relay.release();
    let prepared = fixture.prepared();
    assert_eq!(prepared["binding"]["container_id"], id);
    // Finish only after the same Lines buffer crossed into Session.
    fixture.send_bytes(b"ry\"}}\n");
    fixture.matching(|value| value["kind"] == "keeper_observation");
    fixture.send(&json!({"kind":"stop"}));
    let release = fixture.finish(true);
    cli.wait_exit(Duration::from_secs(1));
    assert_eq!(release["frontend_requests"], 5);
    assert_eq!(release["refused_requests"], 2);
    assert_eq!(release["start_frames_queued"], 0);
    assert_eq!(release["write_frames_queued"], 0);
    assert_eq!(release["release"]["cleanup_debt"], false);
    let after = record(&fixture, "c02-delayed-terminal-journal.json");
    assert_eq!(after["preparation"], reservation["preparation"]);
    assert!(after["workload"].is_null());
    assert_eq!(after["inputs"], json!([]));
    let relayed = relay.finish();
    let wire = completed_wire(&relay, &relayed, &original);
    assert_eq!(wire["original_full_id"], id);
    assert_eq!(wire["response_sha256"], digest(&response));
    assert_eq!(relayed["mode"], "hold_create_response_then_deliver");
    assert_eq!(relayed["client_eof_before_release"], false);
    assert_eq!(relayed["response_discarded"], false);
    assert_eq!(relayed["release_observed"], true);
    let create = relayed["requests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|value| value["method"] == "POST")
        .unwrap();
    assert_eq!(create["client_delivery_complete"], true);
    assert_eq!(create["client_delivery_bytes"], wire["response_bytes"]);
    let observed = events.record(&fixture, "delayed-success-final", 1, 1);
    event_ids(&observed, &[&id], &[&id]);
    retain(
        &fixture.root,
        "create-wait-observation.json",
        &json!({"case":"delayed_success",
        "held_at_least_ms":3200,"original_preparation":reservation["preparation"],
        "wire":wire,"relay":relayed,"original_release":release,"events":observed}),
    );
}

fn responsive_create_cutoff(events: &Events, selection: &str) {
    let case = format!("c02-create-wait-{selection}");
    let short = selection == "expiry";
    let (mut fixture, mut relay, reservation) =
        start_profile(&case, "hold_create_response", false, short);
    let held = relay.held("after_create_response");
    let (id, _) = original_response(&relay.evidence);
    fixture.id = Some(id.clone());
    let cli = create_cli(&fixture, &held);
    let original = record(&fixture, "c02-held-create-intent.json");
    pending_create(&original);
    route(&original, &reservation, &relay, &held["request"]);
    assert_eq!(held["request"]["client_delivery_bytes"], 0);
    let triggered = Instant::now();
    let (kind, reasons): (&str, &[&str]) = match selection {
        "stop" => {
            fixture.send_bytes(b"{\"protocol_version\":1,\"request\":{\"kind\":\"query\"}}\n{\"protocol_version\":1,\"request\":{\"kind\":\"stop\"}}\n");
            ("Interrupted", &["controller_stop"])
        }
        "partial-stop" => {
            fixture.send_bytes(b"{\"protocol_version\":1,\"request\":{\"kind\":\"query\"}}\n{\"protocol_version\":1,\"request\":{\"kind\":\"sto");
            std::thread::sleep(Duration::from_millis(25));
            assert!(fixture.keeper.try_wait().unwrap().is_none());
            cli.signal(0);
            fixture.send_bytes(b"p\"}}\n");
            ("Interrupted", &["controller_stop"])
        }
        "eof" => {
            fixture.controller.kill().unwrap();
            fixture.controller.wait().unwrap();
            ("Other", &["original_controller_lost"])
        }
        // The same original expiry has two source paths: the journal handles an
        // exact zero, while clock::remaining rejects a time past that expiry.
        "expiry" => (
            "Other",
            &[
                "original_preparation_deadline_expired",
                "original_deadline_expired",
            ],
        ),
        _ => panic!("closed Create cutoff case"),
    };
    let failure = failed_original_create(&mut fixture, &cli, &original, kind, reasons, 2);
    assert!(triggered.elapsed() < Duration::from_secs(3));
    let after = record(&fixture, "c02-responsive-cutoff.json");
    assert_eq!(after["cutoff"], true);
    assert_eq!(after["terminal"], true);
    assert_eq!(after["init_start_intent"], false);
    assert_eq!(after["facts"]["attach_cli_wait"], "not_started");
    assert_eq!(after["preparation"], reservation["preparation"]);
    if short {
        let preparation = &reservation["preparation"];
        assert_eq!(
            preparation["deadline"]["expires_ms"].as_u64().unwrap()
                - preparation["accepted_ms"].as_u64().unwrap(),
            1000
        );
        assert!(now() >= preparation["deadline"]["expires_ms"].as_u64().unwrap());
    }
    relay.release();
    let relayed = relay.finish();
    assert_eq!(relayed["client_eof_before_release"], true);
    assert_eq!(relayed["response_discarded"], true);
    let wire = completed_wire(&relay, &relayed, &original);
    let recovered = fixture.recover("responsive-cutoff", false).finish();
    recovery_facts(&recovered, &original);
    assert_eq!(recovered["original_full_id"], id);
    assert_eq!(recovered["exact_removal_acknowledged"], true);
    assert_eq!(recovered["removal_executed_this_recovery"], true);
    absent(&fixture, &id, "responsive-final-absence.txt");
    let observed = events.record(&fixture, "responsive-cutoff-final", 1, 0);
    event_ids(&observed, &[&id], &[]);
    retain(
        &fixture.root,
        "create-wait-observation.json",
        &json!({"case":selection,
        "failure":failure,"wire":wire,"relay":relayed,"recovery":recovered,"events":observed,
        "original_preparation":reservation["preparation"]}),
    );
    fixture.settle_after_crash();
}

#[test]
fn c02_lost_and_late_original_create_ack_reconcile_without_replay() {
    if let Some(selection) = std::env::var_os("CUSTODY_COLD_CREATE_CASE") {
        assert_eq!(selection, "cold-node-pass-v1");
        paired_pass(None);
        return;
    }
    let mut events = Events::open("c02");
    paired_pass(Some(&events));
    lost_response(&events, false);
    late_request(&events);
    lost_response(&events, true);
    delayed_response_keeps_pending_input(&events);
    for selection in ["stop", "partial-stop", "eof", "expiry"] {
        responsive_create_cutoff(&events, selection);
    }
    events.close();
}
