//! One original child/group, with no reconnect, retry or external resource discovery.
use crate::protocol::{
    ChildMode, GRACE_MS, INPUT_LIMIT, Launch, OUTPUT_LIMIT, Observation, WriteObservation,
};
use crate::unix;
use custody_init_fixture::clock::{self, Deadline};
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, Command, Stdio};
use std::time::Instant;

struct Input {
    bytes: Vec<u8>,
    observation: WriteObservation,
}

pub struct Owner {
    child: Option<Child>,
    launch: Option<Launch>,
    start_result: Result<(), &'static str>,
    input: Option<File>,
    output: Option<File>,
    error: Option<File>,
    accepted: Option<Instant>,
    deadline: Option<Deadline>,
    stopping: Option<Instant>,
    inputs: Vec<Input>,
    term_sent: bool,
    kill_sent: bool,
    stdout_closed: bool,
    stderr_closed: bool,
    pub observation: Observation,
}

impl Owner {
    pub fn new() -> Self {
        Self {
            child: None,
            launch: None,
            start_result: Err("not_started"),
            input: None,
            output: None,
            error: None,
            accepted: None,
            deadline: None,
            stopping: None,
            inputs: Vec::new(),
            term_sent: false,
            kill_sent: false,
            stdout_closed: false,
            stderr_closed: false,
            observation: Observation {
                kind: "native_init_observation",
                init_pid: std::process::id(),
                child_pid: None,
                launches: 0,
                start_outcome: "not_requested",
                attempt: None,
                purpose: None,
                lifetime_ms: None,
                absolute_deadline: None,
                elapsed_ms: 0,
                stdin_closed: false,
                root_reaped: false,
                root_exit_code: None,
                root_exit_signal: None,
                group_gone: false,
                stop_reason: None,
                signals_attempted: Vec::new(),
                cleanup_debt: false,
                output_delivery_incomplete: false,
                stdout_bytes: 0,
                stderr_bytes: 0,
                stdout_queued_bytes: 0,
                stderr_queued_bytes: 0,
                native_error: None,
                control_queue_peak_bytes: 0,
                pipe_capacity_bytes: 0,
                writes: Vec::new(),
            },
        }
    }

