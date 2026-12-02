//! Native descriptor operations, restricted to this owner's inherited channel
//! and its original, unreaped child process group.
use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;

fn result(value: i32) -> io::Result<i32> {
    if value < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(value)
    }
}

pub fn nonblocking(fd: RawFd) -> io::Result<()> {
    // SAFETY: fcntl observes/modifies the supplied live owned descriptor.
    let flags = result(unsafe { libc::fcntl(fd, libc::F_GETFL) })?;
    result(unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) })?;
    Ok(())
}

pub fn take_control(fd: RawFd) -> io::Result<UnixStream> {
    if fd < 3 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "private descriptor required",
        ));
    }
    let mut kind = 0_i32;
    let mut size = std::mem::size_of_val(&kind) as libc::socklen_t;
    // SAFETY: live writable scalar and exact length; no borrowed descriptor is closed.
    result(unsafe {
        libc::getsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_TYPE,
            std::ptr::from_mut(&mut kind).cast(),
            &mut size,
        )
    })?;
    if kind != libc::SOCK_STREAM {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "stream socket required",
        ));
    }
    let mut domain = 0_i32;
    size = std::mem::size_of_val(&domain) as libc::socklen_t;
    result(unsafe {
        libc::getsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_DOMAIN,
            std::ptr::from_mut(&mut domain).cast(),
            &mut size,
        )
    })?;
    if domain != libc::AF_UNIX {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "AF_UNIX socket required",
        ));
    }
    let mut credentials: libc::ucred = unsafe { std::mem::zeroed() };
    size = std::mem::size_of_val(&credentials) as libc::socklen_t;
    result(unsafe {
        libc::getsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            std::ptr::from_mut(&mut credentials).cast(),
            &mut size,
        )
    })?;
    if credentials.uid != unsafe { libc::geteuid() } || credentials.pid <= 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "fixture peer mismatch",
        ));
    }
    // SAFETY: the entrypoint transfers this sole inherited descriptor exactly once.
    let stream = UnixStream::from(unsafe { OwnedFd::from_raw_fd(fd) });
    stream.peer_addr()?;
    result(unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) })?;
    stream.set_nonblocking(true)?;
    // AF_UNIX applies SO_SNDBUF, but SO_RCVBUF does not constrain reception.
    // Incoming userspace data is bounded by the frame/input limits; this setting
    // constrains our send side and makes no claim about the peer's send buffer.
    let requested = 4096_i32;
    result(unsafe {
        libc::setsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_SNDBUF,
            std::ptr::from_ref(&requested).cast(),
            std::mem::size_of_val(&requested) as libc::socklen_t,
        )
    })?;
    let mut actual = 0_i32;
    let mut size = std::mem::size_of_val(&actual) as libc::socklen_t;
    result(unsafe {
        libc::getsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_SNDBUF,
            std::ptr::from_mut(&mut actual).cast(),
            &mut size,
        )
    })?;
    if actual <= 0 || actual > requested * 2 {
        return Err(io::Error::other(
            "control send buffer setting not established",
        ));
    }
    Ok(stream)
}

pub fn bound_pipe(fd: RawFd) -> io::Result<i32> {
    nonblocking(fd)?;
    result(unsafe { libc::fcntl(fd, libc::F_SETPIPE_SZ, super::protocol::PIPE_LIMIT) })?;
    let capacity = result(unsafe { libc::fcntl(fd, libc::F_GETPIPE_SZ) })?;
    if capacity > super::protocol::PIPE_LIMIT {
        return Err(io::Error::other("pipe bound not established"));
    }
    Ok(capacity)
}

pub fn prepared_pipe(parent_reads: bool) -> io::Result<(File, OwnedFd, i32)> {
    let mut descriptors = [-1; 2];
    // SAFETY: pipe2 fills exactly these two slots; both successful results are
    // immediately owned, including on any later configuration error.
    result(unsafe { libc::pipe2(descriptors.as_mut_ptr(), libc::O_CLOEXEC) })?;
    let read = unsafe { OwnedFd::from_raw_fd(descriptors[0]) };
    let write = unsafe { OwnedFd::from_raw_fd(descriptors[1]) };
    let (parent, child) = if parent_reads {
        (read, write)
    } else {
        (write, read)
    };
    let capacity = bound_pipe(parent.as_raw_fd())?;
    // The opposite pipe end has its own open-file description and stays
    // blocking for the synthetic child. No child exists during configuration.
    Ok((File::from(parent), child, capacity))
}

pub fn exited_without_reaping(pid: u32) -> io::Result<bool> {
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    result(unsafe {
        libc::waitid(
            libc::P_PID,
            pid,
            &mut info,
            libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
        )
    })?;
    Ok(unsafe { info.si_pid() } != 0)
}

pub fn signal_original_group(pid: u32, signal: i32) -> io::Result<()> {
    let pid = i32::try_from(pid).map_err(|_| io::Error::other("invalid original pid"))?;
    let rc = unsafe { libc::kill(-pid, signal) };
    if rc < 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ESRCH) {
            return Err(error);
        }
    }
    Ok(())
}

pub fn group_exists(pid: u32) -> io::Result<bool> {
    let pid = i32::try_from(pid).map_err(|_| io::Error::other("invalid original pid"))?;
    if unsafe { libc::kill(-pid, 0) } == 0 {
        return Ok(true);
    }
    let error = io::Error::last_os_error();
    match error.raw_os_error() {
        Some(libc::ESRCH) => Ok(false),
        Some(libc::EPERM) => Ok(true),
        _ => Err(error),
    }
}

pub fn pause(control: &UnixStream) -> io::Result<()> {
    let mut fd = libc::pollfd {
        fd: control.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let rc = unsafe { libc::poll(&mut fd, 1, 2) };
    if rc < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
