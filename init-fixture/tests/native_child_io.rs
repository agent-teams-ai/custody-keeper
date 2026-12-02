//! Independent literal assertions against fixed keeper main-thread processes.
//! The selected runner bounds this whole eight-case suite with an outer timer.
#![cfg(target_os = "linux")]
use serde_json::Value;
use std::process::Command;

fn probe(case: &str) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_custody-keeper-fixture"))
        .args(["--child-io-probe", case])
        .env_clear()
        .output()
        .expect("execute the actual keeper main-thread TEST route");
    assert!(
        output.status.success(),
        "{case}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty(), "{case}: unexpected stderr");
    assert!(output.stdout.len() <= 64 * 1024, "bounded probe evidence");
    let value = serde_json::from_slice(&output.stdout).unwrap();
    println!("child_io_probe {case} {value}");
    value
}

#[test]
fn c01_real_child_exit_and_both_pipe_eof_finish_capture() {
    let value = probe("capture-exit");
    assert_eq!(value["capture_succeeded"], true);
    assert_eq!(value["code"], 0);
    assert!(value["signal"].is_null());
    assert_eq!(value["stdout"], "literal-stdout");
    assert_eq!(value["stderr"], "literal-stderr");
}

#[test]
fn c02_actual_timeout_retains_pre_cleanup_streams_and_original_join() {
    let value = probe("capture-timeout");
    assert_eq!(value["capture_succeeded"], false);
    assert_eq!(value["error_kind"], "TimedOut");
    let observation = &value["diagnostic"];
    assert_eq!(observation["reason"], "original_cli_deadline");
    assert!(observation["status_before_cleanup"].is_null());
    assert_eq!(observation["stdout_eof"], false);
    assert_eq!(observation["stderr_eof"], false);
    assert_eq!(observation["stdout_bytes"], 14);
    assert_eq!(observation["stderr_bytes"], 14);
    assert_eq!(observation["stdout_excerpt"], "literal-stdout");
    assert_eq!(observation["stderr_excerpt"], "literal-stderr");
    assert_eq!(observation["original_child_joined"], true);
    assert!(observation["join_error"].is_null());
    assert!(observation["elapsed_ms"].as_u64().unwrap() >= 500);
    assert_eq!(observation["original_exit_observed_before_cleanup"], false);
    assert!(observation["original_wait_error_before_cleanup"].is_null());
    assert!(observation["process_stat_before_cleanup"].is_null());
}

#[test]
fn c03_pidfd_exit_readiness_does_not_invent_join() {
    let value = probe("readiness-then-wait");
    assert_eq!(value["exit_ready"], true);
    assert_eq!(value["joined_before_wait"], false);
    assert_eq!(value["code"], 7);
    assert_eq!(value["exit_observed_after_wait"], true);
    assert_eq!(value["repeated_code"], 7);
    assert_eq!(value["original_child_joined"], true);
}

#[test]
fn c04_external_reap_retains_debt_and_drop_leaves_unrelated_child_alive() {
    let value = probe("external-wait-debt");
    assert_eq!(value["external_wait_code"], 7);
    assert_eq!(value["exit_ready"], true);
    assert_eq!(value["poll_errno"], libc::ECHILD);
    assert_eq!(value["repeat_errno"], libc::ECHILD);
    assert_eq!(value["signal_errno"], libc::ESRCH);
    assert_eq!(value["original_child_joined"], false);
    assert_eq!(value["join_errno"], libc::ECHILD);
    assert_eq!(value["unrelated_alive_before"], true);
    assert_eq!(value["unrelated_alive_after_drop"], true);
    assert_eq!(value["unrelated_original_joined"], true);
}

#[test]
fn c05_real_capture_wait_error_keeps_diagnostic_and_cleanup_debt() {
    let value = probe("auto-reaped-capture");
    assert_eq!(value["capture_succeeded"], false);
    let observation = &value["diagnostic"];
    assert_eq!(observation["errno"], libc::ECHILD);
    assert_eq!(
        observation["original_wait_error_before_cleanup"],
        libc::ECHILD
    );
    assert!(observation["status_before_cleanup"].is_null());
    assert_eq!(observation["original_child_joined"], false);
    assert!(observation["join_error"].is_string());
    assert!(observation["stdout_bytes"].as_u64().unwrap() <= 14);
    assert!(observation["stderr_bytes"].as_u64().unwrap() <= 14);
    assert!(observation["stdout_eof"].is_boolean());
    assert!(observation["stderr_eof"].is_boolean());
    assert!(observation["process_stat_before_cleanup"].is_null());
}

#[test]
fn c06_worker_thread_cannot_launch_an_owned_child() {
    let value = probe("worker-refused");
    assert_eq!(value["main_thread"], false);
    assert_eq!(value["spawned"], false);
    assert_eq!(value["error_kind"], "InvalidInput");
    assert_eq!(
        value["reason"],
        "keeper_child_requires_lifetime_main_thread"
    );
}

#[test]
fn c07_exec_preserves_parent_death_signal_and_closes_private_descriptors() {
    let value = probe("parent-binding");
    assert_eq!(value["code"], 0);
    assert_eq!(value["stderr_bytes"], 0);
    assert_eq!(value["retained_original_joined"], true);
    assert_eq!(value["child"]["pdeathsig"], libc::SIGKILL);
    assert_eq!(value["child"]["parent"], value["expected_parent"]);
    assert_eq!(value["child"]["main_thread"], true);
    assert_eq!(value["child"]["inherited_pidfds"], 0);
    assert_eq!(value["child"]["inherited_sockets"], 0);
}

#[test]
fn c08_rejected_and_truncated_rights_close_every_received_descriptor() {
    let value = probe("rejected-rights");
    assert_eq!(value["original_descriptor_still_open"], true);
    assert_eq!(value["empty_channel_would_block"], true);
    let cases = value["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    for (case, sent) in cases.iter().zip([0, 1, 2, 3]) {
        assert_eq!(case["sent_fds"], sent);
        assert_eq!(case["errno"], libc::EPROTO);
        assert_eq!(case["open_fds_after"], value["open_fds_before"]);
    }
}
