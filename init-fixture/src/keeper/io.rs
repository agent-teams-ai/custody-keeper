//! Bounded nonblocking I/O for the closed host keeper experiment.
use custody_init_fixture::unix;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Read, Write};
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

pub struct ChildIo {
    pub child: Child,
    pub input: Option<File>,
    pub output: File,
    pub error: File,
    pub status: Option<ExitStatus>,
}

impl ChildIo {
    pub fn spawn(mut command: Command) -> io::Result<Self> {
        let (input, child_input, _) = unix::prepared_pipe(false)?;
        let (output, child_output, _) = unix::prepared_pipe(true)?;
        let (error, child_error, _) = unix::prepared_pipe(true)?;
        let child = command
            .stdin(Stdio::from(child_input))
            .stdout(Stdio::from(child_output))
            .stderr(Stdio::from(child_error))
            .process_group(0)
            .spawn()?;
        // Command owns its configured Stdio files even after spawn. Drop it
        // here, before any parent read/wait loop, so only the actual child can
        // keep these pipe ends open. Retaining Command would suppress real EOF.
        drop(command);
        Ok(Self {
            child,
            input: Some(input),
            output,
            error,
            status: None,
        })
    }
    pub fn poll(&mut self) -> io::Result<Option<ExitStatus>> {
        if self.status.is_none() {
            self.status = self.child.try_wait()?;
        }
        Ok(self.status)
    }
    /// Only the original unreaped CLI Child. This is never container release.
    pub fn kill_and_join(&mut self) -> io::Result<bool> {
        if self.poll()?.is_some() {
            return Ok(true);
        }
        self.child.kill()?;
        let until = Instant::now() + Duration::from_secs(1);
        while Instant::now() < until {
            if self.poll()?.is_some() {
                return Ok(true);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(false)
    }
}

impl Drop for ChildIo {
    fn drop(&mut self) {
        if self.status.is_none() {
            let _ = self.child.kill();
        }
    }
}

pub fn capture(command: Command, timeout: Duration) -> io::Result<(ExitStatus, Vec<u8>, Vec<u8>)> {
    let mut child = ChildIo::spawn(command)?;
    child.input.take();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let mut closed = [false, false];
    let opened = Instant::now();
    let until = opened + timeout;
    loop {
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
            return Err(capture_failure(
                error, &mut child, &out, &err, closed, opened,
            ));
        }
        if let Some(status) = child.poll()?
            && closed.iter().all(|value| *value)
        {
            return Ok((status, out, err));
        }
        if Instant::now() >= until {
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
    // Observe only the original unreaped child; no PID lookup grants custody.
    let process_stat = if status.is_none() {
        let mut bytes = Vec::new();
        File::open(format!("/proc/{}/stat", child.child.id()))
            .and_then(|file| file.take(4096).read_to_end(&mut bytes))
            .ok()
            .map(|_| String::from_utf8_lossy(&bytes).into_owned())
    } else {
        None
    };
    let elapsed = opened.elapsed().as_millis();
    let joined = child.kill_and_join();
    // Closed synthetic/empty-config TEST commands only. Excerpts have their own
    // bound and never turn truncated data into an EOF or successful release.
    io::Error::new(failure.kind(), json!({"reason":failure.to_string(),"errno":failure.raw_os_error(),
        "elapsed_ms":elapsed,"original_child_pid":child.child.id(),
        "status_before_cleanup":status.map(|value| json!({"code":value.code(),"signal":value.signal()})),
        "process_stat_before_cleanup":process_stat,"stdout_eof":closed[0],"stderr_eof":closed[1],
        "stdout_bytes":output.len(),"stderr_bytes":error.len(),
        "stdout_excerpt":String::from_utf8_lossy(&output[..output.len().min(4096)]),
        "stderr_excerpt":String::from_utf8_lossy(&error[..error.len().min(4096)]),
        "original_child_joined":joined.as_ref().is_ok_and(|value| *value),
        "join_error":joined.err().map(|value| format!("{:?}/errno:{:?}",value.kind(),value.raw_os_error()))}).to_string())
}

#[cfg(test)]
mod tests {
    use super::capture;
    use std::process::Command;
    use std::time::Duration;

    #[test]
    fn real_child_exit_and_both_pipe_eof_finish_capture() {
        let mut command = Command::new("/bin/sh");
        command
            .args(["-c", "printf 'literal-stdout'; printf 'literal-stderr' >&2"])
            .env_clear();
        let (status, output, error) = capture(command, Duration::from_millis(500))
            .expect("the original short-lived child and both actual pipe EOFs must complete");
        assert_eq!(status.code(), Some(0));
        assert_eq!(output, b"literal-stdout");
        assert_eq!(error, b"literal-stderr");
    }

    #[test]
    fn actual_running_child_timeout_retains_status_streams_and_original_join() {
        let mut command = Command::new("/bin/sh");
        command
            .args([
                "-c",
                "printf 'literal-stdout'; printf 'literal-stderr' >&2; exec /usr/bin/sleep 5",
            ])
            .env_clear();
        let error = capture(command, Duration::from_millis(500)).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
        let observation: serde_json::Value = serde_json::from_str(&error.to_string()).unwrap();
        assert_eq!(observation["reason"], "original_cli_deadline");
        assert!(observation["status_before_cleanup"].is_null());
        assert_eq!(observation["stdout_eof"], false);
        assert_eq!(observation["stderr_eof"], false);
        assert_eq!(observation["stdout_bytes"], 14);
        assert_eq!(observation["stderr_bytes"], 14);
        assert_eq!(observation["stdout_excerpt"], "literal-stdout");
        assert_eq!(observation["stderr_excerpt"], "literal-stderr");
        assert_eq!(observation["original_child_joined"], true);
        assert!(observation["join_error"].is_null());
        assert!(observation["elapsed_ms"].as_u64().unwrap() >= 500);
    }
}
