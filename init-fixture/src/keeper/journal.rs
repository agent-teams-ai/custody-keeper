//! Private process-crash TEST journal. Recovery never repeats an effect.
use super::{
    Permit, clock,
    docker::{Binding, CreateSpec, Daemon, RelayRoute},
    protocol,
};
use atomic_state_file::replace_file_atomically;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

const LIMIT: usize = 65_536;
const SCHEMA: &str = "keeper-test-journal-v1";
pub fn fingerprint<T: Serialize>(value: &T) -> io::Result<String> {
    Ok(bytes_fingerprint(&serde_json::to_vec(value)?))
}
pub fn bytes_fingerprint(value: &[u8]) -> String {
    Sha256::digest(value)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum PreparationProfile {
    #[default]
    #[serde(rename = "normal_30s")]
    Normal30s,
    #[serde(rename = "held_ack_1s")]
    HeldAck1s,
}
impl PreparationProfile {
    fn duration(self) -> u64 {
        match self {
            Self::Normal30s => 30_000,
            Self::HeldAck1s => 1_000,
        }
    }
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Point {
    BeforeFirstRecord,
    Reservation,
    CreateIntent,
    Created,
    InitStartIntent,
    WorkloadIntent,
    InputIntent,
    WorkloadObserved,
    Terminal,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    BeforeReplace,
    LoseAckAfterReplace,
    HoldReservationAck,
    PauseAfterAck,
    PauseBeforeReplace,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Fault {
    pub point: Point,
    pub action: Action,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Preparation {
    pub profile: PreparationProfile,
    pub accepted_ms: u64,
    pub deadline: clock::Deadline,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ConfigIdentity {
    pub schema: String,
    pub attempt: String,
    pub purpose: String,
    pub docker: PathBuf,
    pub curl: PathBuf,
    pub endpoint: String,
    pub evidence: PathBuf,
    pub image: String,
    pub mode: String,
    pub read_only_source: bool,
    pub preparation_profile: PreparationProfile,
    pub create_relay: Option<String>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LockIdentity {
    pub device: u64,
    pub inode: u64,
}
fn lock_identity(file: &File) -> io::Result<LockIdentity> {
    let metadata = file.metadata()?;
    Ok(LockIdentity {
        device: metadata.dev(),
        inode: metadata.ino(),
    })
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CreateIntent {
    pub target: Daemon,
    pub spec: CreateSpec,
    pub fingerprint: String,
    pub relay: Option<RelayRoute>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WorkloadIntent {
    pub accepted_ms: u64,
    pub permit: Permit,
    pub launch_fingerprint: String,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct InputIntent {
    pub request_id: String,
    pub bytes: usize,
    pub sha256: String,
}
pub enum InputDecision {
    New,
    Retained,
    Conflict,
    Limit,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub schema: String,
    pub attempt: String,
    pub purpose: String,
    pub config_fingerprint: String,
    pub config: ConfigIdentity,
    pub lock: LockIdentity,
    pub nonce: String,
    pub preparation: Preparation,
    pub create: Option<CreateIntent>,
    pub container_id: Option<String>,
    pub validated_binding: Option<Binding>,
    pub recovery_exact_removal: Option<Binding>,
    pub init_start_intent: bool,
    pub workload: Option<WorkloadIntent>,
    pub inputs: Vec<InputIntent>,
    pub cutoff: bool,
    pub terminal: bool,
    pub observations: Value,
    pub facts: OriginalFacts,
    pub sequence: u64,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WaitFact {
    NotStarted,
    Unknown,
    Joined,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InitFact {
    NotStarted,
    Unknown,
    Settled,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OriginalFacts {
    pub probe_wait: WaitFact,
    pub create_cli_wait: WaitFact,
    pub attach_cli_wait: WaitFact,
    pub init: InitFact,
    pub exact_removal_acknowledged: bool,
    pub exact_id_listing_empty: bool,
}
pub struct Journal {
    root: PathBuf,
    _lock: File,
    pub record: Record,
    original: Record,
    fault: Option<Fault>,
    control_fd: Option<i32>,
}
fn lock(root: &Path, allocate: bool) -> io::Result<File> {
    let metadata = fs::symlink_metadata(root)?;
    if !metadata.is_dir()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o077 != 0
    {
        return Err(io::Error::other("private_owned_state_directory_required"));
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(allocate)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(root.join("owner.lock"))?;
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o077 != 0
        || metadata.nlink() != 1
    {
        return Err(io::Error::other("original_lock_inode_required"));
    }
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } < 0 {
        let error = io::Error::last_os_error();
        return Err(io::Error::new(
            error.kind(),
            format!("attempt_lock_refused:{error}"),
        ));
    }
    Ok(file)
}
fn read_record(root: &Path) -> io::Result<Record> {
    let mut bytes = Vec::new();
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK)
        .open(root.join("journal.json"))?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.uid() != unsafe { libc::geteuid() } || metadata.nlink() != 1
    {
        return Err(io::Error::other("regular_journal_required"));
    }
    file.take((LIMIT + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > LIMIT {
        return Err(io::Error::other("journal_limit"));
    }
    let record: Record = serde_json::from_slice(&bytes)?;
    validate(&record)?;
    if record.sequence == 0 {
        return Err(io::Error::other("unacknowledged_empty_journal"));
    }
    Ok(record)
}
fn validate(record: &Record) -> io::Result<()> {
    let total = record
        .inputs
        .iter()
        .try_fold(0usize, |sum, value| sum.checked_add(value.bytes));
    if record.schema != SCHEMA
        || !protocol::valid_key(&record.attempt)
        || record.purpose != "synthetic-workload"
        || record.nonce.len() != 32
        || !record
            .nonce
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        || record.preparation.deadline.clock != "CLOCK_MONOTONIC"
        || record
            .preparation
            .accepted_ms
            .checked_add(record.preparation.profile.duration())
            != Some(record.preparation.deadline.expires_ms)
        || record.inputs.len() > 8
        || !total.is_some_and(|total| total <= 16_384)
        || !record.observations.is_object()
        || record.lock.inode == 0
        || !super::docker::full_id(&record.config_fingerprint)
        || record.config.schema != "keeper-test-config-v1"
        || record.config.attempt != record.attempt
        || record.config.purpose != record.purpose
        || fingerprint(&record.config)? != record.config_fingerprint
        || record.config.preparation_profile != record.preparation.profile
        || !super::docker::image_id(&record.config.image)
        || !matches!(
            record.config.mode.as_str(),
            "echo" | "hold" | "flood" | "tree" | "ignore_eof" | "node_document"
        )
        || !record.config.docker.is_absolute()
        || !record.config.curl.is_absolute()
        || !record.config.evidence.is_absolute()
        || !record.config.endpoint.starts_with("unix:///")
        || record.preparation.deadline.boot_id.len() != 36
        || !record
            .preparation
            .deadline
            .time_namespace
            .starts_with("time:[")
        || !record.preparation.deadline.time_namespace.ends_with(']')
        || (record.terminal && !record.cutoff)
        || record.observations.get("recoveries").is_some_and(|value| {
            !value
                .as_array()
                .is_some_and(|values| values.len() <= 8 && values.iter().all(Value::is_object))
        })
    {
        return Err(io::Error::other("unsupported_or_corrupt_journal"));
    }
    if let Some(create) = &record.create {
        create.spec.validate_structure()?;
        if create.fingerprint != fingerprint(&create.spec)?
            || create.spec.nonce != record.nonce
            || create.spec.attempt != record.attempt
            || create.spec.image_id != record.config.image
            || create.spec.read_only_source.is_some() != record.config.read_only_source
            || create.relay.as_ref().map(|relay| &relay.endpoint)
                != record.config.create_relay.as_ref()
            || create.target.peer.boot_id != record.preparation.deadline.boot_id
            || create.target.engine_id.is_empty()
            || create.target.engine_id.len() > 128
            || create
                .target
                .engine_id
                .bytes()
                .any(|byte| byte.is_ascii_control())
            || !create.target.endpoint.starts_with("unix:///")
            || create.target.peer.pid <= 0
            || create.target.peer.socket_inode == 0
            || !create
                .target
                .peer
                .process_birth
                .parse::<u64>()
                .is_ok_and(|birth| birth > 0)
            || create.relay.as_ref().is_some_and(|relay| {
                !relay.endpoint.starts_with("unix:///")
                    || relay.peer.pid <= 0
                    || relay.peer.socket_inode == 0
                    || relay.peer.boot_id != record.preparation.deadline.boot_id
                    || !relay
                        .peer
                        .process_birth
                        .parse::<u64>()
                        .is_ok_and(|birth| birth > 0)
            })
        {
            return Err(io::Error::other("create_intent_fingerprint_mismatch"));
        }
    }
    if record
        .container_id
        .as_ref()
        .is_some_and(|id| !super::docker::full_id(id))
        || (record.container_id.is_some() && record.create.is_none())
        || (record.init_start_intent && record.validated_binding.is_none())
        || (record.workload.is_some() && !record.init_start_intent)
        || (!record.inputs.is_empty() && record.workload.is_none())
    {
        return Err(io::Error::other("journal_stage_mismatch"));
    }
    if (record.create.is_none() && record.facts.create_cli_wait != WaitFact::NotStarted)
        || (!record.init_start_intent
            && (record.facts.attach_cli_wait != WaitFact::NotStarted
                || record.facts.init != InitFact::NotStarted))
        || (record.facts.exact_removal_acknowledged != record.facts.exact_id_listing_empty)
        || (record.facts.exact_removal_acknowledged && record.validated_binding.is_none())
    {
        return Err(io::Error::other("original_receipt_stage_mismatch"));
    }
    if let Some(binding) = &record.validated_binding {
        let create = record
            .create
            .as_ref()
            .ok_or_else(|| io::Error::other("binding_without_create"))?;
        let id = record
            .container_id
            .as_deref()
            .ok_or_else(|| io::Error::other("binding_without_id"))?;
        if *binding != Binding::for_spec(&create.target, id, &create.spec)? {
            return Err(io::Error::other("retained_binding_projection_mismatch"));
        }
    }
    if let Some(workload) = &record.workload {
        let deadline = &workload.permit.deadline;
        if workload.permit.attempt != record.attempt
            || workload.permit.purpose != record.purpose
            || Some(&workload.permit.binding) != record.validated_binding.as_ref()
            || workload.launch_fingerprint != fingerprint(&(&record.config.mode, &workload.permit))?
            || workload.accepted_ms < record.preparation.accepted_ms
            || workload.accepted_ms >= record.preparation.deadline.expires_ms
            || deadline.clock != record.preparation.deadline.clock
            || deadline.boot_id != record.preparation.deadline.boot_id
            || deadline.time_namespace != record.preparation.deadline.time_namespace
            || !deadline
                .expires_ms
                .checked_sub(workload.accepted_ms)
                .is_some_and(|remaining| (1..=5000).contains(&remaining))
        {
            return Err(io::Error::other(
                "retained_workload_identity_or_clock_invalid",
            ));
        }
    }
    if record
        .recovery_exact_removal
        .as_ref()
        .is_some_and(|binding| Some(binding) != record.validated_binding.as_ref() || !record.cutoff)
    {
        return Err(io::Error::other("recovery_removal_binding_invalid"));
    }
    let mut ids = std::collections::HashSet::new();
    for input in &record.inputs {
        if !protocol::valid_key(&input.request_id)
            || !super::docker::full_id(&input.sha256)
            || input.bytes > 16_384
            || !ids.insert(&input.request_id)
        {
            return Err(io::Error::other("retained_input_identity_invalid"));
        }
    }
    Ok(())
}

impl Journal {
    pub fn allocate(
        config: ConfigIdentity,
        fault: Option<Fault>,
        control_fd: i32,
    ) -> io::Result<Self> {
        let root = config.evidence.join("attempt-state");
        let profile = config.preparation_profile;
        // Existing allocation is spent even if its first record is missing.
        fs::create_dir(&root).map_err(|error| {
            io::Error::new(
                error.kind(),
                "attempt_namespace_already_allocated_or_unavailable",
            )
        })?;
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700))?;
        let owner_lock = lock(&root, true)?;
        let accepted_ms = clock::now_ms()?;
        let preparation = Preparation {
            profile,
            accepted_ms,
            deadline: clock::Deadline {
                clock: "CLOCK_MONOTONIC".into(),
                boot_id: clock::boot_id()?,
                time_namespace: clock::time_namespace()?,
                expires_ms: accepted_ms
                    .checked_add(profile.duration())
                    .ok_or_else(|| io::Error::other("preparation_deadline_overflow"))?,
            },
        };
        let mut random = [0u8; 16];
        File::open("/dev/urandom")?.read_exact(&mut random)?;
        let nonce = random.iter().map(|byte| format!("{byte:02x}")).collect();
        let record = Record {
            schema: SCHEMA.into(),
            attempt: config.attempt.clone(),
            purpose: "synthetic-workload".into(),
            config_fingerprint: fingerprint(&config)?,
            config,
            lock: lock_identity(&owner_lock)?,
            nonce,
            preparation,
            create: None,
            container_id: None,
            validated_binding: None,
            recovery_exact_removal: None,
            init_start_intent: false,
            workload: None,
            inputs: vec![],
            cutoff: false,
            terminal: false,
            observations: json!({}),
            facts: OriginalFacts {
                probe_wait: WaitFact::Unknown,
                create_cli_wait: WaitFact::NotStarted,
                attach_cli_wait: WaitFact::NotStarted,
                init: InitFact::NotStarted,
                exact_removal_acknowledged: false,
                exact_id_listing_empty: false,
            },
            sequence: 0,
        };
        let mut journal = Self {
            root,
            _lock: owner_lock,
            original: record.clone(),
            record,
            fault,
            control_fd: Some(control_fd),
        };
        journal.gate(Point::BeforeFirstRecord, false)?;
        journal.commit(Point::Reservation)?;
        journal.preparation_authority()?;
        Ok(journal)
    }

    pub fn recover(expected: &ConfigIdentity) -> io::Result<Self> {
        let root = expected.evidence.join("attempt-state");
        // Lock precedes every read or repair. No fresh namespace in recovery.
        let owner_lock = lock(&root, false)?;
        let record = read_record(&root)?;
        if record.config != *expected || record.lock != lock_identity(&owner_lock)? {
            return Err(io::Error::other("original_attempt_config_conflict"));
        }
        Ok(Self {
            root,
            _lock: owner_lock,
            original: record.clone(),
            record,
            fault: None,
            control_fd: None,
        })
    }

    pub fn preparation_authority(&mut self) -> io::Result<()> {
        self.check_connection()?;
        if self.record.cutoff || self.record.terminal {
            return Err(io::Error::other("original_attempt_cutoff"));
        }
        if self
            .record
            .preparation
            .deadline
            .remaining(&clock::boot_id()?)?
            == 0
        {
            return Err(io::Error::other("original_preparation_deadline_expired"));
        }
        Ok(())
    }

    fn check_connection(&mut self) -> io::Result<()> {
        let metadata = fs::symlink_metadata(self.root.join("owner.lock"))?;
        if (metadata.dev(), metadata.ino()) != (self.record.lock.device, self.record.lock.inode)
            || !metadata.is_file()
        {
            self.record.cutoff = true;
            return Err(io::Error::other("original_lock_path_replaced"));
        }
        if let Some(fd) = self.control_fd {
            let mut descriptor = libc::pollfd {
                fd,
                events: libc::POLLIN | libc::POLLRDHUP,
                revents: 0,
            };
            if unsafe { libc::poll(&mut descriptor, 1, 0) } < 0 {
                return Err(io::Error::last_os_error());
            }
            if descriptor.revents
                & (libc::POLLHUP | libc::POLLRDHUP | libc::POLLERR | libc::POLLNVAL)
                != 0
            {
                self.record.cutoff = true;
                return Err(io::Error::other("original_controller_lost"));
            }
        }
        Ok(())
    }

    pub fn workload_authority(&mut self) -> io::Result<()> {
        self.check_connection()?;
        if self.record.cutoff || self.record.terminal {
            return Err(io::Error::other("original_attempt_cutoff"));
        }
        let workload = self
            .record
            .workload
            .as_ref()
            .ok_or_else(|| io::Error::other("workload_intent_required"))?;
        if workload.permit.deadline.remaining(&clock::boot_id()?)? == 0 {
            return Err(io::Error::other("original_workload_deadline_expired"));
        }
        Ok(())
    }

    fn gate(&mut self, point: Point, replaced: bool) -> io::Result<()> {
        let Some(fault) = self.fault.filter(|fault| fault.point == point) else {
            return Ok(());
        };
        let applicable = match fault.action {
            Action::BeforeReplace | Action::PauseBeforeReplace => !replaced,
            _ => replaced || point == Point::BeforeFirstRecord,
        };
        if !applicable {
            return Ok(());
        }
        self.fault = None;
        let marker = json!({"point":point,"action":fault.action,"replacement_completed":replaced,
            "original_preparation":self.record.preparation,"sequence":self.record.sequence,"pid":std::process::id(),
            "proposed_record_not_acknowledgement":self.record});
        fs::write(
            self.root.parent().unwrap().join("fault-gate.json"),
            serde_json::to_vec_pretty(&marker)?,
        )?;
        match fault.action {
            Action::BeforeReplace => Err(io::Error::other("journal_before_replace_fault")),
            Action::LoseAckAfterReplace => {
                Err(io::Error::other("journal_local_ack_lost_after_replace"))
            }
            Action::HoldReservationAck => {
                if point != Point::Reservation
                    || self.record.preparation.profile != PreparationProfile::HeldAck1s
                {
                    return Err(io::Error::other("closed_held_reservation_profile_required"));
                }
                while clock::now_ms()? <= self.record.preparation.deadline.expires_ms {
                    self.check_connection()?;
                    std::thread::sleep(Duration::from_millis(2));
                }
                // Real replacement completed; the caller must still refuse an
                // expired original authority after the late acknowledgement.
                Ok(())
            }
            Action::PauseAfterAck | Action::PauseBeforeReplace => {
                while !self.root.parent().unwrap().join("fault-release").exists() {
                    if self.record.workload.is_some() {
                        self.workload_authority()?;
                    } else {
                        self.preparation_authority()?;
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
                Ok(())
            }
        }
    }

    pub fn commit(&mut self, point: Point) -> io::Result<()> {
        validate(&self.record)?;
        let path_lock = fs::symlink_metadata(self.root.join("owner.lock"))?;
        if !path_lock.is_file()
            || (path_lock.dev(), path_lock.ino())
                != (self.record.lock.device, self.record.lock.inode)
        {
            return Err(io::Error::other("original_lock_path_replaced"));
        }
        if self.record.attempt != self.original.attempt
            || self.record.purpose != self.original.purpose
            || self.record.nonce != self.original.nonce
            || self.record.preparation != self.original.preparation
            || self.record.config_fingerprint != self.original.config_fingerprint
            || self.record.config != self.original.config
            || self.record.lock != self.original.lock
            || self
                .original
                .validated_binding
                .as_ref()
                .is_some_and(|old| self.record.validated_binding.as_ref() != Some(old))
            || (self.original.init_start_intent && !self.record.init_start_intent)
            || self
                .original
                .create
                .as_ref()
                .is_some_and(|old| self.record.create.as_ref() != Some(old))
            || self
                .original
                .container_id
                .as_ref()
                .is_some_and(|old| self.record.container_id.as_ref() != Some(old))
            || self
                .original
                .workload
                .as_ref()
                .is_some_and(|old| self.record.workload.as_ref() != Some(old))
            || !self.record.inputs.starts_with(&self.original.inputs)
            || (self.original.cutoff && !self.record.cutoff)
            || (self.original.terminal && !self.record.terminal)
            || self
                .original
                .recovery_exact_removal
                .as_ref()
                .is_some_and(|binding| self.record.recovery_exact_removal.as_ref() != Some(binding))
            || (self.original.facts.probe_wait == WaitFact::Joined
                && self.record.facts.probe_wait != WaitFact::Joined)
            || (self.original.facts.create_cli_wait == WaitFact::Joined
                && self.record.facts.create_cli_wait != WaitFact::Joined)
            || (self.original.facts.attach_cli_wait == WaitFact::Joined
                && self.record.facts.attach_cli_wait != WaitFact::Joined)
            || (self.original.facts.init == InitFact::Settled
                && self.record.facts.init != InitFact::Settled)
            || (self.original.facts.exact_removal_acknowledged
                && !self.record.facts.exact_removal_acknowledged)
            || (self.original.facts.exact_id_listing_empty
                && !self.record.facts.exact_id_listing_empty)
        {
            return Err(io::Error::other("immutable_original_journal_fact_changed"));
        }
        self.gate(point, false)?;
        // A TEST gate can block. Recheck the same retained lock immediately
        // before replacement; terminal persistence need not have a controller.
        let path_lock = fs::symlink_metadata(self.root.join("owner.lock"))?;
        if !path_lock.is_file()
            || (path_lock.dev(), path_lock.ino())
                != (self.record.lock.device, self.record.lock.inode)
        {
            return Err(io::Error::other("original_lock_path_replaced"));
        }
        self.record.sequence = self
            .record
            .sequence
            .checked_add(1)
            .ok_or_else(|| io::Error::other("journal_sequence_overflow"))?;
        let bytes = serde_json::to_vec(&self.record)?;
        if bytes.len() > LIMIT {
            return Err(io::Error::other("journal_limit"));
        }
        replace_file_atomically(&self.root.join("journal.json"), &bytes)?;
        self.original = self.record.clone();
        self.gate(point, true)
    }

    pub fn input_intent(&mut self, request_id: &str, bytes: &[u8]) -> io::Result<InputDecision> {
        let proposed = InputIntent {
            request_id: request_id.into(),
            bytes: bytes.len(),
            sha256: bytes_fingerprint(bytes),
        };
        if let Some(original) = self
            .record
            .inputs
            .iter()
            .find(|value| value.request_id == request_id)
        {
            return Ok(if original == &proposed {
                InputDecision::Retained
            } else {
                InputDecision::Conflict
            });
        }
        if self.record.inputs.len() >= 8
            || self
                .record
                .inputs
                .iter()
                .map(|value| value.bytes)
                .sum::<usize>()
                + bytes.len()
                > 16_384
        {
            return Ok(InputDecision::Limit);
        }
        self.record.inputs.push(proposed);
        self.commit(Point::InputIntent)?;
        Ok(InputDecision::New)
    }

    pub fn terminal(&mut self, observation: Value) -> io::Result<usize> {
        self.record.observations["live"] = observation;
        self.finish()
    }
    pub fn reconcile(&mut self, observation: Value) -> io::Result<usize> {
        if self.record.observations.get("recoveries").is_none() {
            self.record.observations["recoveries"] = json!([]);
        }
        let history = self.record.observations["recoveries"]
            .as_array_mut()
            .ok_or_else(|| io::Error::other("invalid_recovery_history"))?;
        if history.len() >= 8 {
            return Err(io::Error::other("recovery_history_limit"));
        }
        history.push(observation);
        self.finish()
    }
    fn finish(&mut self) -> io::Result<usize> {
        self.record.cutoff = true;
        self.record.terminal = true;
        // Physical cleanup already ran; terminal ACK never gates it.
        self.commit(Point::Terminal)?;
        let mut retired = 0;
        let entries = fs::read_dir(&self.root)?
            .take(35)
            .collect::<Result<Vec<_>, _>>()?;
        if entries.len() > 34 {
            return Err(io::Error::other("transient_scan_limit"));
        }
        for entry in entries {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let owned_temporary = name
                .strip_prefix(".journal.json.")
                .and_then(|name| name.strip_suffix(".tmp"))
                .and_then(|name| name.split_once('.'))
                .is_some_and(|(pid, counter)| {
                    pid.parse::<u32>().is_ok_and(|pid| pid > 0)
                        && counter.parse::<u64>().is_ok()
                        && pid.bytes().all(|byte| byte.is_ascii_digit())
                        && counter.bytes().all(|byte| byte.is_ascii_digit())
                });
            if owned_temporary {
                let metadata = fs::symlink_metadata(entry.path())?;
                if !metadata.is_file()
                    || metadata.uid() != unsafe { libc::geteuid() }
                    || metadata.nlink() != 1
                {
                    return Err(io::Error::other("unexpected_transient_identity"));
                }
                fs::remove_file(entry.path())?;
                retired += 1;
            }
        }
        Ok(retired)
    }
}
