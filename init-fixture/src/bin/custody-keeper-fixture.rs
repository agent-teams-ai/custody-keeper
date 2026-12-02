//! Host-side TEST owner. Its Docker CLI carrier is not a production API choice.
#![cfg(target_os = "linux")]
#[path = "../keeper/mod.rs"]
mod keeper;

fn main() {
    let result = keeper::run_child_io_probe()
        .and_then(|handled| if handled { Ok(()) } else { keeper::run() });
    if let Err(error) = result {
        eprintln!(
            "keeper_fixture_failed:{:?}/errno:{:?}:{}",
            error.kind(),
            error.raw_os_error(),
            error
        );
        std::process::exit(2);
    }
}
