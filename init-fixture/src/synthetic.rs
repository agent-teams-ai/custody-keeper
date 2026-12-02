//! Fixed, harmless native subjects. No arbitrary command, environment or path.
use std::io::{self, Read, Write};
use std::process::{Command, Stdio};
use std::time::Duration;

pub fn run(mode: &str) -> io::Result<()> {
    let control_closed = unsafe { libc::fcntl(3, libc::F_GETFD) } < 0
        && io::Error::last_os_error().raw_os_error() == Some(libc::EBADF);
    let mut output = io::stdout().lock();
    writeln!(
        output,
        "child:{} control_closed:{control_closed}",
        std::process::id()
    )?;
    output.flush()?;
    match mode {
        "hold" | "descendant" => loop {
            std::thread::sleep(Duration::from_millis(10));
        },
        "flood" => loop {
            output.write_all(&[b'x'; 512])?;
            output.flush()?;
        },
        "echo" | "ignore_eof" | "tree" => {
            let descendant = if mode == "tree" {
                Some(
                    Command::new(std::env::current_exe()?)
                        .args(["--fixture-child", "descendant"])
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()?,
                )
            } else {
                None
            };
            if let Some(child) = &descendant {
                writeln!(output, "descendant:{}", child.id())?;
                output.flush()?;
            }
            let mut bytes = [0; 512];
            loop {
                let count = io::stdin().read(&mut bytes)?;
                if count == 0 {
                    output.write_all(b"eof\n")?;
                    output.flush()?;
                    if mode == "ignore_eof" {
                        loop {
                            std::thread::sleep(Duration::from_millis(10));
                        }
                    }
                    // The tree deliberately leaves its harmless descendant for Tini
                    // and the original init group owner, to discriminate root exit.
                    drop(descendant);
                    return Ok(());
                }
                output.write_all(&bytes[..count])?;
                output.flush()?;
            }
        }
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "unsupported synthetic child",
        )),
    }
}
