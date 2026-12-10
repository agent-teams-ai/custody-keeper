//! Actual Docker denial, read-only mount and unrelated-resource controls.
//! Literal physical observations; no owner DTOs or simulated daemon results.
use super::*;
use sha2::{Digest, Sha256};
use std::os::unix::fs::MetadataExt;

fn file_identity(path: &Path) -> Value {
    let before = fs::metadata(path).unwrap();
    assert!(before.is_file() && before.len() <= 128 * 1024 * 1024);
    let mut file = File::open(path).unwrap();
    let mut hash = Sha256::new();
    let mut bytes = 0_u64;
    let mut chunk = [0_u8; 65_536];
    loop {
        let count = file.read(&mut chunk).unwrap();
        if count == 0 {
            break;
        }
        bytes += count as u64;
        assert!(bytes <= 128 * 1024 * 1024);
        hash.update(&chunk[..count]);
    }
    let after = file.metadata().unwrap();
    assert_eq!(
        (before.dev(), before.ino(), before.len()),
        (after.dev(), after.ino(), bytes)
    );
    let sha256: String = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    json!({"device":after.dev(),"inode":after.ino(),"bytes":bytes,
        "uid":after.uid(),"mode":after.mode() & 0o7777,"sha256":sha256})
}

struct RestoreExecutableMode {
    original: File,
    permissions: fs::Permissions,
    restored: bool,
}
impl RestoreExecutableMode {
    fn deny(path: &Path) -> Self {
        let original = File::open(path).unwrap();
        let permissions = original.metadata().unwrap().permissions();
        assert_ne!(permissions.mode() & 0o111, 0);
        let guard = Self {
            original,
            permissions,
            restored: false,
        };
        guard
            .original
            .set_permissions(fs::Permissions::from_mode(0o600))
            .unwrap();
        guard
    }
    fn restore(&mut self) {
        self.original
            .set_permissions(self.permissions.clone())
            .unwrap();
        self.restored = true;
    }
}
impl Drop for RestoreExecutableMode {
    fn drop(&mut self) {
        if !self.restored {
            // Restore only the retained original test-copy inode, including on
            // assertion failure. The installed Docker CLI is never changed.
            let _ = self.original.set_permissions(self.permissions.clone());
        }
    }
}

fn original_journal(fixture: &Fixture) -> Value {
    wait_json(
        &fixture.root.join("attempt-state/journal.json"),
        Duration::from_secs(1),
    )
}

fn assert_recovery_identity(report: &Value, original: &Value) {
    assert_eq!(report["lock_and_record_accepted"], true);
    assert_eq!(report["attempt"], original["attempt"]);
    assert_eq!(report["nonce"], original["nonce"]);
    assert_eq!(report["original_full_id"], original["container_id"]);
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
    for field in [
        "create_commands",
        "init_start_commands",
        "workload_start_frames",
        "input_frames",
    ] {
        assert_eq!(
            report[field], 0,
            "cleanup-only recovery must not dispatch {field}"
        );
    }
    assert_eq!(report["daemon_generation_qualified"], false);
    assert_eq!(report["terminal_journal_acknowledged"], true);
}

const UNRELATED_TEMP_NAME: &str = ".journal.json.not-owned.tmp";
const UNRELATED_TEMP_BYTES: &[u8] = b"unrelated fixture file; retain these bytes\n";

fn unrelated_temp(fixture: &Fixture) -> Value {
    let path = fixture.root.join("attempt-state").join(UNRELATED_TEMP_NAME);
    let mut file = File::options()
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    file.set_permissions(fs::Permissions::from_mode(0o600))
        .unwrap();
    file.write_all(UNRELATED_TEMP_BYTES).unwrap();
    file_identity(&path)
}

