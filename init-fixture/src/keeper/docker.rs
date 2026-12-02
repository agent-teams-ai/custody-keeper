//! Closed Docker CLI TEST adapter. Original endpoint and full ID only.
use super::{clock, io as bounded};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::io;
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
    pub daemon: Daemon,
}

impl Docker {
    pub fn open(executable: &Path, endpoint: &str, root: &Path) -> io::Result<Self> {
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
        let before = peer(&socket)?;
        let config = root.join("docker-config");
        fs::create_dir(&config)?;
        fs::set_permissions(&config, fs::Permissions::from_mode(0o700))?;
        let mut docker = Self {
            executable,
            socket: socket.clone(),
            config,
            daemon: Daemon {
                endpoint: format!("unix://{}", socket.display()),
                engine_id: String::new(),
                peer: before.clone(),
            },
        };
        let engine: String =
            serde_json::from_slice(&docker.run(&["info", "--format", "{{json .ID}}"])?)?;
        if engine.is_empty()
            || engine.len() > 128
            || engine.bytes().any(|b| b.is_ascii_control())
            || peer(&socket)? != before
        {
            return Err(io::Error::other("daemon_identity_unstable"));
        }
        docker.daemon.engine_id = engine;
        Ok(docker)
    }

    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.executable);
        command
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .arg("--host")
            .arg(&self.daemon.endpoint)
            .arg("--config")
            .arg(&self.config)
            .args(args);
        command
    }
    pub fn run(&self, args: &[&str]) -> io::Result<Vec<u8>> {
        let (status, output, error) = bounded::capture(self.command(args), Duration::from_secs(3))
            .map_err(|error| {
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
        let engine: String =
            serde_json::from_slice(&self.run(&["info", "--format", "{{json .ID}}"])?)?;
        if engine != self.daemon.engine_id || peer(&self.socket)? != self.daemon.peer {
            return Err(io::Error::other("daemon_generation_mismatch"));
        }
        Ok(())
    }
    pub fn create(&self, image: &str, attempt: &str) -> io::Result<String> {
        self.same_daemon()?;
        let label = format!("custody.test.attempt={attempt}");
        let output = self.run(&[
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
            "--label",
            &label,
            "--entrypoint",
            "/fixture/tini",
            image,
            "--",
            "/fixture/custody-init-fixture",
            "--docker-stdio-test",
        ])?;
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

    pub fn bind(&self, inspected: &Value, id: &str, image: &str) -> io::Result<Binding> {
        let config = &inspected["Config"];
        let host = &inspected["HostConfig"];
        let empty = |value: &Value| value.is_null() || value.as_array().is_some_and(Vec::is_empty);
        if inspected["Id"] != id
            || inspected["Image"] != image
            || config["Image"] != image
            || config["Entrypoint"] != json!(["/fixture/tini"])
            || config["Cmd"]
                != json!(["--", "/fixture/custody-init-fixture", "--docker-stdio-test"])
            || config["User"] != "65532:65532"
            || config["Tty"] != false
            || config["OpenStdin"] != true
            || config["AttachStdin"] != true
            || config["StdinOnce"] != true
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
            profile: "closed-native-keeper-test-v1".to_owned(),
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
