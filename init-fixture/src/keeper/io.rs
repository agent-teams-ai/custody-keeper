//! Bounded nonblocking I/O for the closed host keeper experiment.
use custody_init_fixture::unix;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

pub const FRAME_LIMIT: usize = 64 * 1024;
pub const FRONT_LIMIT: usize = 16 * 1024;

pub fn transient(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
    )
}

pub struct Queue {
    frames: VecDeque<(Vec<u8>, usize)>,
    bytes: usize,
    limit: usize,
    pub peak: usize,
    pub written: u64,
}

impl Queue {
    pub fn new(limit: usize) -> Self {
        Self {
            frames: VecDeque::new(),
            bytes: 0,
            limit,
            peak: 0,
            written: 0,
        }
    }
    pub fn json(&mut self, value: &Value) -> io::Result<()> {
        let mut bytes = serde_json::to_vec(value)?;
        bytes.push(b'\n');
        if bytes.len() > self.limit.saturating_sub(self.bytes) {
            return Err(io::Error::other("bounded_queue_full"));
        }
        self.bytes += bytes.len();
        self.peak = self.peak.max(self.bytes);
        self.frames.push_back((bytes, 0));
        Ok(())
    }
    pub fn flush(&mut self, writer: &mut impl Write) -> io::Result<()> {
        if let Some((bytes, offset)) = self.frames.front_mut() {
            let end = bytes.len().min(*offset + 4096);
            match writer.write(&bytes[*offset..end]) {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
                Ok(count) => {
                    *offset += count;
                    self.written += count as u64;
                    if *offset == bytes.len() {
                        self.bytes -= bytes.len();
                        self.frames.pop_front();
                    }
                }
                Err(error) if transient(&error) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
    pub fn pending(&self) -> bool {
        !self.frames.is_empty()
    }
}

#[derive(Default)]
pub struct Lines {
    bytes: Vec<u8>,
    pub eof: bool,
    pub total: u64,
    pub peak: usize,
}

impl Lines {
    /// At most one bounded read and one frame per owner tick.
    pub fn next(&mut self, reader: &mut impl Read) -> io::Result<Option<Value>> {
        self.next_with_limit(reader, 4096)
    }
    pub fn next_with_limit(
        &mut self,
        reader: &mut impl Read,
        limit: usize,
    ) -> io::Result<Option<Value>> {
        if !self.eof && !self.bytes.contains(&b'\n') {
            let mut bytes = [0; 4096];
            match reader.read(&mut bytes[..limit.min(4096)]) {
                Ok(0) => self.eof = true,
                Ok(count) => {
                    if count > FRAME_LIMIT.saturating_sub(self.bytes.len()) {
                        return Err(io::Error::other("frame_limit"));
                    }
                    self.bytes.extend_from_slice(&bytes[..count]);
                    self.total += count as u64;
                    self.peak = self.peak.max(self.bytes.len());
                }
                Err(error) if transient(&error) => {}
                Err(error) => return Err(error),
            }
        }
        if let Some(end) = self.bytes.iter().position(|byte| *byte == b'\n') {
            let bytes: Vec<_> = self.bytes.drain(..=end).collect();
            return serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(io::Error::from);
        }
        if self.eof && !self.bytes.is_empty() {
            return Err(io::Error::other("incomplete_frame"));
        }
        Ok(None)
    }
}

const RIGHTS_SIZE: usize =
    unsafe { libc::CMSG_SPACE(std::mem::size_of::<RawFd>() as u32) } as usize;
#[repr(C)]
union Rights {
    _alignment: libc::cmsghdr,
    bytes: [u8; RIGHTS_SIZE],
}

pub(super) fn pidfd_channel() -> io::Result<(OwnedFd, OwnedFd)> {
    let mut raw = [-1; 2];
    if unsafe {
        libc::socketpair(
            libc::AF_UNIX,
            libc::SOCK_DGRAM | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK,
            0,
            raw.as_mut_ptr(),
        )
    } < 0
    {
        return Err(io::Error::last_os_error());
    }
    let receiver = unsafe { OwnedFd::from_raw_fd(raw[0]) };
    let sender = unsafe { OwnedFd::from_raw_fd(raw[1]) };
    // Standard-stream remapping in Command must not overwrite either end.
    if raw.iter().any(|fd| *fd < 3) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "private_pidfd_channel_required",
        ));
    }
    Ok((receiver, sender))
}

