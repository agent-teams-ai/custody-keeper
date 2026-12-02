//! Independent literal-wire pre-acquisition controls for the actual keeper.
//! No Docker target is supplied here; the separate hosted consumer owns its
//! real Docker evidence. These processes prove the native handshake boundary.
#![cfg(target_os = "linux")]
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Fixture {
    root: PathBuf,
    attempt: String,
    child: Child,
    socket: UnixStream,
    fifo_config: bool,
}

impl Fixture {
    fn open(name: &str, recovery: bool) -> Self {
        Self::open_with(name, recovery, false)
    }
    fn open_with(name: &str, recovery: bool, fifo_config: bool) -> Self {
        let root = PathBuf::from(
            std::env::var_os("CUSTODY_CLIENT_PROTOCOL_EVIDENCE")
                .expect("explicit owned handshake evidence root"),
        )
        .join(name);
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let mut config = json!({"docker":"/usr/bin/false","curl":"/usr/bin/false",
            "endpoint":format!("unix://{}",root.join("absent-docker.sock").display()),
            "image":format!("sha256:{}","a".repeat(64)),
            "evidence":root,"attempt":name,"mode":"hold"});
        if recovery {
            config["recovery"] = json!("original");
        }
        let config_path = root.join("config.json");
        fs::write(&config_path, serde_json::to_vec(&config).unwrap()).unwrap();
        if fifo_config {
            fs::remove_file(&config_path).unwrap();
            let path = std::ffi::CString::new(config_path.as_os_str().as_bytes()).unwrap();
            assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
        }
        let (owner, socket) = UnixStream::pair().unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_custody-keeper-fixture"));
        command
            .arg("--config")
            .arg(config_path)
            .args(["--control-fd", "3"])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(File::create(root.join("stderr.log")).unwrap());
        let raw = owner.as_raw_fd();
        unsafe {
            command.pre_exec(move || {
                if libc::dup2(raw, 3) < 0 || libc::fcntl(3, libc::F_SETFD, 0) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn().unwrap();
        drop(owner);
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        socket
            .set_write_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        Self {
            root,
            attempt: name.into(),
            child,
            socket,
            fifo_config,
        }
    }

    fn hello(&self, recovery: bool) -> Value {
        json!({"kind":"keeper_client_hello","schema":"custody-keeper-client-fixture",
            "versions":[1],"selection":"development-fixture",
            "profile":"closed-native-keeper-test-v2","attempt":self.attempt,
            "purpose":"synthetic-workload",
            "mode":if recovery { "cleanup_only_recovery" } else { "create_new" },
            "configuration_sha256":Sha256::digest(fs::read(self.root.join("config.json")).unwrap()).iter().map(|byte| format!("{byte:02x}")).collect::<String>()})
    }

    fn send(&mut self, value: &Value) {
        let mut bytes = serde_json::to_vec(value).unwrap();
        bytes.push(b'\n');
        self.socket.write_all(&bytes).unwrap();
    }

    fn ack(&mut self) -> Value {
        let mut bytes = Vec::new();
        loop {
            let mut byte = [0];
            self.socket.read_exact(&mut byte).unwrap();
            bytes.push(byte[0]);
            assert!(bytes.len() <= 4096);
            if byte[0] == b'\n' {
                break;
            }
        }
        let value: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["kind"], "keeper_client_hello_ack");
        assert_eq!(value["protocol_version"], 1);
        assert_eq!(value["attempt"], self.attempt);
        value
    }

    fn finish(&mut self, allocated: bool) -> Value {
        let start = Instant::now();
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            assert!(
                start.elapsed() < Duration::from_secs(4),
                "original keeper did not settle"
            );
            std::thread::sleep(Duration::from_millis(2));
        };
        assert_eq!(status.code(), Some(2));
        assert_eq!(self.root.join("attempt-state").exists(), allocated);
        assert!(!self.root.join("docker-config").exists());
        assert!(!self.root.join("created.json").exists());
        let error = fs::read_to_string(self.root.join("stderr.log")).unwrap();
        let value = json!({"case":self.attempt,"original_pid":self.child.id(),
            "original_wait_code":status.code(),"namespace_allocated":allocated,
            "no_docker_target_supplied":true,"stderr":error});
        fs::write(
            self.root.join("protocol-result.json"),
            serde_json::to_vec_pretty(&value).unwrap(),
        )
        .unwrap();
        println!("client_protocol_case {} {value}", self.attempt);
        value
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
            eprintln!(
                "test_rescue client_protocol={} not_native_release=true",
                self.attempt
            );
        }
        if self.fifo_config {
            let path = self.root.join("config.json");
            if fs::symlink_metadata(&path).is_ok_and(|value| value.file_type().is_fifo()) {
                let _ = fs::remove_file(path);
            }
        }
    }
}