    pub fn start(
        &mut self,
        attempt: &str,
        purpose: &str,
        launch: Launch,
    ) -> Result<(), &'static str> {
        self.start_once(attempt, purpose, launch, None)
    }

    pub fn start_before(
        &mut self,
        attempt: &str,
        purpose: &str,
        launch: Launch,
        deadline: Deadline,
    ) -> Result<(), &'static str> {
        self.start_once(attempt, purpose, launch, Some(deadline))
    }

    fn start_once(
        &mut self,
        attempt: &str,
        purpose: &str,
        launch: Launch,
        deadline: Option<Deadline>,
    ) -> Result<(), &'static str> {
        if let Some(previous) = &self.launch {
            return if self.matches(attempt, purpose)
                && *previous == launch
                && self.deadline == deadline
            {
                self.start_result
            } else {
                Err("attempt_conflict")
            };
        }
        if self.stopping.is_some() {
            return Err("owner_stopped");
        }
        self.accepted = Some(Instant::now());
        self.observation.lifetime_ms = Some(launch.lifetime_ms);
        self.observation.attempt = Some(attempt.to_owned());
        self.observation.purpose = Some(purpose.to_owned());
        self.observation.absolute_deadline = deadline.clone();
        self.deadline = deadline;
        self.launch = Some(launch.clone());
        self.start_result = self.prepare_and_spawn(&launch);
        self.observation.start_outcome = match self.start_result {
            Ok(()) => "custody_established",
            Err(reason) => reason,
        };
        self.start_result
    }

    fn prepare_and_spawn(&mut self, launch: &Launch) -> Result<(), &'static str> {
        if !launch.valid() {
            return Err("invalid_configuration");
        }
        // This closed development mode uses the same original child/group owner.
        // The image, command, flags and bootstrap are not guest-selected inputs.
        let mut command = if launch.mode == ChildMode::NodeDocument {
            let mut command = Command::new("/usr/local/bin/node");
            command.args([
                "--no-addons",
                "--no-global-search-paths",
                "/fixture/node-bootstrap.mjs",
            ]);
            command
        } else {
            let executable = std::env::current_exe().map_err(|_| "executable_unavailable")?;
            let mut command = Command::new(executable);
            command.args(["--fixture-child", launch.mode.argument()]);
            command
        };
        let (input, child_input, capacity) =
            unix::prepared_pipe(false).map_err(|_| "pipe_configuration_failed")?;
        let (output, child_output, _) =
            unix::prepared_pipe(true).map_err(|_| "pipe_configuration_failed")?;
        let (error, child_error, _) =
            unix::prepared_pipe(true).map_err(|_| "pipe_configuration_failed")?;
        // Docker attach may delay delivery. The original absolute deadline is
        // checked here, after pipe preparation and immediately before spawn.
        if let Some(deadline) = &self.deadline {
            let boot = clock::boot_id().map_err(|_| "clock_identity_unavailable")?;
            let remaining = deadline
                .remaining(&boot)
                .map_err(|_| "original_deadline_refused")?;
            if remaining == 0 || remaining > 5000 {
                return Err("original_deadline_refused");
            }
        }
        let child = command
            .env_clear()
            .stdin(Stdio::from(child_input))
            .stdout(Stdio::from(child_output))
            .stderr(Stdio::from(child_error))
            .process_group(0)
            .spawn()
            .map_err(|_| "spawn_failed")?;
        self.observation.child_pid = Some(child.id());
        self.observation.launches = 1;
        self.observation.pipe_capacity_bytes = capacity;
        self.child = Some(child);
        self.input = Some(input);
        self.output = Some(output);
        self.error = Some(error);
        Ok(())
    }

    pub fn matches(&self, attempt: &str, purpose: &str) -> bool {
        self.observation.attempt.as_deref() == Some(attempt)
            && self.observation.purpose.as_deref() == Some(purpose)
    }

    pub fn write(&mut self, id: &str, bytes: Vec<u8>) -> Result<(), &'static str> {
        if let Some(input) = self
            .inputs
            .iter()
            .find(|input| input.observation.request_id == id)
        {
            return if input.bytes == bytes {
                Ok(())
            } else {
                Err("write_conflict")
            };
        }
        if self.child.is_none() || self.observation.stdin_closed || self.stopping.is_some() {
            return Err("input_closed");
        }
        if self
            .inputs
            .iter()
            .any(|input| input.observation.outcome == "pending")
        {
            return Err("input_busy");
        }
        let retained: usize = self.inputs.iter().map(|input| input.bytes.len()).sum();
        if self.inputs.len() >= 8 || bytes.len() > INPUT_LIMIT.saturating_sub(retained) {
            return Err("input_limit");
        }
        self.inputs.push(Input {
            observation: WriteObservation {
                request_id: id.to_owned(),
                requested_bytes: bytes.len(),
                pipe_written_bytes: 0,
                outcome: "pending",
                effect_outcome: "unknown",
            },
            bytes,
        });
        Ok(())
    }

    pub fn close_input(&mut self) {
        self.input.take();
        self.observation.stdin_closed = true;
        for input in &mut self.inputs {
            if input.observation.outcome == "pending" {
                input.observation.outcome = if input.observation.pipe_written_bytes == 0 {
                    "not_written"
                } else {
                    "partial"
                };
            }
        }
    }

    pub fn stop(&mut self, reason: &'static str) {
        if self.stopping.is_none() {
            self.stopping = Some(Instant::now());
            self.observation.stop_reason = Some(reason);
            self.close_input();
        }
    }

    pub fn report(&mut self) -> Observation {
        self.observation.elapsed_ms = self
            .accepted
            .map_or(0, |at| at.elapsed().as_millis() as u64);
        self.observation.writes = self
            .inputs
            .iter()
            .map(|input| input.observation.clone())
            .collect();
        self.observation.clone()
    }

    pub fn write_pending(&mut self) {
        let Some(input) = self
            .inputs
            .iter_mut()
            .find(|input| input.observation.outcome == "pending")
        else {
            return;
        };
        let Some(pipe) = self.input.as_mut() else {
            return;
        };
        let remaining = &input.bytes[input.observation.pipe_written_bytes..];
        match pipe.write(&remaining[..remaining.len().min(512)]) {
            Ok(0) => self.stop("input_write_failed"),
            Ok(count) => {
                input.observation.pipe_written_bytes += count;
                if input.observation.pipe_written_bytes == input.bytes.len() {
                    input.observation.outcome = "pipe_written";
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) => {}
            Err(_) => self.stop("input_write_failed"),
        }
    }

    pub fn read_output(
        &mut self,
        stdout: bool,
        allow_delivery: bool,
    ) -> io::Result<Option<Vec<u8>>> {
        let count = if stdout {
            self.observation.stdout_bytes
        } else {
            self.observation.stderr_bytes
        };
        if (!allow_delivery || count >= OUTPUT_LIMIT) && !self.kill_sent {
            return Ok(None);
        }
        let mut buffer = [0_u8; 512];
        let read_limit = if self.kill_sent {
            buffer.len()
        } else {
            buffer.len().min(OUTPUT_LIMIT - count)
        };
        let result = if stdout {
            let Some(pipe) = self.output.as_mut() else {
                return Ok(None);
            };
            pipe.read(&mut buffer[..read_limit])
        } else {
            let Some(pipe) = self.error.as_mut() else {
                return Ok(None);
            };
            pipe.read(&mut buffer[..read_limit])
        };
        match result {
            Ok(0) => {
                if stdout {
                    self.output.take();
                    self.stdout_closed = true;
                } else {
                    self.error.take();
                    self.stderr_closed = true;
                }
                Ok(None)
            }
            Ok(size) => {
                if stdout {
                    self.observation.stdout_bytes += size;
                } else {
                    self.observation.stderr_bytes += size;
                }
                let retain = allow_delivery && count + size <= OUTPUT_LIMIT;
                if retain {
                    if stdout {
                        self.observation.stdout_queued_bytes += size;
                    } else {
                        self.observation.stderr_queued_bytes += size;
                    }
                }
                if !retain {
                    self.observation.output_delivery_incomplete = true;
                }
                if count + size >= OUTPUT_LIMIT {
                    self.stop("output_limit");
                }
                Ok(retain.then(|| buffer[..size].to_vec()))
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                Ok(None)
            }
            Err(error) => {
                self.stop("output_read_failed");
                Err(error)
            }
        }
    }

    pub fn tick(&mut self) -> io::Result<bool> {
        let Some(pid) = self.observation.child_pid else {
            return Ok(self.stopping.is_some());
        };
        let expired = match &self.deadline {
            Some(deadline) => clock::now_ms()? >= deadline.expires_ms,
            None => self
                .accepted
                .zip(self.launch.as_ref())
                .is_some_and(|(accepted, launch)| {
                    accepted.elapsed().as_millis() >= u128::from(launch.lifetime_ms)
                }),
        };
        if expired {
            self.stop("deadline");
        }
        if self.stopping.is_none() && unix::exited_without_reaping(pid)? {
            self.stop("child_exit");
        }
        let Some(stopping) = self.stopping else {
            return Ok(false);
        };
        let elapsed = stopping.elapsed().as_millis();
        let cleanup = self
            .launch
            .as_ref()
            .map_or(1000, |launch| launch.cleanup_ms);
        if elapsed >= u128::from(cleanup) {
            self.observation.cleanup_debt = !(self.observation.root_reaped
                && self.observation.group_gone
                && self.stdout_closed
                && self.stderr_closed);
            return Ok(true);
        }
        // Keep the original child unreaped until the last group signal. Its PID
        // cannot be reused as an unrelated process-group identity in this interval.
        if elapsed >= u128::from(GRACE_MS) && !self.term_sent {
            unix::signal_original_group(pid, libc::SIGTERM)?;
            self.term_sent = true;
            self.observation.signals_attempted.push("SIGTERM");
        }
        if elapsed >= u128::from(GRACE_MS * 2) && !self.kill_sent {
            unix::signal_original_group(pid, libc::SIGKILL)?;
            self.kill_sent = true;
            self.observation.signals_attempted.push("SIGKILL");
        }
        if self.kill_sent
            && !self.observation.root_reaped
            && let Some(status) = self
                .child
                .as_mut()
                .expect("original child retained")
                .try_wait()?
        {
            self.observation.root_reaped = true;
            self.observation.root_exit_code = status.code();
            self.observation.root_exit_signal = status.signal();
        }
        if self.observation.root_reaped {
            self.observation.group_gone = !unix::group_exists(pid)?;
        }
        Ok(self.observation.root_reaped
            && self.observation.group_gone
            && self.stdout_closed
            && self.stderr_closed)
    }

    pub fn has_child(&self) -> bool {
        self.child.is_some()
    }
}
