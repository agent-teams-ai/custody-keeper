//! Disposable native-owner acceptance subject, not a production init API.
#![cfg(target_os = "linux")]
mod owner;
mod synthetic;

use custody_init_fixture::{control::Control, protocol, unix};
use owner::Owner;
use protocol::{Command, FRAME_LIMIT, QUEUE_LIMIT, Request};
use serde_json::json;
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

struct Frame {
    bytes: Vec<u8>,
    offset: usize,
    hello: Option<u16>,
}

#[derive(Default)]
struct Output {
    frames: VecDeque<Frame>,
    bytes: usize,
}

impl Output {
    fn push(&mut self, bytes: Vec<u8>, hello: Option<u16>) -> io::Result<()> {
        if bytes.len() > QUEUE_LIMIT.saturating_sub(self.bytes) {
            return Err(io::Error::other("control_queue_limit"));
        }
        self.bytes += bytes.len();
        self.frames.push_back(Frame {
            bytes,
            offset: 0,
            hello,
        });
        Ok(())
    }

    fn json(&mut self, value: &serde_json::Value) -> io::Result<()> {
        let mut bytes = serde_json::to_vec(value)?;
        bytes.push(b'\n');
        self.push(bytes, None)
    }

    // A short write is progress within the original frame. In particular the
    // hello barrier is released only by the last successfully written byte.
    fn flush_one(&mut self, writer: &mut impl Write) -> io::Result<Option<u16>> {
        let Some(frame) = self.frames.front_mut() else {
            return Ok(None);
        };
        match writer.write(&frame.bytes[frame.offset..]) {
            Ok(0) => Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "control peer closed",
            )),
            Ok(count) => {
                frame.offset += count;
                if frame.offset == frame.bytes.len() {
                    self.bytes -= frame.bytes.len();
                    Ok(self.frames.pop_front().and_then(|frame| frame.hello))
                } else {
                    Ok(None)
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }
}

enum Phase {
    Hello,
    Ack,
    Ready(u16),
    Rejected,
}

fn request(
    frame: &[u8],
    version: u16,
    owner: &mut Owner,
    output: &mut Output,
    docker_stdio: bool,
) -> io::Result<()> {
    let request = match serde_json::from_slice::<Request>(frame) {
        Ok(request) => request,
        Err(_) => return output.json(&json!({"kind":"refused","reason":"invalid_request"})),
    };
    let result = if request.protocol_version != version {
        Err("connection_version_mismatch")
    } else if !protocol::valid_key(&request.request_id)
        || !protocol::valid_key(&request.attempt)
        || request.purpose != "synthetic-workload"
    {
        Err("invalid_identity")
    } else if let Command::Start { launch } = request.body {
        if docker_stdio {
            Err("absolute_deadline_required")
        } else if launch.mode == protocol::ChildMode::NodeDocument {
            Err("node_document_requires_docker_test_carrier")
        } else {
            owner.start(&request.attempt, &request.purpose, launch)
        }
    } else if let Command::StartBefore { launch, deadline } = request.body {
        if docker_stdio {
            owner.start_before(&request.attempt, &request.purpose, launch, deadline)
        } else {
            Err("docker_test_carrier_required")
        }
    } else if !owner.matches(&request.attempt, &request.purpose) {
        Err("attempt_mismatch")
    } else {
        match request.body {
            Command::Write { bytes_hex } => match protocol::decode_hex(&bytes_hex) {
                Some(bytes) => owner.write(&request.request_id, bytes),
                None => Err("invalid_or_oversized_input"),
            },
            Command::CloseInput => {
                owner.close_input();
                Ok(())
            }
            Command::Stop => {
                owner.stop("requested");
                Ok(())
            }
            Command::Query => Ok(()),
            Command::Start { .. } | Command::StartBefore { .. } => {
                unreachable!("start handled before owner match")
            }
        }
    };
    // This is a custody/write observation. It never acknowledges provider effect
    // or delivery of this response to the controller.
    output.json(&json!({"kind":"result","request_id":request.request_id,
        "result":match result { Ok(()) => "ok", Err(reason) => reason },
        "observation":owner.report()}))
}

fn record_error(owner: &mut Owner, error: &io::Error) {
    if owner.observation.native_error.is_none() {
        owner.observation.native_error = Some(format!(
            "{:?}/errno:{:?}",
            error.kind(),
            error.raw_os_error()
        ));
    }
    owner.stop("native_error");
}

fn serve(mut control: Control, owner: &mut Owner) -> io::Result<()> {
    let docker_stdio = matches!(control, Control::DockerStdio { .. });
    let mut phase = Phase::Hello;
    let mut input = Vec::new();
    let mut output = Output::default();
    let mut connected = true;
    let opened = Instant::now();
    loop {
        // Apply an expired accepted deadline before another request can submit
        // bytes. All subsequent I/O is nonblocking and bounded per iteration.
        match owner.tick() {
            Ok(true) => {
                owner.observation.output_delivery_incomplete |= !output.frames.is_empty();
                return Ok(());
            }
            Ok(false) => {}
            Err(error) => record_error(owner, &error),
        }
        if connected {
            match output.flush_one(&mut control) {
                Ok(Some(version)) => phase = Phase::Ready(version),
                Ok(None) => {}
                Err(_) => {
                    connected = false;
                    owner.observation.output_delivery_incomplete = true;
                    owner.stop("peer_loss");
                }
            }
        }
        if !owner.has_child() && opened.elapsed() >= Duration::from_secs(2) {
            owner.stop("launch_timeout");
        }
        if connected
            && !matches!(phase, Phase::Ack | Phase::Rejected)
            && output.bytes <= QUEUE_LIMIT - 4096
        {
            if !input.contains(&b'\n') {
                let mut bytes = [0; 4096];
                match control.read(&mut bytes) {
                    Ok(0) => {
                        connected = false;
                        owner.observation.output_delivery_incomplete = true;
                        owner.stop("peer_loss");
                    }
                    Ok(count) if input.len() + count <= FRAME_LIMIT => {
                        input.extend_from_slice(&bytes[..count])
                    }
                    Ok(_) => {
                        owner.stop("frame_limit");
                        phase = Phase::Rejected;
                    }
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                        ) => {}
                    Err(_) => {
                        connected = false;
                        owner.observation.output_delivery_incomplete = true;
                        owner.stop("peer_loss");
                    }
                }
            }
            if let Some(end) = input.iter().position(|byte| *byte == b'\n') {
                let frame: Vec<_> = input.drain(..=end).collect();
                match phase {
                    Phase::Hello => {
                        match boundary_protocol::decode_client_hello(&frame).and_then(|hello| {
                            boundary_protocol::negotiate_protocol(&hello)
                                .map(|version| (hello, version))
                        }) {
                            Ok((hello, version)) => {
                                let mut ack =
                                    boundary_protocol::encode_server_hello_ack(&hello, version)
                                        .map_err(|_| io::Error::other("hello encoding failed"))?;
                                ack.push(b'\n');
                                output.push(ack, Some(version.version()))?;
                                phase = Phase::Ack;
                            }
                            Err(error) => {
                                let mut rejection =
                                    boundary_protocol::encode_server_hello_rejection(&error)
                                        .map_err(|_| {
                                            io::Error::other("rejection encoding failed")
                                        })?;
                                rejection.push(b'\n');
                                output.push(rejection, None)?;
                                phase = Phase::Rejected;
                            }
                        }
                    }
                    Phase::Ready(version) => {
                        if let Err(error) =
                            request(&frame, version, owner, &mut output, docker_stdio)
                        {
                            record_error(owner, &error);
                        }
                    }
                    Phase::Ack | Phase::Rejected => {}
                }
            }
        }
        if matches!(phase, Phase::Rejected) && output.frames.is_empty() {
            owner.stop("protocol_refused");
        }
        owner.write_pending();
        for stdout in [true, false] {
            let allow = connected && output.bytes <= QUEUE_LIMIT - 4096;
            match owner.read_output(stdout, allow) {
                Ok(Some(bytes)) => {
                    if let Err(error) = output.json(&json!({"kind":"output",
                        "stream":if stdout {"stdout"} else {"stderr"}, "bytes_hex":protocol::encode_hex(&bytes)})) {
                        record_error(owner, &error);
                    }
                }
                Ok(None) => {},
                Err(error) => record_error(owner, &error),
            }
        }
        owner.observation.control_queue_peak_bytes =
            owner.observation.control_queue_peak_bytes.max(output.bytes);
        match owner.tick() {
            Ok(true) => {
                owner.observation.output_delivery_incomplete |= !output.frames.is_empty();
                return Ok(());
            }
            Ok(false) => {}
            Err(error) => record_error(owner, &error),
        }
        if let Err(error) = control.pause() {
            record_error(owner, &error);
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [flag, mode] = args.as_slice()
        && flag == "--fixture-child"
    {
        if synthetic::run(mode).is_err() {
            std::process::exit(3);
        }
        return;
    }
    let mut owner = Owner::new();
    let result = (|| -> io::Result<()> {
        let docker_stdio = args == ["--docker-stdio-test"];
        if args != ["--control-fd", "3"] && !docker_stdio {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected inherited control fd 3",
            ));
        }
        let parent = unsafe { libc::getppid() };
        let comm = std::fs::read_to_string(format!("/proc/{parent}/comm"))?;
        if !matches!(comm.trim(), "tini" | "docker-init") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "fixture must run under Tini",
            ));
        }
        let control = if docker_stdio {
            Control::docker_stdio()?
        } else {
            Control::inherited(3)?
        };
        // One bounded TEST observation of this process, before any launch. It
        // grants no child readiness or control authority to stdout's reader.
        let observation = if docker_stdio {
            json!({"kind":"native_init_process","init_pid":std::process::id(),"clock":"CLOCK_MONOTONIC",
                "boot_id":custody_init_fixture::clock::boot_id()?,"time_namespace":custody_init_fixture::clock::time_namespace()?})
        } else {
            json!({"kind":"native_init_process","init_pid":std::process::id()})
        };
        if docker_stdio {
            eprintln!("{observation}");
        } else {
            println!("{observation}");
            io::stdout().flush()?;
        }
        serve(control, &mut owner)
    })();
    if let Err(error) = &result {
        record_error(&mut owner, error);
    }
    let report = owner.report();
    eprintln!(
        "{}",
        serde_json::to_string(&report).expect("bounded observation serializes")
    );
    if report.cleanup_debt || result.is_err() {
        std::process::exit(2);
    }
}

