//! Host-side TEST owner. Its Docker CLI carrier is not a production API choice.
#![cfg(target_os = "linux")]
#[path = "../keeper/mod.rs"]
mod keeper;

fn main() {
    if let Err(error) = keeper::run() {
        eprintln!(
            "keeper_fixture_failed:{:?}/errno:{:?}:{}",
            error.kind(),
            error.raw_os_error(),
            error
        );
        std::process::exit(2);
    }
}
