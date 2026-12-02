//! Private, separately owned Docker Create fault actor. Never a product proxy.
#![cfg(target_os = "linux")]
#[path = "../daemon_relay.rs"]
mod daemon_relay;

fn main() -> std::io::Result<()> {
    daemon_relay::run()
}