#[cfg(test)]
mod tests {
    use super::Output;
    use std::io::{self, Write};

    struct ShortWriter {
        bytes: Vec<u8>,
        blocked: bool,
        closed: bool,
    }
    impl Write for ShortWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.closed {
                return Err(io::Error::new(io::ErrorKind::BrokenPipe, "lost"));
            }
            if self.blocked {
                return Err(io::Error::from(io::ErrorKind::WouldBlock));
            }
            self.bytes.push(bytes[0]);
            Ok(1)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn hello_short_write_and_failure_never_release_the_barrier_early() {
        let mut output = Output::default();
        output.push(b"ack\n".to_vec(), Some(2)).unwrap();
        let mut writer = ShortWriter {
            bytes: Vec::new(),
            blocked: false,
            closed: false,
        };
        assert_eq!(output.flush_one(&mut writer).unwrap(), None);
        writer.blocked = true;
        assert_eq!(output.flush_one(&mut writer).unwrap(), None);
        writer.blocked = false;
        for _ in 0..2 {
            assert_eq!(output.flush_one(&mut writer).unwrap(), None);
        }
        assert_eq!(output.flush_one(&mut writer).unwrap(), Some(2));
        assert_eq!(writer.bytes, b"ack\n");
        output.push(b"ack\n".to_vec(), Some(2)).unwrap();
        assert_eq!(output.flush_one(&mut writer).unwrap(), None);
        writer.closed = true;
        assert_eq!(
            output.flush_one(&mut writer).unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
        assert_eq!(output.frames.front().unwrap().offset, 1);
    }
}
