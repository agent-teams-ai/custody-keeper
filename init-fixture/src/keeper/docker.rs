//! Closed Docker CLI TEST adapter. Original endpoint and full ID only.
use super::{clock, identity_reader::IdentityReader, io as bounded, journal};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::io::{self, Read};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Peer {
    pub boot_id: String,
    pub socket_device: u64,
    pub socket_inode: u64,
    pub pid: i32,
    pub uid: u32,
    pub process_birth: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Daemon {
    pub endpoint: String,
    pub engine_id: String,
    pub peer: Peer,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub daemon: Daemon,
    pub container_id: String,
    pub image_id: String,
    pub init_program: Vec<String>,
    pub profile: String,
    pub nonce: String,
    pub create_fingerprint: String,
}
impl Binding {
    pub fn for_spec(daemon: &Daemon, id: &str, spec: &CreateSpec) -> io::Result<Self> {
        Ok(Self {
            daemon: daemon.clone(),
            container_id: id.into(),
            image_id: spec.image_id.clone(),
            init_program: spec.entrypoint.iter().chain(&spec.argv).cloned().collect(),
            profile: "closed-native-keeper-test-v2".into(),
            nonce: spec.nonce.clone(),
            create_fingerprint: journal::fingerprint(spec)?,
        })
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ReadOnlySource {
    pub source: PathBuf,
    pub destination: String,
    pub device: u64,
    pub inode: u64,
    pub bytes: u64,
    pub sha256: String,
}
impl ReadOnlySource {
    pub fn observe(source: &Path) -> io::Result<Self> {
        let source = fs::canonicalize(source)?;
        let metadata = fs::metadata(&source)?;
        if !metadata.is_file()
            || metadata.len() > 16_384
            || source.as_os_str().as_bytes().contains(&b',')
        {
            return Err(io::Error::other("closed_read_only_source_required"));
        }
        let mut bytes = Vec::new();
        fs::File::open(&source)?
            .take(16_385)
            .read_to_end(&mut bytes)?;
        let after = fs::metadata(&source)?;
        if bytes.len() > 16_384
            || (metadata.dev(), metadata.ino(), metadata.len())
                != (after.dev(), after.ino(), after.len())
        {
            return Err(io::Error::other("read_only_source_changed"));
        }
        Ok(Self {
            source,
            destination: "/fixture/source-sentinel".into(),
            device: metadata.dev(),
            inode: metadata.ino(),
            bytes: metadata.len(),
            sha256: journal::bytes_fingerprint(&bytes),
        })
    }
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CreateSpec {
    pub schema: String,
    pub attempt: String,
    pub nonce: String,
    pub name: String,
    pub image_id: String,
    pub entrypoint: Vec<String>,
    pub argv: Vec<String>,
    pub user: String,
    pub open_stdin: bool,
    pub attach_stdin: bool,
    pub stdin_once: bool,
    pub tty: bool,
    pub network: String,
    pub read_only_root: bool,
    pub cap_drop: Vec<String>,
    pub no_new_privileges: bool,
    pub memory_bytes: u64,
    pub pids_limit: u64,
    pub nano_cpus: u64,
    pub tmpfs: String,
    pub stop_seconds: u64,
    pub read_only_source: Option<ReadOnlySource>,
}
impl CreateSpec {
    pub fn selected(
        image: &str,
        attempt: &str,
        nonce: &str,
        source: Option<ReadOnlySource>,
    ) -> Self {
        Self {
            schema: "keeper-test-create-v1".into(),
            attempt: attempt.into(),
            nonce: nonce.into(),
            name: format!("custody-test-{nonce}"),
            image_id: image.into(),
            entrypoint: vec!["/fixture/tini".into()],
            argv: vec![
                "--".into(),
                "/fixture/custody-init-fixture".into(),
                "--docker-stdio-test".into(),
            ],
            user: "65532:65532".into(),
            open_stdin: true,
            attach_stdin: true,
            stdin_once: true,
            tty: false,
            network: "none".into(),
            read_only_root: true,
            cap_drop: vec!["ALL".into()],
            no_new_privileges: true,
            memory_bytes: 134_217_728,
            pids_limit: 64,
            nano_cpus: 1_000_000_000,
            tmpfs: "rw,noexec,nosuid,nodev,size=32m".into(),
            stop_seconds: 3,
            read_only_source: source,
        }
    }
    pub fn validate_structure(&self) -> io::Result<()> {
        if *self
            != Self::selected(
                &self.image_id,
                &self.attempt,
                &self.nonce,
                self.read_only_source.clone(),
            )
            || !image_id(&self.image_id)
            || !super::protocol::valid_key(&self.attempt)
            || self.nonce.len() != 32
            || !self
                .nonce
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(io::Error::other("original_create_spec_invalid"));
        }
        if let Some(source) = &self.read_only_source
            && (!source.source.is_absolute()
                || source.source.as_os_str().as_bytes().contains(&b',')
                || source.destination != "/fixture/source-sentinel"
                || source.bytes > 16_384
                || !full_id(&source.sha256)
                || source.inode == 0)
        {
            return Err(io::Error::other("original_read_only_source_invalid"));
        }
        Ok(())
    }
    pub fn validate(&self) -> io::Result<()> {
        self.validate_structure()?;
        if let Some(source) = &self.read_only_source
            && ReadOnlySource::observe(&source.source)? != *source
        {
            return Err(io::Error::other("original_read_only_source_changed"));
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RelayRoute {
    pub endpoint: String,
    pub peer: Peer,
}
impl RelayRoute {
    pub fn observe(endpoint: &str) -> io::Result<Self> {
        let socket = fs::canonicalize(
            endpoint
                .strip_prefix("unix://")
                .filter(|p| p.starts_with('/'))
                .ok_or_else(|| io::Error::other("explicit_relay_endpoint_required"))?,
        )?;
        Ok(Self {
            endpoint: format!("unix://{}", socket.display()),
            peer: peer(&socket)?,
        })
    }
    fn validate(&self) -> io::Result<()> {
        if Self::observe(&self.endpoint)? != *self {
            return Err(io::Error::other("original_relay_changed"));
        }
        Ok(())
    }
}

pub fn full_id(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
pub fn image_id(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(full_id)
}

fn peer(path: &Path) -> io::Result<Peer> {
    let metadata = fs::metadata(path)?;
    if !metadata.file_type().is_socket() {
        return Err(io::Error::other("daemon_socket_required"));
    }
    let raw = unsafe {
        libc::socket(
            libc::AF_UNIX,
            libc::SOCK_STREAM | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK,
            0,
        )
    };
    if raw < 0 {
        return Err(io::Error::last_os_error());
    }
    let owned = unsafe { OwnedFd::from_raw_fd(raw) };
    let mut address: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    address.sun_family = libc::AF_UNIX as libc::sa_family_t;
    let bytes = path.as_os_str().as_bytes();
    if bytes.len() >= address.sun_path.len() || bytes.contains(&0) {
        return Err(io::Error::other("invalid_daemon_socket_path"));
    }
    for (to, from) in address.sun_path.iter_mut().zip(bytes) {
        *to = *from as libc::c_char;
    }
    // Incomplete/full-backlog connects refuse immediately. They are not an
    // absence observation, and cannot block the owner's cleanup deadline.
    if unsafe {
        libc::connect(
            raw,
            std::ptr::from_ref(&address).cast(),
            std::mem::size_of_val(&address) as libc::socklen_t,
        )
    } < 0
    {
        return Err(io::Error::last_os_error());
    }
    let connection = UnixStream::from(owned);
    let mut credentials: libc::ucred = unsafe { std::mem::zeroed() };
    let mut size = std::mem::size_of_val(&credentials) as libc::socklen_t;
    if unsafe {
        libc::getsockopt(
            connection.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            std::ptr::from_mut(&mut credentials).cast(),
            &mut size,
        )
    } < 0
    {
        return Err(io::Error::last_os_error());
    }
    if credentials.pid <= 0 {
        return Err(io::Error::other("daemon_peer_unobservable"));
    }
    let stat = fs::read_to_string(format!("/proc/{}/stat", credentials.pid))?;
    let fields: Vec<_> = stat
        .rsplit_once(") ")
        .ok_or_else(|| io::Error::other("invalid_daemon_stat"))?
        .1
        .split_whitespace()
        .collect();
    let birth = fields
        .get(19)
        .ok_or_else(|| io::Error::other("invalid_daemon_birth"))?;
    if birth.parse::<u64>().is_err() {
        return Err(io::Error::other("invalid_daemon_birth"));
    }
    let after = fs::metadata(path)?;
    if (metadata.dev(), metadata.ino()) != (after.dev(), after.ino()) {
        return Err(io::Error::other("daemon_socket_changed"));
    }
    Ok(Peer {
        boot_id: clock::boot_id()?,
        socket_device: metadata.dev(),
        socket_inode: metadata.ino(),
        pid: credentials.pid,
        uid: credentials.uid,
        process_birth: (*birth).to_owned(),
    })
}

pub struct Docker {
    executable: PathBuf,
    socket: PathBuf,
    config: PathBuf,
    identity_reader: IdentityReader,
    cleanup_expires_ms: Option<u64>,
    pub daemon: Daemon,
}

impl Docker {
    pub fn open(executable: &Path, curl: &Path, endpoint: &str, root: &Path) -> io::Result<Self> {
        Self::open_with_config(executable, curl, endpoint, root, root, false, None)
    }

    pub fn reopen(
        executable: &Path,
        curl: &Path,
        original: &Daemon,
        state: &Path,
        evidence: &Path,
        cleanup_expires_ms: u64,
    ) -> io::Result<Self> {
        let docker = Self::open_with_config(
            executable,
            curl,
            &original.endpoint,
            state,
            evidence,
            true,
            Some(cleanup_expires_ms),
        )?;
        if docker.daemon != *original {
            return Err(io::Error::other("original_daemon_observation_mismatch"));
        }
        Ok(docker)
    }

    fn open_with_config(
        executable: &Path,
        curl: &Path,
        endpoint: &str,
        state: &Path,
        evidence: &Path,
        reopen: bool,
        expires_ms: Option<u64>,
    ) -> io::Result<Self> {
        super::identity_reader::remaining_limit(expires_ms)?;
        let socket = fs::canonicalize(
            endpoint
                .strip_prefix("unix://")
                .filter(|value| value.starts_with('/'))
                .ok_or_else(|| io::Error::other("explicit_unix_endpoint_required"))?,
        )?;
        let executable = fs::canonicalize(executable)?;
        if !fs::metadata(&executable)?.is_file() {
            return Err(io::Error::other("docker_cli_required"));
        }
        super::identity_reader::remaining_limit(expires_ms)?;
        let before = peer(&socket)?;
        let identity_reader = IdentityReader::open(curl, evidence, expires_ms, !reopen)?;
        let config = state.join("docker-config");
        if reopen {
            let metadata = fs::symlink_metadata(&config)?;
            if !metadata.is_dir()
                || metadata.uid() != unsafe { libc::geteuid() }
                || metadata.mode() & 0o077 != 0
                || fs::read_dir(&config)?.next().is_some()
            {
                return Err(io::Error::other(
                    "original_empty_private_docker_config_required",
                ));
            }
        } else {
            fs::create_dir(&config)?;
            fs::set_permissions(&config, fs::Permissions::from_mode(0o700))?;
        }
        let mut docker = Self {
            executable,
            socket: socket.clone(),
            config,
            identity_reader,
            cleanup_expires_ms: expires_ms,
            daemon: Daemon {
                endpoint: format!("unix://{}", socket.display()),
                engine_id: String::new(),
                peer: before.clone(),
            },
        };
        let engine = docker
            .identity_reader
            .read_with_limit(&socket, docker.capture_limit()?)?;
        if peer(&socket)? != before {
            return Err(io::Error::other("daemon_identity_unstable"));
        }
        docker.daemon.engine_id = engine;
        Ok(docker)
    }

    pub fn command(&self, args: &[&str]) -> Command {
        self.command_at(&self.daemon.endpoint, args)
    }
    pub fn diagnostic_error(&self) -> Option<&str> {
        self.identity_reader.receipt_error.as_deref()
    }
    fn command_at(&self, endpoint: &str, args: &[&str]) -> Command {
        let mut command = Command::new(&self.executable);
        command
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .arg("--host")
            .arg(endpoint)
            .arg("--config")
            .arg(&self.config)
            .args(args);
        command
    }
    pub fn run(&self, args: &[&str]) -> io::Result<Vec<u8>> {
        self.run_at(&self.daemon.endpoint, args, self.capture_limit()?)
    }
    fn capture_limit(&self) -> io::Result<Duration> {
        super::identity_reader::remaining_limit(self.cleanup_expires_ms)
    }
    fn run_at(&self, endpoint: &str, args: &[&str], limit: Duration) -> io::Result<Vec<u8>> {
        Self::command_output(
            args,
            bounded::capture(self.command_at(endpoint, args), limit),
        )
    }
    fn command_output(
        args: &[&str],
        captured: io::Result<(std::process::ExitStatus, Vec<u8>, Vec<u8>)>,
    ) -> io::Result<Vec<u8>> {
        let (status, output, error) = captured.map_err(|error| {
            io::Error::new(error.kind(), format!("docker_command {args:?}: {error}"))
        })?;
        if !status.success() {
            return Err(io::Error::other(format!(
                "docker_command {args:?} status={status} stdout_bytes={} stderr_bytes={} stderr_excerpt={}",
                output.len(),
                error.len(),
                String::from_utf8_lossy(&error[..error.len().min(4096)])
            )));
        }
        Ok(output)
    }
    pub fn same_daemon(&self) -> io::Result<()> {
        if peer(&self.socket)? != self.daemon.peer {
            return Err(io::Error::other("daemon_generation_mismatch"));
        }
        let engine = self
            .identity_reader
            .read_with_limit(&self.socket, self.capture_limit()?)?;
        if engine != self.daemon.engine_id || peer(&self.socket)? != self.daemon.peer {
            return Err(io::Error::other("daemon_generation_mismatch"));
        }
        Ok(())
    }
    pub fn create(
        &self,
        spec: &CreateSpec,
        relay: Option<&RelayRoute>,
        deadline: &clock::Deadline,
        mut authorize: impl FnMut(bounded::CaptureEvent) -> io::Result<()>,
    ) -> io::Result<String> {
        authorize(bounded::CaptureEvent::Poll)?;
        spec.validate()?;
        self.same_daemon()?;
        if let Some(route) = relay {
            route.validate()?;
        }
        let hash = journal::fingerprint(spec)?;
        let mut args: Vec<String> = [
            "create",
            "--interactive",
            "--network",
            "none",
            "--read-only",
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges",
            "--memory",
            "128m",
            "--pids-limit",
            "64",
            "--cpus",
            "1",
            "--tmpfs",
            "/tmp:rw,noexec,nosuid,nodev,size=32m",
            "--stop-timeout",
            "3",
            "--user",
            "65532:65532",
            "--name",
            &spec.name,
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        for label in [
            format!("custody.test.attempt={}", spec.attempt),
            format!("custody.test.nonce={}", spec.nonce),
            format!("custody.test.create={hash}"),
        ] {
            args.extend(["--label".into(), label]);
        }
        if let Some(source) = &spec.read_only_source {
            args.extend([
                "--mount".into(),
                format!(
                    "type=bind,source={},target={},readonly",
                    source.source.display(),
                    source.destination
                ),
            ]);
        }
        args.extend([
            "--entrypoint".into(),
            "/fixture/tini".into(),
            spec.image_id.clone(),
            "--".into(),
            "/fixture/custody-init-fixture".into(),
            "--docker-stdio-test".into(),
        ]);
        // Identity reads can consume time. The authority check belongs here,
        // immediately before the original lifecycle command, not only outside.
        authorize(bounded::CaptureEvent::Poll)?;
        let remaining = clock::remaining(deadline, &clock::boot_id()?)?;
        if remaining == 0 {
            return Err(io::Error::other("original_preparation_deadline_expired"));
        }
        let endpoint = relay.map_or(self.daemon.endpoint.as_str(), |route| {
            route.endpoint.as_str()
        });
        let opened = std::time::Instant::now();
        let until = opened + Duration::from_millis(remaining.min(8000));
        let arguments: Vec<_> = args.iter().map(String::as_str).collect();
        let output = Self::command_output(
            &arguments,
            bounded::capture_until(
                self.command_at(endpoint, &arguments),
                opened,
                until,
                &mut authorize,
            ),
        )?;
        let id = std::str::from_utf8(&output)
            .map_err(|_| io::Error::other("invalid_create_reply"))?
            .trim();
        if !full_id(id) {
            return Err(io::Error::other("create_identity_unknown"));
        }
        Ok(id.to_owned())
    }
    pub fn inspect(&self, id: &str) -> io::Result<Value> {
        if !full_id(id) {
            return Err(io::Error::other("full_original_id_required"));
        }
        self.same_daemon()?;
        let values: Vec<Value> =
            serde_json::from_slice(&self.run(&["container", "inspect", id])?)?;
        self.same_daemon()?;
        if values.len() != 1 || values[0]["Id"] != id {
            return Err(io::Error::other("inspect_identity_mismatch"));
        }
        Ok(values[0].clone())
    }

    pub fn discover(&self, spec: &CreateSpec) -> io::Result<Vec<String>> {
        self.same_daemon()?;
        let filter = format!("label=custody.test.nonce={}", spec.nonce);
        let output = self.run(&[
            "container",
            "ls",
            "--all",
            "--no-trunc",
            "--filter",
            &filter,
            "--format",
            "{{.ID}}",
        ])?;
        self.same_daemon()?;
        let text = std::str::from_utf8(&output)
            .map_err(|_| io::Error::other("invalid_discovery_reply"))?;
        let ids: Vec<_> = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect();
        if ids.len() > 1 || ids.iter().any(|id| !full_id(id)) {
            return Err(io::Error::other("ambiguous_original_container_discovery"));
        }
        Ok(ids)
    }

    pub fn bind(&self, inspected: &Value, id: &str, spec: &CreateSpec) -> io::Result<Binding> {
        spec.validate()?;
        let image = &spec.image_id;
        let hash = journal::fingerprint(spec)?;
        let config = &inspected["Config"];
        let host = &inspected["HostConfig"];
        let empty = |value: &Value| value.is_null() || value.as_array().is_some_and(Vec::is_empty);
        if inspected["Id"] != id
            || inspected["Name"] != format!("/{}", spec.name)
            || config["Labels"]["custody.test.attempt"] != spec.attempt
            || config["Labels"]["custody.test.nonce"] != spec.nonce
            || config["Labels"]["custody.test.create"] != hash
            || inspected["Image"] != *image
            || config["Image"] != *image
            || config["Entrypoint"] != json!(["/fixture/tini"])
            || config["Cmd"]
                != json!(["--", "/fixture/custody-init-fixture", "--docker-stdio-test"])
            || config["User"] != "65532:65532"
            || config["Tty"] != false
            || config["OpenStdin"] != true
            || config["AttachStdin"] != true
            || config["StdinOnce"] != true
            || config["StopTimeout"] != spec.stop_seconds
            || host["NetworkMode"] != "none"
            || host["ReadonlyRootfs"] != true
            || host["Privileged"] != false
            || host["CapDrop"] != json!(["ALL"])
            || !empty(&host["CapAdd"])
            || host["SecurityOpt"] != json!(["no-new-privileges"])
            || host["Memory"] != 134_217_728_u64
            || host["PidsLimit"] != 64
            || host["NanoCpus"] != 1_000_000_000_u64
            || host["Tmpfs"] != json!({"/tmp":"rw,noexec,nosuid,nodev,size=32m"})
            || !empty(&host["Binds"])
            || !empty(&host["Devices"])
            || !empty(&host["VolumesFrom"])
        {
            return Err(io::Error::other("container_profile_mismatch"));
        }
        let declared = host["Mounts"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let observed = inspected["Mounts"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let binds: Vec<_> = observed
            .iter()
            .filter(|mount| mount["Type"] == "bind")
            .collect();
        match &spec.read_only_source {
            Some(source) => {
                if declared.len() != 1
                    || declared[0]["Type"] != "bind"
                    || declared[0]["Source"] != json!(source.source)
                    || declared[0]["Target"] != source.destination
                    || declared[0]["ReadOnly"] != true
                    || binds.len() != 1
                    || binds[0]["Source"] != json!(source.source)
                    || binds[0]["Destination"] != source.destination
                    || binds[0]["RW"] != false
                {
                    return Err(io::Error::other("original_read_only_mount_mismatch"));
                }
            }
            None if !declared.is_empty() || !binds.is_empty() => {
                return Err(io::Error::other("unexpected_bind_mount"));
            }
            None => {}
        }
        Ok(Binding {
            daemon: self.daemon.clone(),
            container_id: id.to_owned(),
            image_id: image.to_owned(),
            init_program: vec![
                "/fixture/tini".to_owned(),
                "--".to_owned(),
                "/fixture/custody-init-fixture".to_owned(),
                "--docker-stdio-test".to_owned(),
            ],
            profile: "closed-native-keeper-test-v2".to_owned(),
            nonce: spec.nonce.clone(),
            create_fingerprint: hash,
        })
    }

    /// Exact-ID removal and successful empty exact-ID listing on the original
    /// daemon. Neither observation substitutes for original init/process wait.
    pub fn remove(&self, id: &str) -> io::Result<()> {
        self.same_daemon()?;
        let reply = self.run(&["rm", "--force", id])?;
        if std::str::from_utf8(&reply).ok().map(str::trim) != Some(id) {
            return Err(io::Error::other("removal_reply_mismatch"));
        }
        self.same_daemon()?;
        let filter = format!("id={id}");
        let listed = self.run(&[
            "container",
            "ls",
            "--all",
            "--no-trunc",
            "--filter",
            &filter,
            "--format",
            "{{.ID}}",
        ])?;
        self.same_daemon()?;
        if !listed.iter().all(u8::is_ascii_whitespace) {
            return Err(io::Error::other("original_container_still_listed"));
        }
        Ok(())
    }
}