fn retained_state(fixture: &Fixture, original: &Value, unrelated_before: &Value) -> Value {
    let state = fixture.root.join("attempt-state");
    let mut names: Vec<_> = fs::read_dir(&state)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            assert!(fs::symlink_metadata(entry.path()).unwrap().is_file());
            entry.file_name().into_string().unwrap()
        })
        .collect();
    names.sort();
    assert_eq!(names, [UNRELATED_TEMP_NAME, "journal.json", "owner.lock"]);
    let unrelated_path = state.join(UNRELATED_TEMP_NAME);
    assert_eq!(fs::read(&unrelated_path).unwrap(), UNRELATED_TEMP_BYTES);
    assert_eq!(file_identity(&unrelated_path), *unrelated_before);
    let record = original_journal(fixture);
    assert_eq!(record["terminal"], true);
    assert_eq!(record["cutoff"], true);
    for field in [
        "attempt",
        "purpose",
        "nonce",
        "config",
        "config_fingerprint",
        "lock",
        "preparation",
        "create",
        "container_id",
        "validated_binding",
        "init_start_intent",
        "workload",
        "inputs",
    ] {
        assert_eq!(
            record[field], original[field],
            "original journal fact changed: {field}"
        );
    }
    let lock = fs::metadata(state.join("owner.lock")).unwrap();
    assert_eq!(record["lock"]["device"], lock.dev());
    assert_eq!(record["lock"]["inode"], lock.ino());
    json!({"entries":names,"terminal":record["terminal"],"cutoff":record["cutoff"],
        "lock":record["lock"],"sequence":record["sequence"],"original_full_id":record["container_id"],
        "unrelated_temp_before":unrelated_before,"unrelated_temp_unchanged":true})
}

fn inspect(fixture: &Fixture, id: &str) -> Value {
    let values: Value =
        serde_json::from_slice(&fixture.docker(&["container", "inspect", id])).unwrap();
    assert_eq!(values.as_array().unwrap().len(), 1);
    assert_eq!(values[0]["Id"], id);
    values[0].clone()
}