#[test]
fn n01_literal_identity_and_version_refusals_precede_allocation() {
    let changes = [
        ("version", "versions", json!([2])),
        ("duplicates", "versions", json!([1, 1])),
        ("attempt", "attempt", json!("another-attempt")),
        ("purpose", "purpose", json!("another-purpose")),
        ("profile", "profile", json!("another-profile")),
        ("production", "selection", json!("production")),
        ("schema", "schema", json!("another-schema")),
        ("mode", "mode", json!("cleanup_only_recovery")),
        ("unknown", "unknown_field", json!(true)),
        (
            "configuration",
            "configuration_sha256",
            json!("0".repeat(64)),
        ),
    ];
    for (name, field, value) in changes {
        let mut fixture = Fixture::open(&format!("n01-{name}"), false);
        let mut hello = fixture.hello(false);
        hello[field] = value;
        fixture.send(&hello);
        fixture.finish(false);
    }
    let mut command = Fixture::open("n01-command-before-hello", false);
    command.send(&json!({"protocol_version":1,"request":{"kind":"query"}}));
    command.finish(false);
}

#[test]
fn n02_eof_size_timeout_and_failed_ack_cannot_acquire_state() {
    let mut fifo = Fixture::open_with("n02-fifo-configuration", false, true);
    let metadata = fs::symlink_metadata(fifo.root.join("config.json")).unwrap();
    assert!(metadata.file_type().is_fifo());
    let result = fifo.finish(false);
    assert!(
        result["stderr"]
            .as_str()
            .unwrap()
            .contains("bounded_regular_configuration_required")
    );
    fs::remove_file(fifo.root.join("config.json")).unwrap();
    fs::write(
        fifo.root.join("fifo-observation.json"),
        serde_json::to_vec_pretty(&json!({
            "device":metadata.dev(),"inode":metadata.ino(),"mode":metadata.mode(),
            "actual_fifo":true,"writer_opened":false,"original_keeper_settled":true,
            "owned_input_unlinked_after_observation":true
        }))
        .unwrap(),
    )
    .unwrap();

    let mut eof = Fixture::open("n02-eof", false);
    eof.socket.shutdown(Shutdown::Write).unwrap();
    eof.finish(false);

    let mut oversized = Fixture::open("n02-oversized", false);
    oversized.socket.write_all(&vec![b' '; 4096]).unwrap();
    let result = oversized.finish(false);
    assert!(
        result["stderr"]
            .as_str()
            .unwrap()
            .contains("client_hello_frame_limit")
    );

    let mut timeout = Fixture::open("n02-timeout", false);
    timeout.socket.write_all(b"{").unwrap();
    let result = timeout.finish(false);
    assert!(
        result["stderr"]
            .as_str()
            .unwrap()
            .contains("client_hello_deadline")
    );

    let mut ack = Fixture::open("n02-failed-ack", false);
    ack.socket.shutdown(Shutdown::Read).unwrap();
    ack.send(&ack.hello(false));
    let result = ack.finish(false);
    assert!(result["stderr"].as_str().unwrap().contains("BrokenPipe"));
}

#[test]
fn n03_unread_complete_ack_can_already_have_spent_the_original_key() {
    let mut fixture = Fixture::open("n03-unread-ack", false);
    fixture.send(&fixture.hello(false));
    // The consumer deliberately observes no ACK until this original owner has
    // settled. Its missing observation did not stop the full native write.
    let result = fixture.finish(true);
    assert!(
        result["stderr"]
            .as_str()
            .unwrap()
            .contains("No such file or directory")
    );
    let ack = fixture.ack();
    assert!(
        fs::symlink_metadata(fixture.root.join("attempt-state/owner.lock"))
            .unwrap()
            .is_file()
    );
    let record: Option<Value> = match fs::read(fixture.root.join("attempt-state/journal.json")) {
        Ok(bytes) => Some(serde_json::from_slice(&bytes).unwrap()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let refusal: Value = serde_json::from_slice(
                &fs::read(fixture.root.join("admission-refusal.json")).unwrap(),
            )
            .unwrap();
            assert_eq!(refusal["namespace_remains_spent"], true);
            None
        }
        Err(error) => panic!("original record: {error}"),
    };
    if let Some(record) = &record {
        assert_eq!(record["attempt"], fixture.attempt);
    }
    fs::write(
        fixture.root.join("unread-ack.json"),
        serde_json::to_vec_pretty(&json!({
        "ack_read_after_original_wait":ack,"original_record":record,
        "local_time_namespace_available":fs::read_link("/proc/self/ns/time").is_ok(),
            "new_attempt_allocated":false,"missing_client_ack_did_not_prove_no_acquisition":true
        }))
        .unwrap(),
    )
    .unwrap();
}

#[test]
fn n04_recovery_negotiates_the_original_key_and_never_allocates_one() {
    let mut wrong = Fixture::open("n04-wrong-recovery-mode", true);
    wrong.send(&wrong.hello(false));
    wrong.finish(false);
    assert!(!wrong.root.join("recovery-original").exists());

    let mut original = Fixture::open("n04-missing-original", true);
    original.send(&original.hello(true));
    assert_eq!(original.ack()["mode"], "cleanup_only_recovery");
    original.finish(false);
    let report: Value = serde_json::from_slice(
        &fs::read(original.root.join("recovery-original/report.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(report["lock_and_record_accepted"], false);
    assert_eq!(report["lifecycle_effects"], 0);
    assert_eq!(report["cleanup_debt"], true);
}