/// Runs only after fork, before exec. Keep the entire path allocation-free.
fn prepare_original_child(sender: RawFd, parent: libc::pid_t) -> io::Result<()> {
    if unsafe {
        libc::prctl(
            libc::PR_SET_PDEATHSIG,
            libc::SIGKILL as libc::c_ulong,
            0 as libc::c_ulong,
            0 as libc::c_ulong,
            0 as libc::c_ulong,
        )
    } < 0
    {
        return Err(io::Error::last_os_error());
    }
    // Parent may have died before PR_SET_PDEATHSIG was installed. Compare to
    // the value captured in the keeper before fork, not a new child-side value.
    if unsafe { libc::getppid() } != parent {
        return Err(io::Error::from_raw_os_error(libc::ESRCH));
    }
    let raw = unsafe { libc::syscall(libc::SYS_pidfd_open, libc::getpid(), 0) };
    if raw < 0 {
        return Err(io::Error::last_os_error());
    }
    let fd = raw as RawFd;
    let mut byte = 1_u8;
    let mut vector = libc::iovec {
        iov_base: std::ptr::from_mut(&mut byte).cast(),
        iov_len: 1,
    };
    let mut rights = Rights {
        bytes: [0; RIGHTS_SIZE],
    };
    let mut message: libc::msghdr = unsafe { std::mem::zeroed() };
    message.msg_iov = &mut vector;
    message.msg_iovlen = 1;
    message.msg_control = std::ptr::from_mut(&mut rights).cast();
    message.msg_controllen = RIGHTS_SIZE;
    // SAFETY: the union has cmsghdr alignment and CMSG_SPACE(sizeof(fd)) bytes.
    // This private datagram carries exactly one kernel-created self pidfd.
    let count = unsafe {
        let header = libc::CMSG_FIRSTHDR(&message);
        (*header).cmsg_level = libc::SOL_SOCKET;
        (*header).cmsg_type = libc::SCM_RIGHTS;
        (*header).cmsg_len = libc::CMSG_LEN(std::mem::size_of::<RawFd>() as u32) as usize;
        std::ptr::write_unaligned(libc::CMSG_DATA(header).cast::<RawFd>(), fd);
        libc::sendmsg(sender, &message, libc::MSG_DONTWAIT | libc::MSG_NOSIGNAL)
    };
    let error = if count < 0 {
        Some(io::Error::last_os_error())
    } else if count != 1 {
        Some(io::Error::from_raw_os_error(libc::EIO))
    } else {
        None
    };
    // sendmsg duplicates this reference into the message. Neither this self fd
    // nor either channel endpoint survives a successful exec.
    unsafe { libc::close(fd) };
    error.map_or(Ok(()), Err)
}

pub(super) fn receive_original_pidfd(receiver: RawFd) -> io::Result<OwnedFd> {
    let mut byte = 0_u8;
    let mut vector = libc::iovec {
        iov_base: std::ptr::from_mut(&mut byte).cast(),
        iov_len: 1,
    };
    let mut rights = Rights {
        bytes: [0; RIGHTS_SIZE],
    };
    let mut message: libc::msghdr = unsafe { std::mem::zeroed() };
    message.msg_iov = &mut vector;
    message.msg_iovlen = 1;
    message.msg_control = std::ptr::from_mut(&mut rights).cast();
    message.msg_controllen = RIGHTS_SIZE;
    let count = unsafe {
        libc::recvmsg(
            receiver,
            &mut message,
            libc::MSG_DONTWAIT | libc::MSG_CMSG_CLOEXEC,
        )
    };
    if count < 0 {
        return Err(io::Error::last_os_error());
    }
    let mut received = None;
    let mut descriptor_count = 0;
    let mut unexpected = false;
    // Even a rejected/truncated message can install descriptors. Own every
    // returned SCM_RIGHTS fd before validation, closing all extras immediately.
    // The kernel closes rights that do not fit in this fixed control buffer.
    unsafe {
        let mut header = libc::CMSG_FIRSTHDR(&message);
        while !header.is_null() {
            let empty_length = libc::CMSG_LEN(0) as usize;
            if (*header).cmsg_level == libc::SOL_SOCKET
                && (*header).cmsg_type == libc::SCM_RIGHTS
                && (*header).cmsg_len >= empty_length
            {
                let bytes = (*header).cmsg_len - empty_length;
                unexpected |= !bytes.is_multiple_of(std::mem::size_of::<RawFd>());
                for index in 0..bytes / std::mem::size_of::<RawFd>() {
                    let raw = std::ptr::read_unaligned(
                        libc::CMSG_DATA(header).cast::<RawFd>().add(index),
                    );
                    let owned = OwnedFd::from_raw_fd(raw);
                    descriptor_count += 1;
                    if descriptor_count == 1 {
                        received = Some(owned);
                    }
                }
            } else {
                unexpected = true;
            }
            header = libc::CMSG_NXTHDR(&message, header);
        }
    }
    if count != 1
        || byte != 1
        || message.msg_flags & (libc::MSG_TRUNC | libc::MSG_CTRUNC) != 0
        || unexpected
        || descriptor_count != 1
    {
        return Err(io::Error::from_raw_os_error(libc::EPROTO));
    }
    received.ok_or_else(|| io::Error::from_raw_os_error(libc::EPROTO))
}

