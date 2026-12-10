//! External TEST controller relay, with two fixed-size io::copy buffers and
//! kernel backpressure. Killing this process closes its own frontend endpoint.
#![cfg(target_os = "linux")]
use std::io;
use std::net::Shutdown;
use std::os::fd::FromRawFd;
use std::os::unix::net::UnixStream;

fn main() -> io::Result<()> {
    if std::env::args().skip(1).collect::<Vec<_>>() != ["--control-fd", "3"] {
        return Err(io::Error::other("private_test_fd_required"));
    }
    // This executable is spawned only by the independent native TEST harness.
    let mut incoming = unsafe { UnixStream::from_raw_fd(3) };
    let mut outgoing = incoming.try_clone()?;
    let input = std::thread::spawn(move || -> io::Result<()> {
        io::copy(&mut io::stdin().lock(), &mut outgoing)?;
        outgoing.shutdown(Shutdown::Write)
    });
    io::copy(&mut incoming, &mut io::stdout().lock())?;
    // Socket EOF does not prove that stdin's controller has finished. Exit
    // closes this TEST process instead of joining a blocked stdin reader.
    drop(input);
    Ok(())
}
