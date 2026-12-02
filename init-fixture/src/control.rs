//! Explicit TEST carriers. Docker stdio does not inherit AF_UNIX peer claims.
use crate::unix;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::net::UnixStream;

pub enum Control {
    Inherited(UnixStream),
    DockerStdio { input: File, output: File },
}

fn result(value: i32) -> io::Result<i32> {
    if value < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(value)
    }
}

impl Control {
    /// Preserves the original private fd3/AF_UNIX peer and send-buffer checks.
    pub fn inherited(fd: RawFd) -> io::Result<Self> {
        Ok(Self::Inherited(unix::take_control(fd)?))
    }

    /// Docker's explicit non-TTY TEST carrier. No peer authentication claim.
    pub fn docker_stdio() -> io::Result<Self> {
        fn duplicate_pipe(fd: RawFd) -> io::Result<File> {
            let mut stat: libc::stat = unsafe { std::mem::zeroed() };
            result(unsafe { libc::fstat(fd, &mut stat) })?;
            if stat.st_mode & libc::S_IFMT != libc::S_IFIFO {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "non-TTY Docker pipe required",
                ));
            }
            result(unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) })?;
            let duplicate = result(unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 3) })?;
            let file = unsafe { File::from_raw_fd(duplicate) };
            unix::nonblocking(file.as_raw_fd())?;
            Ok(file)
        }
        Ok(Self::DockerStdio {
            input: duplicate_pipe(0)?,
            output: duplicate_pipe(1)?,
        })
    }

    pub fn pause(&self) -> io::Result<()> {
        match self {
            Self::Inherited(stream) => unix::pause(stream),
            Self::DockerStdio { input, .. } => {
                let mut fd = libc::pollfd {
                    fd: input.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                };
                let rc = unsafe { libc::poll(&mut fd, 1, 2) };
                if rc < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            }
        }
    }
}

impl Read for Control {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Inherited(stream) => stream.read(bytes),
            Self::DockerStdio { input, .. } => input.read(bytes),
        }
    }
}
impl Write for Control {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self {
            Self::Inherited(stream) => stream.write(bytes),
            Self::DockerStdio { output, .. } => output.write(bytes),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