pub struct ChildIo {
    pub child: Child,
    pub input: Option<File>,
    pub output: File,
    pub error: File,
    pub status: Option<ExitStatus>,
    pidfd: OwnedFd,
    pub(super) exit_observed: bool,
    wait_error: Option<i32>,
}

impl ChildIo {
    pub fn spawn(mut command: Command) -> io::Result<Self> {
        // PDEATHSIG follows the creating thread, not the process as a whole.
        // This closed keeper uses its lifetime main thread for every child.
        let parent = unsafe { libc::getpid() };
        if unsafe { libc::syscall(libc::SYS_gettid) } != libc::c_long::from(parent) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "keeper_child_requires_lifetime_main_thread",
            ));
        }
        let (receiver, sender) = pidfd_channel()?;
        let receiver_raw = receiver.as_raw_fd();
        let (input, child_input, _) = unix::prepared_pipe(false)?;
        let (output, child_output, _) = unix::prepared_pipe(true)?;
        let (error, child_error, _) = unix::prepared_pipe(true)?;
        // SAFETY: the callback uses only fixed stack storage and nonblocking
        // syscalls, with no allocations, locks, logging or environment reads.
        // The private sender and the received pidfd are never inherited by exec.
        unsafe {
            command.pre_exec(move || {
                libc::close(receiver_raw);
                prepare_original_child(sender.as_raw_fd(), parent)
            });
        }
        let spawned = command
            .stdin(Stdio::from(child_input))
            .stdout(Stdio::from(child_output))
            .stderr(Stdio::from(child_error))
            .process_group(0)
            .spawn();
        // Command owns its configured Stdio files even after spawn. Drop it
        // here, before any parent read/wait loop, so only the actual child can
        // keep these pipe ends open. Retaining Command would suppress real EOF.
        drop(command);
        let child = spawned?;
        // The child sent its own pidfd before exec. A numeric PID lookup after
        // spawn could instead bind a reused PID if another reaper intervened.
        let pidfd = receive_original_pidfd(receiver.as_raw_fd()).map_err(|failure| {
            // No fallback PID kill or invented wait. Main-thread exit retains
            // the installed parent-death signal; this failed handoff is debt.
            io::Error::new(
                failure.kind(),
                json!({"reason":"original_pidfd_handoff_failed",
                "errno":failure.raw_os_error(),"original_child_pid":child.id(),
                "original_child_joined":false,"cleanup_debt":true})
                .to_string(),
            )
        })?;
        drop(receiver);
        Ok(Self {
            child,
            input: Some(input),
            output,
            error,
            status: None,
            pidfd,
            exit_observed: false,
            wait_error: None,
        })
    }

    /// Descriptor readiness is an exit observation, never a successful wait.
    pub(super) fn observe_exit(&mut self) -> io::Result<bool> {
        let mut descriptor = libc::pollfd {
            fd: self.pidfd.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        if unsafe { libc::poll(&mut descriptor, 1, 0) } < 0 {
            return Err(io::Error::last_os_error());
        }
        if descriptor.revents & (libc::POLLNVAL | libc::POLLERR) != 0 {
            return Err(io::Error::from_raw_os_error(libc::EBADF));
        }
        self.exit_observed |= descriptor.revents & (libc::POLLIN | libc::POLLHUP) != 0;
        Ok(self.exit_observed)
    }

    pub fn poll(&mut self) -> io::Result<Option<ExitStatus>> {
        if self.status.is_some() {
            return Ok(self.status);
        }
        self.observe_exit()?;
        if let Some(error) = self.wait_error {
            return Err(io::Error::from_raw_os_error(error));
        }
        let mut information: libc::siginfo_t = unsafe { std::mem::zeroed() };
        let result = unsafe {
            libc::waitid(
                libc::P_PIDFD,
                self.pidfd.as_raw_fd() as libc::id_t,
                &mut information,
                libc::WEXITED | libc::WNOHANG,
            )
        };
        if result < 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::EINTR) {
                // In particular, ECHILD cannot later become a successful join
                // merely because the original pidfd is readable or hung up.
                self.wait_error = error.raw_os_error();
            }
            return Err(error);
        }
        let pid = unsafe { information.si_pid() };
        if pid == 0 {
            return Ok(None);
        }
        let value = unsafe { information.si_status() };
        let status = match information.si_code {
            libc::CLD_EXITED => Some(value << 8),
            libc::CLD_KILLED => Some(value),
            libc::CLD_DUMPED => Some(value | 0x80),
            _ => None,
        };
        if pid != self.child.id() as libc::pid_t
            || information.si_signo != libc::SIGCHLD
            || status.is_none()
        {
            self.wait_error = Some(libc::EPROTO);
            return Err(io::Error::from_raw_os_error(libc::EPROTO));
        }
        self.status = status.map(ExitStatus::from_raw);
        // The original wait itself proves exit, including a child that exited
        // after the preceding zero-timeout descriptor observation.
        self.exit_observed = true;
        Ok(self.status)
    }

    pub(super) fn signal(&self, signal: i32) -> io::Result<()> {
        if unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                self.pidfd.as_raw_fd(),
                signal,
                std::ptr::null::<libc::siginfo_t>(),
                0,
            )
        } < 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// Signal only the retained original pidfd; wait separately through that
    /// same handle. This never proves container release or restores lost wait.
    pub fn kill_and_join(&mut self) -> io::Result<bool> {
        let observed = self.poll();
        if observed.as_ref().is_ok_and(Option::is_some) {
            return Ok(true);
        }
        let mut failure = observed.err();
        if let Err(error) = self.signal(libc::SIGKILL)
            && error.raw_os_error() != Some(libc::ESRCH)
            && failure.is_none()
        {
            failure = Some(error);
        }
        let until = Instant::now() + Duration::from_secs(1);
        while Instant::now() < until {
            match self.poll() {
                Ok(Some(_)) => return Ok(true),
                Ok(None) => {}
                Err(error) => {
                    if self.wait_error.is_some() {
                        return Err(error);
                    }
                    if failure.is_none() {
                        failure = Some(error);
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        failure.map_or(Ok(false), Err)
    }
}

impl Drop for ChildIo {
    fn drop(&mut self) {
        if self.status.is_none() {
            // No numeric PID fallback, blocking wait or cleanup-success claim.
            let _ = self.signal(libc::SIGKILL);
        }
    }
}

#[derive(Clone, Copy)]
pub enum CaptureEvent {
    Poll,
    Cutoff,
}

pub fn capture(command: Command, timeout: Duration) -> io::Result<(ExitStatus, Vec<u8>, Vec<u8>)> {
    let mut child = ChildIo::spawn(command)?;
    child.input.take();
    let opened = Instant::now();
    capture_owned(child, opened, opened + timeout, |_| Ok(()))
}

/// Create alone selects an absolute limit before spawn. Neither progress nor
/// controller input renews it; the original owner also checks before success.
pub fn capture_until(
    command: Command,
    opened: Instant,
    until: Instant,
    mut authorize: impl FnMut(CaptureEvent) -> io::Result<()>,
) -> io::Result<(ExitStatus, Vec<u8>, Vec<u8>)> {
    let mut check = |event| {
        authorize(event)?;
        if matches!(event, CaptureEvent::Poll) && Instant::now() >= until {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "original_cli_deadline",
            ));
        }
        Ok(())
    };
    if let Err(error) = check(CaptureEvent::Poll) {
        let _ = check(CaptureEvent::Cutoff);
        return Err(error);
    }
    let child = match ChildIo::spawn(command) {
        Ok(child) => child,
        Err(error) => {
            let _ = check(CaptureEvent::Cutoff);
            return Err(error);
        }
    };
    capture_owned(child, opened, until, check)
}

fn capture_owned(
    mut child: ChildIo,
    opened: Instant,
    until: Instant,
    mut authorize: impl FnMut(CaptureEvent) -> io::Result<()>,
) -> io::Result<(ExitStatus, Vec<u8>, Vec<u8>)> {
    child.input.take();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let mut closed = [false, false];
    loop {
        if let Err(error) = authorize(CaptureEvent::Poll) {
            let _ = authorize(CaptureEvent::Cutoff);
            return Err(capture_failure(
                error, &mut child, &out, &err, closed, opened,
            ));
        }
        let mut failure = None;
        for (i, (file, bytes)) in [(&mut child.output, &mut out), (&mut child.error, &mut err)]
            .into_iter()
            .enumerate()
        {
            let mut chunk = [0; 4096];
            if !closed[i] {
                match file.read(&mut chunk) {
                    Ok(0) => closed[i] = true,
                    Ok(count) if count <= FRAME_LIMIT.saturating_sub(bytes.len()) => {
                        bytes.extend_from_slice(&chunk[..count])
                    }
                    Ok(_) => failure = Some(io::Error::other("cli_output_limit")),
                    Err(error) if transient(&error) => {}
                    Err(error) => failure = Some(error),
                }
            }
        }
        if let Some(error) = failure {
            let _ = authorize(CaptureEvent::Cutoff);
            return Err(capture_failure(
                error, &mut child, &out, &err, closed, opened,
            ));
        }
        match child.poll() {
            Ok(Some(status)) if closed.iter().all(|value| *value) => {
                if let Err(error) = authorize(CaptureEvent::Poll) {
                    let _ = authorize(CaptureEvent::Cutoff);
                    return Err(capture_failure(
                        error, &mut child, &out, &err, closed, opened,
                    ));
                }
                return Ok((status, out, err));
            }
            Ok(_) => {}
            Err(error) => {
                let _ = authorize(CaptureEvent::Cutoff);
                return Err(capture_failure(
                    error, &mut child, &out, &err, closed, opened,
                ));
            }
        }
        if Instant::now() >= until {
            let _ = authorize(CaptureEvent::Cutoff);
            return Err(capture_failure(
                io::Error::new(io::ErrorKind::TimedOut, "original_cli_deadline"),
                &mut child,
                &out,
                &err,
                closed,
                opened,
            ));
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn capture_failure(
    failure: io::Error,
    child: &mut ChildIo,
    output: &[u8],
    error: &[u8],
    closed: [bool; 2],
    opened: Instant,
) -> io::Error {
    let status = child.status;
    let exit_observed = child.exit_observed;
    let wait_error = child.wait_error;
    let elapsed = opened.elapsed().as_millis();
    let joined = child.kill_and_join();
    // Closed synthetic/empty-config TEST commands only. Excerpts have their own
    // bound and never turn truncated data into an EOF or successful release.
    io::Error::new(failure.kind(), json!({"reason":failure.to_string(),"errno":failure.raw_os_error(),
        "elapsed_ms":elapsed,"original_child_pid":child.child.id(),
        "status_before_cleanup":status.map(|value| json!({"code":value.code(),"signal":value.signal()})),
        "original_handle":"child_self_pidfd_before_exec",
        "original_exit_observed_before_cleanup":exit_observed,"original_wait_error_before_cleanup":wait_error,
        "process_stat_before_cleanup":null,"process_stat_unavailable_reason":"numeric_pid_lookup_not_original_identity",
        "stdout_eof":closed[0],"stderr_eof":closed[1],
        "stdout_bytes":output.len(),"stderr_bytes":error.len(),
        "stdout_excerpt":String::from_utf8_lossy(&output[..output.len().min(4096)]),
        "stderr_excerpt":String::from_utf8_lossy(&error[..error.len().min(4096)]),
        "original_child_joined":joined.as_ref().is_ok_and(|value| *value),
        "join_error":joined.err().map(|value| format!("{:?}/errno:{:?}",value.kind(),value.raw_os_error()))}).to_string())
}