fn assert_absent(fixture: &Fixture, id: &str) {
    assert!(
        fixture
            .docker(&[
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

fn save(fixture: &Fixture, name: &str, value: &Value) {
    fs::write(
        fixture.root.join(name),
        serde_json::to_vec_pretty(value).unwrap(),
    )
    .unwrap();
}

#[test]
fn c05_actual_cli_eacces_retains_original_debt_then_restored_cli_cleans_same_id() {
    let mut fixture = Fixture::start_config("docker-eacces-recovery", "hold", |root, config| {
        let source = fs::canonicalize(std::env::var_os("NATIVE_KEEPER_DOCKER").unwrap()).unwrap();
        let copy = root.join("selected-docker");
        let original = file_identity(&source);
        fs::copy(&source, &copy).unwrap();
        let copied = file_identity(&copy);
        assert_eq!(original["sha256"], copied["sha256"]);
        assert_eq!(original["bytes"], copied["bytes"]);
        assert_eq!(copied["uid"], unsafe { libc::geteuid() });
        fs::write(
            root.join("selected-docker-original.json"),
            serde_json::to_vec_pretty(&json!({
            "source":source,"source_identity":original,"copy":copy,"copy_identity":copied}))
            .unwrap(),
        )
        .unwrap();
        config["docker"] = json!(copy);
    });
    let prepared = fixture.prepared();
    let id = fixture.id.clone().unwrap();
    let permit = fixture.permit(&prepared, 4_000);
    fixture.start_workload(&permit);
    let original = original_journal(&fixture);
    assert_eq!(original["container_id"], id);
    assert_eq!(original["workload"]["permit"], permit["permit"]);
    let unrelated_temp_before = unrelated_temp(&fixture);
    let selected = fixture.root.join("selected-docker");
    let before = file_identity(&selected);
    let attach = Witness::open(prepared["attach_cli_pid"].as_u64().unwrap() as u32);
    let attach_before = attach.record();
    assert_eq!(attach_before["ppid"], fixture.keeper.id());
    attach.signal(0);
    fixture.crash_keeper();
    attach.wait_exit(Duration::from_secs(3));
    let attach_exit = json!({"original":attach_before,
        "exit_observed_through_retained_pidfd":true,"exit_observed_ms":now(),
        "original_cli_wait":"unknown","original_cli_status_known":false});
    save(
        &fixture,
        "original-cli-exit-after-keeper-crash.json",
        &attach_exit,
    );

    let mut permissions = RestoreExecutableMode::deny(&selected);
    let denied = file_identity(&selected);
    assert_eq!(denied["device"], before["device"]);
    assert_eq!(denied["inode"], before["inode"]);
    assert_eq!(denied["sha256"], before["sha256"]);
    assert_eq!(denied["mode"].as_u64().unwrap() & 0o111, 0);
    let error = Command::new(&selected)
        .arg("--version")
        .env_clear()
        .output()
        .unwrap_err();
    assert_eq!(error.raw_os_error(), Some(libc::EACCES));
    let inaccessible = fixture.recover("exec-denied", false).finish();
    assert_recovery_identity(&inaccessible, &original);
    assert_eq!(inaccessible["cleanup_debt"], true);
    assert_eq!(inaccessible["retained_release"], false);
    assert_eq!(inaccessible["error_kind"], "PermissionDenied");
    assert!(
        inaccessible["error"]
            .as_str()
            .unwrap()
            .contains("os error 13")
    );
    assert_eq!(inaccessible["matching_immutable_projection"], false);
    assert_eq!(inaccessible["retained_validated_binding"], true);
    assert_eq!(inaccessible["exact_removal_acknowledged"], false);
    assert_eq!(inaccessible["removal_executed_this_recovery"], false);
    assert_eq!(inaccessible["retained_removal"], false);
    assert_eq!(inaccessible["original_cli_wait"], "unknown");
    assert_eq!(inaccessible["original_init_settlement"], "unknown");
    assert!(!inaccessible["debt_reasons"].as_array().unwrap().is_empty());
    // This observer keeps the independently selected installed CLI. It can
    // still see the exact original while the keeper's private copy is denied.
    let still_present = inspect(&fixture, &id);
    assert_eq!(
        still_present["Image"],
        original["create"]["spec"]["image_id"]
    );
    save(
        &fixture,
        "independent-during-cli-denial.json",
        &still_present,
    );

    permissions.restore();
    let restored_identity = file_identity(&selected);
    assert_eq!(
        restored_identity, before,
        "restore mode on the same exact bytes and inode"
    );
    let restored = fixture.recover("exec-restored", false).finish();
    assert_recovery_identity(&restored, &original);
    assert_eq!(restored["matching_immutable_projection"], true);
    assert_eq!(restored["exact_removal_acknowledged"], true);
    assert_eq!(restored["removal_executed_this_recovery"], true);
    assert_eq!(restored["retained_removal"], false);
    assert_eq!(restored["original_cli_wait"], "unknown");
    assert_eq!(restored["original_init_settlement"], "unknown");
    assert_eq!(restored["retained_release"], false);
    assert_eq!(
        restored["cleanup_debt"], true,
        "removal cannot reconstruct the keeper's lost wait/init receipt"
    );
    assert!(!restored["debt_reasons"].as_array().unwrap().is_empty());
    assert_absent(&fixture, &id);
    let retained = retained_state(&fixture, &original, &unrelated_temp_before);
    assert_eq!(
        original_journal(&fixture)["observations"]["recoveries"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    fixture.settle_after_crash();
    let observation = json!({"case":"c05","original_full_id":id,"actual_errno":libc::EACCES,
        "copy_before":before,"copy_denied":denied,"copy_restored":restored_identity,
        "denied_recovery":inaccessible,"restored_recovery":restored,"retained_state":retained,
        "original_cli_exit":attach_exit,"independent_original_absence":true});
    save(&fixture, "isolation-observation.json", &observation);
    println!("host_keeper_isolation {observation}");
}

// Only the additional witnesses belong to these guards. Ordinary setup and
// observation still use the parent's exact Docker fixture helpers.
struct WitnessContainers {
    docker: String,
    endpoint: String,
    root: PathBuf,
    ids: Vec<String>,
}
impl WitnessContainers {
    fn new(fixture: &Fixture) -> Self {
        Self {
            docker: fixture.docker.clone(),
            endpoint: fixture.endpoint.clone(),
            root: fixture.root.clone(),
            ids: Vec::new(),
        }
    }
    fn created(&mut self, bytes: Vec<u8>) -> String {
        let id = String::from_utf8(bytes).unwrap().trim().to_owned();
        assert!(
            id.len() == 64
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        );
        self.ids.push(id.clone());
        id
    }
    fn retire(&mut self, fixture: &Fixture) -> Value {
        let mut observations = Vec::new();
        for id in self.ids.clone() {
            let output = fixture.docker_result(&["rm", "--force", &id]);
            observations.push(
                json!({"id":id,"success":output.status.success(),"status":output.status.code(),
                "stderr":String::from_utf8_lossy(&output.stderr)}),
            );
            if output.status.success() {
                assert_absent(fixture, &id);
                // Keep each original ID in the guard until both positive
                // removal and independent absence have been observed. A failed
                // command or assertion must leave it available to Drop.
                self.ids.retain(|owned| owned != &id);
            }
        }
        let value = json!({"harness_cleanup_only":true,"containers":observations});
        save(fixture, "isolation-witness-cleanup.json", &value);
        assert!(
            observations.iter().all(|value| value["success"] == true),
            "{value}"
        );
        value
    }
}
impl Drop for WitnessContainers {
    fn drop(&mut self) {
        if self.ids.is_empty() {
            return;
        }
        let mut records = Vec::new();
        for id in self.ids.drain(..) {
            let output = Command::new("/usr/bin/timeout")
                .args(["--signal=KILL", "5"])
                .arg(&self.docker)
                .args(["--host", &self.endpoint, "--config"])
                .arg(self.root.join("docker-config"))
                .args(["rm", "--force", &id])
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .output();
            records.push(json!({"id":id,"command_success":output.as_ref().is_ok_and(|value|value.status.success())}));
        }
        let _ = fs::write(
            self.root.join("isolation-witness-rescue.json"),
            serde_json::to_vec_pretty(&json!({
            "not_keeper_release":true,"containers":records}))
            .unwrap(),
        );
        eprintln!("test_rescue isolation witnesses only; original assertion remains failed");
    }
}

struct HostWitness {
    child: Child,
    original: Witness,
}
impl HostWitness {
    fn new() -> Self {
        let child = Command::new("/usr/bin/sleep")
            .arg("120")
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap();
        let original = Witness::open(child.id());
        Self { child, original }
    }
    fn alive(&mut self) -> Value {
        assert!(self.child.try_wait().unwrap().is_none());
        self.original.signal(0);
        self.original.record()
    }
    fn retire(&mut self) -> Value {
        self.original.signal(libc::SIGKILL);
        let status = wait_child(&mut self.child, Duration::from_secs(3));
        assert_eq!(status.signal(), Some(libc::SIGKILL));
        json!({"pid":self.child.id(),"original_wait":true,"signal":status.signal(),"harness_cleanup_only":true})
    }
}
impl Drop for HostWitness {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_some() {
            return;
        }
        unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                self.original.fd.as_raw_fd(),
                libc::SIGKILL,
                std::ptr::null::<libc::siginfo_t>(),
                0,
            );
        }
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if self.child.try_wait().ok().flatten().is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        eprintln!(
            "test_rescue unrelated original process join unresolved pid={}",
            self.child.id()
        );
    }
}

fn witness_projection(value: &Value) -> Value {
    json!({"Id":value["Id"],"Image":value["Image"],"Created":value["Created"],"Name":value["Name"],
        "Config":value["Config"],"HostConfig":value["HostConfig"],"Mounts":value["Mounts"],
        "Running":value["State"]["Running"],"Pid":value["State"]["Pid"],
        "StartedAt":value["State"]["StartedAt"],"RestartCount":value["RestartCount"]})
}

#[test]
fn c06_read_only_source_and_unrelated_witnesses_survive_exact_release_and_same_name_recovery() {
    let mut fixture =
        Fixture::start_config("read-only-source-isolation", "echo", |root, config| {
            let path = root.join("source-sentinel");
            fs::write(&path, b"custody-source-sentinel\n").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o666)).unwrap();
            config["read_only_source"] = json!(true);
        });
    let prepared = fixture.prepared();
    let original_id = fixture.id.clone().unwrap();
    // Accept the single original deadline before the bounded inspection and
    // witness setup. The init's two-second preparation window is not renewed.
    let permit = fixture.permit(&prepared, 5_000);
    fixture.start_workload(&permit);
    let original = original_journal(&fixture);
    assert_eq!(original["container_id"], original_id);
    assert_eq!(original["workload"]["permit"], permit["permit"]);
    let unrelated_temp_before = unrelated_temp(&fixture);
    let sentinel = fixture.root.join("source-sentinel");
    let source_before = file_identity(&sentinel);
    let source_bytes = fs::read(&sentinel).unwrap();
    assert_eq!(source_before["mode"], 0o666);
    let mounted = inspect(&fixture, &original_id);
    let mounts: Vec<_> = mounted["Mounts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|mount| mount["Destination"] == "/fixture/source-sentinel")
        .collect();
    assert_eq!(mounts.len(), 1);
    assert_eq!(mounts[0]["Type"], "bind");
    assert_eq!(
        mounts[0]["Source"],
        fs::canonicalize(&sentinel).unwrap().to_str().unwrap()
    );
    assert_eq!(mounts[0]["RW"], false);
    // Separate TEST probe inside the disposable running container. It is not
    // an init workload launch or a fabricated native owner result.
    let write = fixture.docker_result(&[
        "exec",
        "--user",
        "65532:65532",
        &original_id,
        "/bin/sh",
        "-c",
        "printf changed > /fixture/source-sentinel",
    ]);
    assert!(!write.status.success());
    assert!(String::from_utf8_lossy(&write.stderr).contains("Read-only file system"));
    assert_eq!(fs::read(&sentinel).unwrap(), source_bytes);
    assert_eq!(file_identity(&sentinel), source_before);
    save(&fixture, "independent-read-only-mount.json", &mounted);
    save(
        &fixture,
        "actual-read-only-write.json",
        &json!({"status":write.status.code(),
        "stdout":String::from_utf8_lossy(&write.stdout),"stderr":String::from_utf8_lossy(&write.stderr),
        "source_mode":0o666,"source_unchanged":true}),
    );

    let image = prepared["binding"]["image_id"].as_str().unwrap().to_owned();
    let mut containers = WitnessContainers::new(&fixture);
    let unrelated_id = containers.created(fixture.docker(&[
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
        "--entrypoint",
        "/usr/bin/sleep",
        &image,
        "120",
    ]));
    fixture.docker(&["start", &unrelated_id]);
    let unrelated_before = inspect(&fixture, &unrelated_id);
    assert_eq!(unrelated_before["State"]["Running"], true);
    let mut process = HostWitness::new();
    let process_before = process.alive();
    assert!(
        now() < permit["permit"]["deadline"]["expires_ms"].as_u64().unwrap(),
        "isolation witnesses must exist before the original workload deadline"
    );
    fixture.send(&json!({"kind":"stop"}));
    let released = fixture.finish(true);
    assert_eq!(released["release"]["cleanup_debt"], false);
    assert_eq!(released["terminal_journal_acknowledged"], true);
    assert_absent(&fixture, &original_id);
    let live_record = original_journal(&fixture);

    // Deliberately reuse the old name and all three custody labels on a
    // different, independently owned full ID and a mismatching entrypoint.
    let name = original["create"]["spec"]["name"].as_str().unwrap();
    let labels = [
        format!(
            "custody.test.attempt={}",
            original["attempt"].as_str().unwrap()
        ),
        format!("custody.test.nonce={}", original["nonce"].as_str().unwrap()),
        format!(
            "custody.test.create={}",
            original["create"]["fingerprint"].as_str().unwrap()
        ),
    ];
    let replacement_id = containers.created(fixture.docker(&[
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
        &labels[0],
        "--label",
        &labels[1],
        "--label",
        &labels[2],
        "--entrypoint",
        "/usr/bin/sleep",
        &image,
        "120",
    ]));
    assert_ne!(replacement_id, original_id);
    fixture.docker(&["start", &replacement_id]);
    let replacement_before = inspect(&fixture, &replacement_id);
    assert_eq!(replacement_before["Name"], format!("/{name}"));
    assert_eq!(replacement_before["State"]["Running"], true);
    for (key, expected) in [
        ("custody.test.attempt", &original["attempt"]),
        ("custody.test.nonce", &original["nonce"]),
        ("custody.test.create", &original["create"]["fingerprint"]),
    ] {
        assert_eq!(replacement_before["Config"]["Labels"][key], *expected);
    }
    assert_ne!(
        replacement_before["Config"]["Entrypoint"],
        json!(["/fixture/tini"])
    );
    let recovery = fixture.recover("same-name-replacement", false).finish();
    assert_recovery_identity(&recovery, &original);
    assert_eq!(recovery["retained_release"], true);
    assert_eq!(recovery["retained_validated_binding"], true);
    assert_eq!(recovery["retained_removal"], true);
    assert_eq!(recovery["matching_immutable_projection"], false);
    assert_eq!(recovery["docker_probes_started"], false);
    assert_eq!(recovery["removal_executed_this_recovery"], false);
    assert_eq!(recovery["cleanup_debt"], false);
    assert_eq!(recovery["original_cli_wait"], "retained_join");
    assert_eq!(recovery["original_init_settlement"], "retained_settlement");
    assert!(recovery["debt_reasons"].as_array().unwrap().is_empty());
    let replacement_after = inspect(&fixture, &replacement_id);
    let unrelated_after = inspect(&fixture, &unrelated_id);
    let process_after = process.alive();
    assert_eq!(
        witness_projection(&replacement_after),
        witness_projection(&replacement_before)
    );
    assert_eq!(
        witness_projection(&unrelated_after),
        witness_projection(&unrelated_before)
    );
    assert_eq!(process_after, process_before);
    assert_eq!(fs::read(&sentinel).unwrap(), source_bytes);
    assert_eq!(file_identity(&sentinel), source_before);
    assert_absent(&fixture, &original_id);
    let retained = retained_state(&fixture, &original, &unrelated_temp_before);
    let after_record = original_journal(&fixture);
    assert_eq!(
        after_record["observations"]["live"],
        live_record["observations"]["live"]
    );
    assert_eq!(
        after_record["observations"]["recoveries"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    for (name, value) in [
        ("unrelated-container-before.json", &unrelated_before),
        ("unrelated-container-after.json", &unrelated_after),
        ("same-name-container-before.json", &replacement_before),
        ("same-name-container-after.json", &replacement_after),
    ] {
        save(&fixture, name, value);
    }
    let container_cleanup = containers.retire(&fixture);
    let process_cleanup = process.retire();
    let observation = json!({"case":"c06","original_full_id":original_id,"replacement_full_id":replacement_id,
        "unrelated_full_id":unrelated_id,"source_before":source_before,"source_unchanged":true,
        "actual_read_only_write_status":write.status.code(),"unrelated_process_before":process_before,
        "unrelated_process_after":process_after,"recovery":recovery,"retained_state":retained,
        "harness_container_cleanup":container_cleanup,"harness_process_cleanup":process_cleanup});
    save(&fixture, "isolation-observation.json", &observation);
    println!("host_keeper_isolation {observation}");
}
