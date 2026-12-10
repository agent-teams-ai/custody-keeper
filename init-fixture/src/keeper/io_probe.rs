//! Fixed process-only TEST routes. No arbitrary program, argv or fault injection.
//! Each route runs the real ChildIo path on the keeper binary's main thread.
use super::io::{ChildIo, capture, pidfd_channel, receive_original_pidfd};
use serde_json::{Value, json};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::process::ExitStatusExt;
use std::process::Command;
use std::time::{Duration, Instant};

const CAPTURE_BOUND: Duration = Duration::from_millis(500);

fn command(script: &'static str) -> Command {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", script]).env_clear();
    command
}

fn capture_observation(command: Command) -> io::Result<Value> {
    match capture(command, CAPTURE_BOUND) {
        Ok((status, output, error)) => Ok(json!({"capture_succeeded":true,
            "code":status.code(),"signal":status.signal(),
            "stdout":String::from_utf8_lossy(&output),"stderr":String::from_utf8_lossy(&error)})),
        Err(error) => Ok(
            json!({"capture_succeeded":false,"error_kind":format!("{:?}",error.kind()),
            "diagnostic":serde_json::from_str::<Value>(&error.to_string())?}),
        ),
    }
}

fn await_exit(child: &mut ChildIo) -> io::Result<()> {
    let until = Instant::now() + CAPTURE_BOUND;
    while Instant::now() < until {
        if child.observe_exit()? {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Err(io::Error::new(io::ErrorKind::TimedOut, "probe_exit_bound"))
}

fn readiness_then_wait() -> io::Result<Value> {
    let mut child = ChildIo::spawn(command("exit 7"))?;
    let result = (|| -> io::Result<Value> {
        await_exit(&mut child)?;
        let before = child.status;
        let status = child.poll()?;
        let repeated = child.poll()?;
        Ok(
            json!({"exit_ready":true,"joined_before_wait":before.is_some(),
            "code":status.and_then(|value|value.code()),
            "exit_observed_after_wait":child.exit_observed,
            "repeated_code":repeated.and_then(|value|value.code())}),
        )
    })();
    let joined = child.kill_and_join()?;
    result.map(|mut value| {
        value["original_child_joined"] = json!(joined);
        value
    })
}

fn external_wait_debt() -> io::Result<Value> {
    let mut original = ChildIo::spawn(command("exit 7"))?;
    if let Err(error) = await_exit(&mut original) {
        let _ = original.kill_and_join();
        return Err(error);
    }
    // Deliberate competing reaper, scoped to this known original child only.
    // This is a real kernel wait; the keeper must not turn later HUP into join.
    let mut status = 0;
    let reaped = unsafe {
        libc::waitpid(
            original.child.id() as libc::pid_t,
            &mut status,
            libc::WNOHANG,
        )
    };
    if reaped != original.child.id() as libc::pid_t {
        let _ = original.kill_and_join();
        return Err(io::Error::other("probe_did_not_consume_original_wait"));
    }
    let mut witness = ChildIo::spawn(command("exec /usr/bin/sleep 5"))?;
    let result = (|| -> io::Result<Value> {
        let alive_before = witness.poll()?.is_none() && witness.signal(0).is_ok();
        let poll_error = original.poll().err().and_then(|error| error.raw_os_error());
        let ready = original.observe_exit()?;
        let signal_error = original
            .signal(0)
            .err()
            .and_then(|error| error.raw_os_error());
        let joined = original.kill_and_join();
        let join_error = joined.as_ref().err().and_then(io::Error::raw_os_error);
        let joined = joined.unwrap_or(false);
        let repeat_error = original.poll().err().and_then(|error| error.raw_os_error());
        drop(original);
        let alive_after = witness.poll()?.is_none() && witness.signal(0).is_ok();
        Ok(
            json!({"external_wait_code":std::process::ExitStatus::from_raw(status).code(),
            "exit_ready":ready,"poll_errno":poll_error,"signal_errno":signal_error,
            "original_child_joined":joined,"join_errno":join_error,"repeat_errno":repeat_error,
            "unrelated_alive_before":alive_before,"unrelated_alive_after_drop":alive_after}),
        )
    })();
    let witness_joined = witness.kill_and_join()?;
    result.map(|mut value| {
        value["unrelated_original_joined"] = json!(witness_joined);
        value
    })
}

fn auto_reaped_capture() -> io::Result<Value> {
    let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
    let mut previous: libc::sigaction = unsafe { std::mem::zeroed() };
    action.sa_sigaction = libc::SIG_IGN;
    if unsafe {
        libc::sigemptyset(&mut action.sa_mask);
        libc::sigaction(libc::SIGCHLD, &action, &mut previous)
    } < 0
    {
        return Err(io::Error::last_os_error());
    }
    // Actual kernel auto-reaping causes capture's real poll error, rather than
    // calling its failure formatter with an invented error or bypassing guard.
    let result = capture_observation(command(
        "printf 'literal-stdout'; printf 'literal-stderr' >&2; exit 7",
    ));
    let restored = unsafe { libc::sigaction(libc::SIGCHLD, &previous, std::ptr::null_mut()) };
    if restored < 0 {
        return Err(io::Error::last_os_error());
    }
    result
}

fn worker_refused() -> io::Result<Value> {
    std::thread::spawn(|| -> io::Result<Value> {
        let main_thread = unsafe { libc::syscall(libc::SYS_gettid) }
            == libc::c_long::from(unsafe { libc::getpid() });
        match ChildIo::spawn(command("exit 7")) {
            Ok(mut child) => Ok(
                json!({"spawned":true,"original_child_joined":child.kill_and_join()?,
                "main_thread":main_thread}),
            ),
            Err(error) => Ok(
                json!({"spawned":false,"error_kind":format!("{:?}",error.kind()),
                "reason":error.to_string(),"main_thread":main_thread}),
            ),
        }
    })
    .join()
    .map_err(|_| io::Error::other("probe_worker_panicked"))?
}

fn observe_child() -> io::Result<Value> {
    let mut signal = 0_i32;
    if unsafe {
        libc::prctl(
            libc::PR_GET_PDEATHSIG,
            &mut signal,
            0 as libc::c_ulong,
            0 as libc::c_ulong,
            0 as libc::c_ulong,
        )
    } < 0
    {
        return Err(io::Error::last_os_error());
    }
    let mut pidfds = 0;
    let mut sockets = 0;
    for entry in std::fs::read_dir("/proc/self/fd")? {
        let target = std::fs::read_link(entry?.path())?;
        let target = target.to_string_lossy();
        pidfds += usize::from(target == "anon_inode:[pidfd]");
        sockets += usize::from(target.starts_with("socket:"));
    }
    Ok(json!({"pdeathsig":signal,"parent":unsafe{libc::getppid()},
        "inherited_pidfds":pidfds,"inherited_sockets":sockets,
        "main_thread":unsafe{libc::syscall(libc::SYS_gettid)} == libc::c_long::from(unsafe{libc::getpid()})}))
}

fn parent_binding() -> io::Result<Value> {
    // The second spawn must not inherit an already received original pidfd.
    // Observing only the first spawn would not exercise MSG_CMSG_CLOEXEC.
    let mut retained = ChildIo::spawn(command("exec /usr/bin/sleep 5"))?;
    let result = (|| -> io::Result<Value> {
        let mut command = Command::new(std::env::current_exe()?);
        command
            .args(["--child-io-probe", "observe-child"])
            .env_clear();
        let (status, output, error) = capture(command, CAPTURE_BOUND)?;
        Ok(json!({"code":status.code(),"stderr_bytes":error.len(),
            "expected_parent":std::process::id(),"child":serde_json::from_slice::<Value>(&output)?}))
    })();
    let joined = retained.kill_and_join()?;
    result.map(|mut value| {
        value["retained_original_joined"] = json!(joined);
        value
    })
}

fn rejected_rights() -> io::Result<Value> {
    let (receiver, sender) = pidfd_channel()?;
    let original = std::fs::File::open("/dev/null")?;
    let baseline = std::fs::read_dir("/proc/self/fd")?.count();
    let mut cases = Vec::new();
    for (count, mut marker) in [(0, 1_u8), (1, 0), (2, 1), (3, 1)] {
        // A real SCM_RIGHTS message, including the extra fd that fits in ABI
        // padding and one further fd that the receive buffer must truncate.
        const SIZE: usize =
            unsafe { libc::CMSG_SPACE((3 * std::mem::size_of::<libc::c_int>()) as u32) } as usize;
        #[repr(C)]
        union Control {
            _alignment: libc::cmsghdr,
            bytes: [u8; SIZE],
        }
        let mut control = Control { bytes: [0; SIZE] };
        let mut vector = libc::iovec {
            iov_base: std::ptr::from_mut(&mut marker).cast(),
            iov_len: 1,
        };
        let mut message: libc::msghdr = unsafe { std::mem::zeroed() };
        message.msg_iov = &mut vector;
        message.msg_iovlen = 1;
        if count != 0 {
            message.msg_control = std::ptr::from_mut(&mut control).cast();
            message.msg_controllen =
                unsafe { libc::CMSG_SPACE((count * std::mem::size_of::<libc::c_int>()) as u32) }
                    as usize;
            unsafe {
                let header = libc::CMSG_FIRSTHDR(&message);
                (*header).cmsg_level = libc::SOL_SOCKET;
                (*header).cmsg_type = libc::SCM_RIGHTS;
                (*header).cmsg_len =
                    libc::CMSG_LEN((count * std::mem::size_of::<libc::c_int>()) as u32) as usize;
                for index in 0..count {
                    std::ptr::write_unaligned(
                        libc::CMSG_DATA(header).cast::<libc::c_int>().add(index),
                        original.as_raw_fd(),
                    );
                }
            }
        }
        if unsafe {
            libc::sendmsg(
                sender.as_raw_fd(),
                &message,
                libc::MSG_DONTWAIT | libc::MSG_NOSIGNAL,
            )
        } != 1
        {
            return Err(io::Error::last_os_error());
        }
        let received = receive_original_pidfd(receiver.as_raw_fd());
        let rejected_errno = received.as_ref().err().and_then(io::Error::raw_os_error);
        // Close an unexpected accepted result as well; the independent test
        // still rejects acceptance. Failure cleanup cannot turn it into PASS.
        drop(received);
        cases.push(
            json!({"sent_fds":count,"marker":marker,"errno":rejected_errno,
            "open_fds_after":std::fs::read_dir("/proc/self/fd")?.count()}),
        );
    }
    let empty = receive_original_pidfd(receiver.as_raw_fd()).err();
    Ok(json!({"open_fds_before":baseline,"cases":cases,
        "original_descriptor_still_open":unsafe{libc::fcntl(original.as_raw_fd(),libc::F_GETFD)}>=0,
        "empty_channel_would_block":empty.is_some_and(|error|error.kind()==io::ErrorKind::WouldBlock)}))
}

pub fn run() -> io::Result<bool> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_none_or(|arg| arg != "--child-io-probe") {
        return Ok(false);
    }
    if args.len() != 2 {
        return Err(io::Error::other("one_fixed_child_io_probe_required"));
    }
    let observation = match args[1].as_str() {
        "capture-exit" => capture_observation(command(
            "printf 'literal-stdout'; printf 'literal-stderr' >&2",
        )),
        "capture-timeout" => capture_observation(command(
            "printf 'literal-stdout'; printf 'literal-stderr' >&2; exec /usr/bin/sleep 5",
        )),
        "readiness-then-wait" => readiness_then_wait(),
        "external-wait-debt" => external_wait_debt(),
        "auto-reaped-capture" => auto_reaped_capture(),
        "worker-refused" => worker_refused(),
        "parent-binding" => parent_binding(),
        "rejected-rights" => rejected_rights(),
        "observe-child" => observe_child(),
        _ => return Err(io::Error::other("unknown_fixed_child_io_probe")),
    }?;
    println!("{observation}");
    Ok(true)
}
