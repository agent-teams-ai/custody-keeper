//! Bounded nonblocking I/O for the closed host keeper experiment.
use custody_init_fixture::unix;
use serde_json::Value;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::unix::process::CommandExt;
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
    let until = Instant::now() + timeout;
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
            child.kill_and_join()?;
            return Err(error);
        }
        if let Some(status) = child.poll()?
            && closed.iter().all(|value| *value)
        {
            return Ok((status, out, err));
        }
        if Instant::now() >= until {
            child.kill_and_join()?;
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "original_cli_deadline",
            ));
        }
        std::thread::sleep(Duration::from_millis(2));
    }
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
}
