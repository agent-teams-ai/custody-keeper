//! Independent effect observations for original intent and crash boundaries.
use super::*;
use std::os::unix::fs::MetadataExt;
use std::time::{SystemTime, UNIX_EPOCH};
fn epoch() -> String {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    format!("{}.{:09}", t.as_secs(), t.subsec_nanos())
}
fn retain(root: &Path, name: &str, value: &Value) {
    fs::write(root.join(name), serde_json::to_vec_pretty(value).unwrap()).unwrap();
}
pub(super) struct Events {
    root: PathBuf,
    docker: String,
    endpoint: String,
    since: String,
    id: String,
    closed: bool,
}
impl Events {
    pub(super) fn open(name: &str) -> Self {
        let root = PathBuf::from(std::env::var_os("NATIVE_KEEPER_EVIDENCE").unwrap())
            .join(format!("event-oracle-{name}"));
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        fs::create_dir(root.join("config")).unwrap();
        fs::set_permissions(root.join("config"), fs::Permissions::from_mode(0o700)).unwrap();
        let mut owner = Self {
            root,
            docker: std::env::var("NATIVE_KEEPER_DOCKER").unwrap(),
            endpoint: std::env::var("NATIVE_KEEPER_ENDPOINT").unwrap(),
            since: epoch(),
            id: String::new(),
            closed: false,
        };
        let image = std::env::var("NATIVE_KEEPER_IMAGE").unwrap();
        let raw = owner.run(&[
            "create",
            "--name",
            &format!("keeper-event-fence-{name}-{}", std::process::id()),
            "--network",
            "none",
            "--read-only",
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges",
            "--user",
            "65532:65532",
            "--pids-limit",
            "4",
            "--memory",
            "32m",
            "--entrypoint",
            "/bin/sleep",
            &image,
            "600",
        ]);
        owner.id = std::str::from_utf8(&raw).unwrap().trim().into();
        assert_eq!(owner.id.len(), 64);
        owner.run(&["start", &owner.id]);
        retain(
            &owner.root,
            "positive-fence.json",
            &json!({"id":owner.id,"since":owner.since,
            "purpose":"independent_history_completeness_control","authority_clock":false}),
        );
        owner
    }
    fn run(&self, args: &[&str]) -> Vec<u8> {
        let out = Command::new("/usr/bin/timeout")
            .args(["--signal=KILL", "5"])
            .arg(&self.docker)
            .args(["--host", &self.endpoint, "--config"])
            .arg(self.root.join("config"))
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .output()
            .unwrap();
        assert!(out.stdout.len() <= 65536 && out.stderr.len() <= 65536);
        assert!(
            out.status.success(),
            "event oracle {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        out.stdout
    }
    pub(super) fn record(&self, f: &Fixture, name: &str, creates: usize, starts: usize) -> Value {
        let until = epoch();
        // Unfiltered history exposes the documented 256-event eviction limit.
        // Require the same positive anchor in every observation window.
        let raw = self.run(&[
            "system",
            "events",
            "--since",
            &self.since,
            "--until",
            &until,
            "--format",
            "{{json .}}",
        ]);
        let rows: Vec<Value> = std::str::from_utf8(&raw)
            .unwrap()
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        assert!(
            rows.len() < 256,
            "event history might have evicted a forbidden effect"
        );
        for action in ["create", "start"] {
            assert!(
                rows.iter().any(|r| r["Type"] == "container"
                    && r["Actor"]["ID"] == self.id
                    && r["Action"] == action),
                "missing positive event anchor {action}"
            );
        }
        let attempt = f.root.file_name().unwrap().to_str().unwrap();
        let selected: Vec<_> = rows
            .iter()
            .filter(|r| {
                r["Type"] == "container"
                    && r["Actor"]["Attributes"]["custody.test.attempt"] == attempt
            })
            .cloned()
            .collect();
        let count = |action: &str| selected.iter().filter(|r| r["Action"] == action).count();
        assert_eq!(count("create"), creates, "actual creates {selected:?}");
        assert_eq!(count("start"), starts, "actual init starts {selected:?}");
        fs::write(f.root.join(format!("{name}-events.jsonl")), &raw).unwrap();
        let report = json!({"since":self.since,"until":until,"positive_fence_id":self.id,"unfiltered_rows":rows.len(),
            "create":count("create"),"start":count("start"),"attach":count("attach"),"attempt":attempt,
            "selected_events":selected,"absence_or_daemon_quiescence_claim":false});
        retain(&f.root, &format!("{name}-event-observation.json"), &report);
        report
    }
    pub(super) fn close(&mut self) {
        assert_eq!(
            std::str::from_utf8(&self.run(&["rm", "--force", &self.id]))
                .unwrap()
                .trim(),
            self.id
        );
        assert!(
            self.run(&[
                "container",
                "ls",
                "--all",
                "--no-trunc",
                "--filter",
                &format!("id={}", self.id),
                "--format",
                "{{.ID}}"
            ])
            .iter()
            .all(u8::is_ascii_whitespace)
        );
        retain(
            &self.root,
            "fence-removal.json",
            &json!({"exact_id":self.id,"acknowledged":true}),
        );
        self.closed = true;
    }
}
impl Drop for Events {
    fn drop(&mut self) {
        if !self.closed && !self.id.is_empty() {
            let _ = Command::new("/usr/bin/timeout")
                .args(["--signal=KILL", "5"])
                .arg(&self.docker)
                .args(["--host", &self.endpoint, "--config"])
                .arg(self.root.join("config"))
                .args(["rm", "--force", &self.id])
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .output();
            eprintln!(
                "test_rescue event_fence={} not_keeper_release=true",
                self.id
            );
        }
    }
}
fn fault_fixture(case: &str, point: &str, action: &str) -> Fixture {
    Fixture::start_config(case, "hold", |_, c| {
        c["journal_fault"] = json!({"point":point,"action":action})
    })
}
fn gate(f: &Fixture) -> Value {
    wait_json(&f.root.join("fault-gate.json"), Duration::from_secs(12))
}
fn journal(f: &Fixture) -> Value {
    wait_json(
        &f.root.join("attempt-state/journal.json"),
        Duration::from_secs(1),
    )
}
fn refuse_live_reopen(f: &Fixture, label: &str) {
    let (owner, mut client) = UnixStream::pair().unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_custody-keeper-fixture"));
    cmd.arg("--config")
        .arg(f.root.join("config.json"))
        .args(["--control-fd", "3"])
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(File::create(f.root.join(format!("{label}-live-refusal.log"))).unwrap());
    inherited(&mut cmd, &owner);
    let mut child = cmd.spawn().unwrap();
    drop(owner);
    acknowledge_client(
        &mut client,
        f.root.file_name().unwrap().to_str().unwrap(),
        false,
        &f.root.join("config.json"),
    );
    let status = wait_child(&mut child, Duration::from_secs(3));
    drop(client);
    assert!(!status.success());
    assert!(
        fs::read_to_string(f.root.join(format!("{label}-live-refusal.log")))
            .unwrap()
            .contains("attempt_namespace_already_allocated_or_unavailable")
    );
}
fn assert_original(report: &Value, original: &Value) {
    for field in ["attempt", "nonce"] {
        assert_eq!(report[field], original[field]);
    }
    assert_eq!(report["original_preparation"], original["preparation"]);
    assert_eq!(
        report["original_workload_deadline"],
        original["workload"]["permit"]["deadline"]
    );
    assert_eq!(
        report["original_create_fingerprint"],
        original["create"]["fingerprint"]
    );
    assert_eq!(report["preparation_or_workload_renewed"], false);
    assert_eq!(report["terminal_journal_acknowledged"], true);
}
#[test]
fn c01_intent_ack_cutoff_and_original_record_refusals_precede_effects() {
    let mut events = Events::open("c01");
    let mut replaced = Fixture::start_config_with_controller_pause(
        "c01-held-prewrite-lock",
        "hold",
        Duration::from_millis(2100),
        |_, config| {
            config["journal_fault"] =
                json!({"point":"create_intent","action":"pause_before_replace"});
        },
    );
    let bootstrap = wait_json(
        &replaced.root.join("controller-only-bootstrap.json"),
        Duration::from_secs(1),
    );
    assert_eq!(bootstrap["keeper_spawned"], false);
    assert!(bootstrap["observed_pause_ms"].as_u64().unwrap() >= 2100);
    assert_eq!(gate(&replaced)["replacement_completed"], false);
    let lock = replaced.root.join("attempt-state/owner.lock");
    let saved = replaced.root.join("attempt-state/retained-original.lock");
    let inode = fs::metadata(&lock).unwrap().ino();
    fs::rename(&lock, &saved).unwrap();
    fs::write(&lock, []).unwrap();
    fs::set_permissions(&lock, fs::Permissions::from_mode(0o600)).unwrap();
    assert_ne!(fs::metadata(&lock).unwrap().ino(), inode);
    fs::write(replaced.root.join("fault-release"), b"release\n").unwrap();
    assert!(!wait_child(&mut replaced.keeper, Duration::from_secs(3)).success());
    assert!(
        fs::read_to_string(replaced.root.join("keeper-stderr.log"))
            .unwrap()
            .contains("original_lock_path_replaced")
    );
    assert!(
        journal(&replaced)["create"].is_null(),
        "no replacement ACK or Create after the original lock pathname changes"
    );
    fs::remove_file(&lock).unwrap();
    fs::rename(&saved, &lock).unwrap();
    assert_eq!(fs::metadata(&lock).unwrap().ino(), inode);
    assert_eq!(
        replaced.recover("original-lock-restored", false).finish()["docker_probes_started"],
        false
    );
    events.record(&replaced, "held-lock-refusal", 0, 0);
    replaced.settle_after_crash();
    let mut f = fault_fixture(
        "c01-spent-allocation",
        "before_first_record",
        "pause_before_replace",
    );
    assert_eq!(gate(&f)["replacement_completed"], false);
    assert!(!f.root.join("attempt-state/journal.json").exists());
    f.crash_keeper();
    refuse_live_reopen(&f, "spent");
    assert_eq!(
        f.recover("missing-record", false).finish()["lock_and_record_accepted"],
        false
    );
    assert!(!f.root.join("attempt-state/journal.json").exists());
    events.record(&f, "spent", 0, 0);
    f.settle_after_crash();
    for action in ["before_replace", "lose_ack_after_replace"] {
        let mut f = fault_fixture(&format!("c01-create-{action}"), "create_intent", action);
        assert_eq!(
            gate(&f)["replacement_completed"],
            action == "lose_ack_after_replace"
        );
        assert!(!wait_child(&mut f.keeper, Duration::from_secs(12)).success());
        let original = journal(&f);
        assert!(original["container_id"].is_null());
        assert_eq!(original["facts"]["create_cli_wait"], "not_started");
        assert_eq!(original["terminal"], true);
        assert!(
            fs::read_to_string(f.root.join("keeper-stderr.log"))
                .unwrap()
                .contains("journal_")
        );
        refuse_live_reopen(&f, "spent");
        let recovered = f.recover("retain-not-sent", false).finish();
        assert_original(&recovered, &original);
        assert_eq!(recovered["cleanup_debt"], false);
        assert_eq!(recovered["retained_release"], true);
        assert_eq!(recovered["docker_probes_started"], false);
        events.record(&f, "intent-refusal", 0, 0);
        f.settle_after_crash();
    }
    let mut f = Fixture::start_config("c01-expired-reservation-ack", "hold", |_, c| {
        c["preparation_profile"] = json!("held_ack_1s");
        c["journal_fault"] = json!({"point":"reservation","action":"hold_reservation_ack"});
    });
    let marker = gate(&f);
    assert_eq!(marker["replacement_completed"], true);
    assert!(!wait_child(&mut f.keeper, Duration::from_secs(3)).success());
    let original = journal(&f);
    assert_eq!(original["preparation"], marker["original_preparation"]);
    assert!(
        now()
            >= original["preparation"]["deadline"]["expires_ms"]
                .as_u64()
                .unwrap()
    );
    assert!(original["create"].is_null());
    let recovered = f.recover("expired-cleanup-only", false).finish();
    assert_original(&recovered, &original);
    assert_eq!(recovered["docker_probes_started"], false);
    assert_eq!(recovered["cleanup_debt"], true); // Original readonly probe settlement is not durable.
    events.record(&f, "expired", 0, 0);
    f.settle_after_crash();
    let mut f = fault_fixture(
        "c01-controller-loss-after-ack",
        "create_intent",
        "pause_after_ack",
    );
    assert_eq!(gate(&f)["replacement_completed"], true);
    f.controller.kill().unwrap();
    f.controller.wait().unwrap();
    assert!(!wait_child(&mut f.keeper, Duration::from_secs(3)).success());
    assert!(
        fs::read_to_string(f.root.join("keeper-stderr.log"))
            .unwrap()
            .contains("original_controller_lost")
    );
    events.record(&f, "controller-cutoff", 0, 0);
    f.settle_after_crash();
    for action in ["before_replace", "lose_ack_after_replace"] {
        let mut f = fault_fixture(&format!("c01-workload-{action}"), "workload_intent", action);
        let prepared = f.prepared();
        let permit = f.permit(&prepared, 5_000);
        f.send(&permit);
        assert_eq!(
            gate(&f)["replacement_completed"],
            action == "lose_ack_after_replace"
        );
        let report = f.finish(false);
        assert_eq!(report["start_frames_queued"], 0);
        assert_eq!(report["init_observation"]["launches"], 0);
        assert!(
            report["request_failure"]["message"]
                .as_str()
                .unwrap()
                .contains("journal_")
        );
        assert!(
            report["carrier_error"]
                .as_str()
                .unwrap()
                .contains("journal_")
        );
        assert_eq!(report["release"]["cleanup_debt"], false);
        events.record(&f, "workload-refusal", 1, 1);
    }
    let mut f = fault_fixture(
        "c01-input-ack-loss",
        "input_intent",
        "lose_ack_after_replace",
    );
    let prepared = f.prepared();
    let permit = f.permit(&prepared, 5_000);
    f.start_workload(&permit);
    f.send(
        &json!({"kind":"write","request_id":"never-forwarded","bytes_hex":"6e6f2d7265706c61790a"}),
    );
    assert_eq!(gate(&f)["replacement_completed"], true);
    let report = f.finish(false);
    assert_eq!(report["write_frames_queued"], 0);
    assert!(
        report["init_observation"]["writes"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        report["request_failure"]["message"]
            .as_str()
            .unwrap()
            .contains("journal_local_ack_lost")
    );
    assert_eq!(report["release"]["cleanup_debt"], false);
    let path = f.root.join("attempt-state/journal.json");
    let original = journal(&f);
    let bytes = fs::read(&path).unwrap();
    for fault in [
        "schema",
        "unknown-field",
        "truncated",
        "fingerprint",
        "nonce",
        "workload-clock",
        "launch-hash",
        "input-hash",
        "input-id",
        "duplicate-input",
        "binding",
        "create-spec",
    ] {
        let mut changed = original.clone();
        match fault {
            "schema" => changed["schema"] = json!("unknown-v2"),
            "unknown-field" => changed["unaccepted"] = json!(true),
            "truncated" => {}
            "fingerprint" => changed["config_fingerprint"] = json!("0".repeat(64)),
            "nonce" => changed["nonce"] = json!("bad"),
            "workload-clock" => {
                changed["workload"]["permit"]["deadline"]["boot_id"] = json!("another-boot")
            }
            "launch-hash" => changed["workload"]["launch_fingerprint"] = json!("0".repeat(64)),
            "input-hash" => changed["inputs"][0]["sha256"] = json!("invalid"),
            "input-id" => changed["inputs"][0]["request_id"] = json!(""),
            "duplicate-input" => {
                let duplicate = changed["inputs"][0].clone();
                changed["inputs"].as_array_mut().unwrap().push(duplicate);
            }
            "binding" => changed["validated_binding"]["container_id"] = json!("0".repeat(64)),
            "create-spec" => changed["create"]["spec"]["argv"] = json!(["unaccepted"]),
            _ => unreachable!(),
        }
        let raw = if fault == "truncated" {
            b"{\"schema\":".to_vec()
        } else {
            serde_json::to_vec(&changed).unwrap()
        };
        fs::write(&path, &raw).unwrap();
        let denied = f.recover(&format!("corrupt-{fault}"), false).finish();
        assert_eq!(denied["lock_and_record_accepted"], false);
        assert_eq!(fs::read(&path).unwrap(), raw);
        fs::write(&path, &bytes).unwrap();
    }
    let lock = f.root.join("attempt-state/owner.lock");
    let old = fs::metadata(&lock).unwrap();
    let saved = f.root.join("attempt-state/saved-original.lock");
    fs::rename(&lock, &saved).unwrap();
    assert_eq!(
        f.recover("missing-lock", false).finish()["lock_and_record_accepted"],
        false
    );
    assert!(
        !lock.exists(),
        "recovery must not create a replacement lock"
    );
    fs::write(&lock, []).unwrap();
    fs::set_permissions(&lock, fs::Permissions::from_mode(0o600)).unwrap();
    assert_ne!(fs::metadata(&lock).unwrap().ino(), old.ino());
    assert_eq!(
        f.recover("replaced-lock", false).finish()["lock_and_record_accepted"],
        false
    );
    fs::remove_file(&lock).unwrap();
    fs::rename(&saved, &lock).unwrap();
    assert_eq!(fs::metadata(&lock).unwrap().ino(), old.ino());
    let recovered = f.recover("valid-retained-release", false).finish();
    assert_original(&recovered, &original);
    assert_eq!(recovered["cleanup_debt"], false);
    assert_eq!(recovered["retained_release"], true);
    events.record(&f, "all-corrupt-and-lock-refusals", 1, 1);
    events.close();
}
#[test]
fn c04_real_crash_windows_have_one_cleanup_owner_and_no_fresh_authority() {
    let mut events = Events::open("c04");
    for (case, point, action, creates, starts) in [
        (
            "c04-after-create-intent",
            "create_intent",
            "pause_after_ack",
            0,
            0,
        ),
        (
            "c04-created-before-id",
            "created",
            "pause_before_replace",
            1,
            0,
        ),
        (
            "c04-after-init-intent",
            "init_start_intent",
            "pause_after_ack",
            1,
            0,
        ),
        (
            "c04-birth-before-receipt",
            "workload_observed",
            "pause_before_replace",
            1,
            1,
        ),
    ] {
        let mut f = fault_fixture(case, point, action);
        let mut attach = None;
        if point == "workload_observed" {
            let prepared = f.prepared();
            let witness = Witness::open(prepared["attach_cli_pid"].as_u64().unwrap() as u32);
            assert_eq!(proc_stat(witness.pid).1, f.keeper.id());
            retain(
                &f.root,
                "original-attach-before-crash.json",
                &witness.record(),
            );
            attach = Some(witness);
            let permit = f.permit(&prepared, 5_000);
            f.send(&permit);
        }
        let marker = gate(&f);
        assert_eq!(marker["replacement_completed"], action == "pause_after_ack");
        let original = journal(&f);
        retain(&f.root, "independent-durable-before-crash.json", &original);
        if creates == 1 {
            let id = marker["proposed_record_not_acknowledgement"]["container_id"]
                .as_str()
                .unwrap()
                .to_owned();
            let inspected: Value =
                serde_json::from_slice(&f.docker(&["container", "inspect", &id])).unwrap();
            assert_eq!(inspected[0]["Id"], id);
            assert_eq!(
                inspected[0]["Config"]["Labels"]["custody.test.nonce"],
                original["nonce"]
            );
            assert_eq!(
                inspected[0]["Image"],
                original["create"]["spec"]["image_id"]
            );
            assert_eq!(inspected[0]["State"]["Running"], starts == 1);
            f.id = Some(id.clone());
            retain(
                &f.root,
                "independent-resource-before-crash.json",
                &inspected,
            );
            if point == "created" {
                assert!(original["container_id"].is_null());
            }
            if starts == 1 {
                assert!(original["observations"]["first_workload_observation"].is_null());
                let obs = &marker["proposed_record_not_acknowledgement"]["observations"]["first_workload_observation"];
                assert_eq!(obs["launches"], 1);
                let pid = obs["child_pid"].as_u64().unwrap();
                let stat = f.docker(&["exec", &id, "/bin/cat", &format!("/proc/{pid}/stat")]);
                let text = std::str::from_utf8(&stat).unwrap();
                let fields: Vec<_> = text
                    .rsplit_once(") ")
                    .unwrap()
                    .1
                    .split_whitespace()
                    .collect();
                assert_eq!(
                    fields[1].parse::<u64>().unwrap(),
                    obs["init_pid"].as_u64().unwrap()
                );
                assert_ne!(fields[0], "Z");
                fs::write(f.root.join("independent-live-workload-stat.txt"), stat).unwrap();
                let top = f.docker(&["top", &id, "-eo", "pid,ppid,comm,args"]);
                assert_eq!(
                    std::str::from_utf8(&top)
                        .unwrap()
                        .lines()
                        .filter(|line| line.contains("--fixture-child"))
                        .count(),
                    1
                );
                fs::write(f.root.join("independent-live-workload-top.txt"), top).unwrap();
            }
        }
        let before = events.record(&f, "before-crash", creates, starts);
        let original_expiry = if starts == 1 {
            original["workload"]["permit"]["deadline"]["expires_ms"]
                .as_u64()
                .unwrap()
        } else {
            original["preparation"]["deadline"]["expires_ms"]
                .as_u64()
                .unwrap()
        };
        assert!(
            now() < original_expiry,
            "the named crash window expired during independent readback"
        );
        assert_eq!(
            journal(&f),
            original,
            "the held window must still precede the next durable record"
        );
        f.crash_keeper();
        assert!(
            wait_json(
                &f.root.join("actual-keeper-crash.json"),
                Duration::from_secs(1)
            )["signal_requested_ms"]
                .as_u64()
                .unwrap()
                < original_expiry
        );
        if let Some(attach) = attach {
            attach.wait_exit(Duration::from_secs(3));
            retain(
                &f.root,
                "original-attach-exit-observed.json",
                &json!({"pid":attach.pid,"birth":attach.birth,
                "pidfd_exit_readable":true,"recovered_original_wait":false}),
            );
        }
        if point == "create_intent" {
            let expiry = original["preparation"]["deadline"]["expires_ms"]
                .as_u64()
                .unwrap();
            while now() <= expiry {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        let mut winner = f.recover("winner", true);
        assert_eq!(
            wait_json(&winner.root.join("lock-held.json"), Duration::from_secs(3))["pid"],
            winner.child.id()
        );
        let loser = f.recover("loser", false).finish();
        assert_eq!(loser["lock_and_record_accepted"], false);
        assert!(
            loser["error"]
                .as_str()
                .unwrap()
                .contains("attempt_lock_refused")
        );
        if point == "init_start_intent" {
            fs::create_dir(winner.root.join("identity-reader.json")).unwrap();
        }
        fs::write(winner.root.join("release"), b"release\n").unwrap();
        let recovered = winner.finish();
        assert_original(&recovered, &original);
        assert_eq!(recovered["cleanup_debt"], true);
        assert_eq!(recovered["retained_release"], false);
        assert!(!recovered["debt_reasons"].as_array().unwrap().is_empty());
        assert_eq!(recovered["exact_removal_acknowledged"], creates == 1);
        if point == "init_start_intent" {
            assert!(winner.root.join("identity-reader.json").is_dir());
            assert!(
                recovered["debt_reasons"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("evidence_write_failed"))
            );
            assert!(
                recovered["diagnostic_errors"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|value| value
                        .as_str()
                        .unwrap()
                        .starts_with("identity_reader_receipt:"))
            );
            assert_eq!(recovered["removal_executed_this_recovery"], true);
        }
        if creates == 0 {
            assert_eq!(recovered["empty_discovery_observed"], true);
            assert!(
                recovered["debt_reasons"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("original_create_outcome_unknown"))
            );
        }
        if point == "created" {
            assert_eq!(recovered["original_facts"]["create_cli_wait"], "unknown");
            assert!(recovered["discovered_full_id"].is_string());
        }
        if starts == 1 {
            assert_eq!(recovered["original_cli_wait"], "unknown");
            assert_eq!(recovered["original_init_settlement"], "unknown");
        }
        let repeated = f.recover("retained-cleanup", false).finish();
        assert_original(&repeated, &original);
        assert_eq!(repeated["cleanup_debt"], true);
        if creates == 1 {
            assert_eq!(repeated["retained_removal"], true);
            assert_eq!(repeated["docker_probes_started"], false);
        }
        refuse_live_reopen(&f, "spent-after-recovery");
        let after = events.record(&f, "after-both-recoverers", creates, starts);
        assert_eq!(
            after["attach"], before["attach"],
            "recovery must not reattach original carrier"
        );
        f.settle_after_crash();
    }
    events.close();
}
