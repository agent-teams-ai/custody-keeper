//! Native-owned development fixture; not the production keeper entrypoint.
//!
//! Reuses the historical framing and single Guardian owner unchanged. Protocol
//! acknowledgement must be written successfully before opening custody state.
//! This does not authenticate a client, grant execution authority, establish a
//! Docker profile, or make the historical Guardian a production component.

use boundary_protocol::{
    NegotiatedProtocol, ReadFrame, ResponseEnvelope, decode_client_hello,
    decode_negotiated_request, encode_response, encode_server_hello_ack,
    encode_server_hello_rejection, encode_server_hello_rejection_for_client, negotiate_protocol,
    read_next_frame,
};
use execution_guardian::{DispatchOutcome, Guardian, GuardianResult};
use std::env;
use std::error::Error;
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::Path;

fn write_frame(writer: &mut impl Write, frame: &[u8]) -> io::Result<()> {
    writer.write_all(frame)?;
    writer.write_all(b"\n")?;
    writer.flush()
}

fn accept_protocol(
    reader: &mut impl BufRead,
    writer: &mut impl Write,
) -> Result<Option<NegotiatedProtocol>, Box<dyn Error>> {
    let first = match read_next_frame(reader)? {
        Some(ReadFrame::Frame(Ok(frame))) => frame,
        Some(ReadFrame::Frame(Err(error)) | ReadFrame::Fatal(error)) => {
            write_frame(writer, &encode_server_hello_rejection(&error)?)?;
            return Ok(None);
        }
        None => return Ok(None),
    };
    let hello = match decode_client_hello(&first) {
        Ok(hello) => hello,
        Err(error) => {
            write_frame(writer, &encode_server_hello_rejection(&error)?)?;
            return Ok(None);
        }
    };
    let protocol = match negotiate_protocol(&hello) {
        Ok(protocol) => protocol,
        Err(error) => {
            write_frame(
                writer,
                &encode_server_hello_rejection_for_client(&hello, &error)?,
            )?;
            return Ok(None);
        }
    };
    write_frame(writer, &encode_server_hello_ack(&hello, protocol)?)?;
    Ok(Some(protocol))
}

fn serve(
    reader: &mut impl BufRead,
    writer: &mut impl Write,
    root: &Path,
    fixture_child: &Path,
) -> Result<(), Box<dyn Error>> {
    let Some(protocol) = accept_protocol(reader, writer)? else {
        return Ok(());
    };

    // Opening the historical owner can create a lock, journal directories and
    // recovery records. It must remain after successful protocol negotiation.
    let mut guardian = Guardian::open(root, fixture_child)?;
    while let Some(frame) = read_next_frame(reader)? {
        let request = match frame {
            ReadFrame::Frame(Ok(bytes)) => decode_negotiated_request(&bytes, protocol),
            ReadFrame::Frame(Err(error)) => Err(error),
            // The inherited bounded framing contract requires a closed stream
            // after the finite drain allowance. Existing custody/recovery
            // semantics remain unchanged; closing a pipe is not a cleanup proof.
            ReadFrame::Fatal(error) => return Err(Box::new(error)),
        };
        let request = match request {
            Ok(request) => request,
            Err(error) => {
                encode_response(
                    writer,
                    &ResponseEnvelope {
                        protocol_version: protocol.version(),
                        request_id: None,
                        result: GuardianResult::ProtocolRejected {
                            code: error.code,
                            detail: error.detail.to_owned(),
                        },
                    },
                )?;
                continue;
            }
        };
        let request_id = request.request_id.clone();
        match guardian.dispatch(request) {
            DispatchOutcome::Respond(result) => encode_response(
                writer,
                &ResponseEnvelope {
                    protocol_version: protocol.version(),
                    request_id: Some(request_id),
                    result,
                },
            )?,
            DispatchOutcome::DropResponse => {}
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = env::args_os().skip(1);
    let root_flag = arguments.next();
    let root = arguments.next();
    let child_flag = arguments.next();
    let fixture_child = arguments.next();
    if root_flag.as_deref() != Some(std::ffi::OsStr::new("--root"))
        || child_flag.as_deref() != Some(std::ffi::OsStr::new("--fixture-child"))
        || root.is_none()
        || fixture_child.is_none()
        || arguments.next().is_some()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "usage: negotiated-guardian-fixture --root TEMP_ROOT --fixture-child FIXTURE_BINARY",
        )
        .into());
    }
    let stdin = io::stdin();
    let stdout = io::stdout();
    serve(
        &mut BufReader::new(stdin.lock()),
        &mut BufWriter::new(stdout.lock()),
        Path::new(&root.expect("validated root argument")),
        Path::new(&fixture_child.expect("validated fixture-child argument")),
    )
}

#[cfg(test)]
mod tests {
    use super::serve;
    use std::io::{self, Cursor, Write};
    use std::path::Path;
    use tempfile::TempDir;

    struct Unacknowledged {
        fail_on_flush: bool,
    }

    impl Write for Unacknowledged {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.fail_on_flush {
                Ok(bytes.len())
            } else {
                Err(io::Error::new(io::ErrorKind::BrokenPipe, "closed peer"))
            }
        }

        fn flush(&mut self) -> io::Result<()> {
            if self.fail_on_flush {
                Err(io::Error::new(io::ErrorKind::BrokenPipe, "failed flush"))
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn unsuccessful_hello_acknowledgement_never_opens_custody() {
        for fail_on_flush in [false, true] {
            let directory = TempDir::new().expect("disposable test root");
            let root = directory.path().join("unopened-owner");
            let hello = br#"{"kind":"protocol_hello","handshake_version":2,"supported_protocol_versions":[2,1]}"#;
            let result = serve(
                &mut Cursor::new(hello),
                &mut Unacknowledged { fail_on_flush },
                &root,
                Path::new("unused-before-acknowledgement"),
            );
            assert!(
                result.is_err(),
                "a failed write cannot acknowledge negotiation"
            );
            assert!(
                !root.exists(),
                "failed acknowledgement opened custody state"
            );
        }
    }
}
