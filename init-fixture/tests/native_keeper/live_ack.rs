//! c03 uses only the original live carrier. Lost replies never authorize replay
//! of an unknown suffix, a second Start, another attach or recovery query.
use super::*;

fn retain(fixture: &Fixture, name: &str, value: &Value) {
    let mut file = File::create_new(fixture.root.join(name)).unwrap();
    file.write_all(&serde_json::to_vec_pretty(value).unwrap())
        .unwrap();
    file.write_all(b"\n").unwrap();
}

fn original_observation(value: &Value, prepared: &Value, permit: &Value, child: u64) {
    assert_eq!(value["attempt"], permit["permit"]["attempt"]);
    assert_eq!(value["purpose"], "synthetic-workload");
    assert_eq!(value["init_pid"], prepared["init_pid"]);
    assert_eq!(value["child_pid"], child);
    assert_eq!(value["launches"], 1);
    assert_eq!(value["absolute_deadline"], permit["permit"]["deadline"]);
}

fn actual_identity(fixture: &Fixture, prepared: &Value, child: u64, name: &str) -> Value {
    let id = fixture.id.as_ref().unwrap();
    assert_eq!(json!(id), prepared["binding"]["container_id"]);
    let init = prepared["init_pid"].as_u64().unwrap();
    let child_path = format!("/proc/{child}/stat");
    let init_path = format!("/proc/{init}/stat");
    let bytes = fixture.docker(&["exec", id, "/bin/cat", &child_path, &init_path]);
    let raw = std::str::from_utf8(&bytes).unwrap();
    let lines: Vec<_> = raw.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        lines[0]
            .split_whitespace()
            .next()
            .unwrap()
            .parse::<u64>()
            .unwrap(),
        child
    );
    assert_eq!(
        lines[1]
            .split_whitespace()
            .next()
            .unwrap()
            .parse::<u64>()
            .unwrap(),
        init
    );
    let child_fields: Vec<_> = lines[0]
        .rsplit_once(") ")
        .unwrap()
        .1
        .split_whitespace()
        .collect();
    let init_fields: Vec<_> = lines[1]
        .rsplit_once(") ")
        .unwrap()
        .1
        .split_whitespace()
        .collect();
    assert_eq!(child_fields[1].parse::<u64>().unwrap(), init);
    assert_eq!(init_fields[1], "1");
    let prepared_identity = wait_json(
        &fixture.root.join("independent-init-identity.json"),
        Duration::from_secs(1),
    );
    assert_eq!(prepared_identity["init_birth"], init_fields[19]);
    let identity = json!({"container_id":id,"child_pid":child,"child_ppid":init,"child_birth":child_fields[19],
        "init_pid":init,"init_birth":init_fields[19]});
    retain(
        fixture,
        name,
        &json!({"identity":identity,"raw_proc_statistics":raw}),
    );
    identity
}

fn one_actual_child(fixture: &Fixture, name: &str) {
    let top = fixture.docker(&[
        "top",
        fixture.id.as_ref().unwrap(),
        "-eo",
        "pid,ppid,comm,args",
    ]);
    assert_eq!(
        std::str::from_utf8(&top)
            .unwrap()
            .lines()
            .filter(|line| line.contains("--fixture-child"))
            .count(),
        1
    );
    let mut file = File::create_new(fixture.root.join(name)).unwrap();
    file.write_all(&top).unwrap();
}

fn journal_snapshot(fixture: &Fixture, name: &str) -> Value {
    let value = wait_json(
        &fixture.root.join("attempt-state/journal.json"),
        Duration::from_secs(1),
    );
    assert_eq!(value["schema"], "keeper-test-journal-v1");
    retain(fixture, name, &value);
    value
}

// The immediate keeper observation is an ordered frontend fence. A discarded
// init reply must not arrive before that fence; the following init_result is a
// fresh Query over the original carrier, not a cached keeper observation.
fn query_live(fixture: &mut Fixture, permit: &Value, discarded: Option<&Value>) -> Value {
    fixture.send(&json!({"kind":"query"}));
    let mut fence = false;
    for _ in 0..32 {
        let frame = fixture.next();
        if frame["kind"] == "keeper_observation" {
            assert!(!fence, "duplicate keeper query fence");
            assert_eq!(frame["start_frames"], 1);
            assert_eq!(frame["deadline"], permit["permit"]["deadline"]);
            fence = true;
        } else if frame["kind"] == "init_result" {
            if let Some(lost) = discarded {
                if !fence {
                    assert_ne!(
                        frame["result"], *lost,
                        "discarded original reply reached frontend"
                    );
                }
                if lost["request_id"] == "original-start" {
                    assert_ne!(frame["result"]["request_id"], "original-start");
                }
            }
            if frame["result"]["request_id"] == "observe" {
                assert!(
                    fence,
                    "lost old Query must not precede the fresh frontend fence"
                );
                assert_eq!(frame["result"]["result"], "ok");
                return frame["result"]["observation"].clone();
            }
        }
    }
    panic!("bounded live Query produced no original init observation");
}

fn sole_write<'a>(observation: &'a Value, id: &str, bytes: usize) -> &'a Value {
    let writes = observation["writes"].as_array().unwrap();
    assert_eq!(writes.len(), 1);
    let write = &writes[0];
    assert_eq!(write["request_id"], id);
    assert_eq!(write["requested_bytes"], bytes);
    assert_eq!(write["effect_outcome"], "unknown");
    write
}

fn finish_original(
    fixture: &mut Fixture,
    prepared: &Value,
    permit: &Value,
    child: u64,
    original: &Value,
    cli: &Witness,
) -> Value {
    assert!(fixture.keeper.try_wait().unwrap().is_none());
    assert_eq!(proc_stat(cli.pid), (cli.birth.clone(), fixture.keeper.id()));
    fixture.send(&json!({"kind":"stop"}));
    let report = fixture.finish(true);
    assert_eq!(report["actual_reply_discarded"], true);
    assert_eq!(report["container_id"], prepared["binding"]["container_id"]);
    assert_eq!(report["binding"], prepared["binding"]);
    assert_eq!(report["start_frames_queued"], 1);
    assert_eq!(report["accepted_deadline"], permit["permit"]["deadline"]);
    assert_eq!(report["original_preparation"], original["preparation"]);
    assert_eq!(report["create_intent"], original["create"]);
    assert_eq!(report["release"]["init_settled"], true);
    assert_eq!(report["release"]["cleanup_debt"], false);
    assert_eq!(report["release"]["attach_cli_pid"], cli.pid);
    cli.wait_exit(Duration::from_secs(1));
    original_observation(&report["init_observation"], prepared, permit, child);
    assert_eq!(report["init_observation"]["stdin_closed"], true);
    assert_eq!(report["init_observation"]["root_reaped"], true);
    assert_eq!(report["init_observation"]["group_gone"], true);
    assert_eq!(report["terminal_journal_acknowledged"], true);
    let terminal = journal_snapshot(fixture, "c03-terminal-journal.json");
    assert_eq!(terminal["terminal"], true);
    for field in [
        "attempt",
        "purpose",
        "nonce",
        "preparation",
        "create",
        "container_id",
        "workload",
    ] {
        assert_eq!(terminal[field], original[field], "original {field} changed");
    }
    report
}

fn lost_start() {
    let mut fixture = Fixture::start_config("c03-lost-start", "echo", |_, config| {
        config["reply_loss"] = json!("start");
    });
    let prepared = fixture.prepared();
    let cli = Witness::open(prepared["attach_cli_pid"].as_u64().unwrap() as u32);
    retain(&fixture, "c03-original-attach-cli.json", &cli.record());
    let permit = fixture.permit(&prepared, 5000);
    fixture.send(&permit);
    let discarded = wait_json(
        &fixture.root.join("actual-discarded-reply.json"),
        Duration::from_secs(2),
    );
    assert_eq!(discarded["kind"], "result");
    assert_eq!(discarded["request_id"], "original-start");
    assert_eq!(discarded["result"], "ok");
    let child = discarded["observation"]["child_pid"].as_u64().unwrap();
    original_observation(&discarded["observation"], &prepared, &permit, child);
    let identity = actual_identity(&fixture, &prepared, child, "c03-before-query-child.json");
    let journal = journal_snapshot(&fixture, "c03-original-journal.json");
    let observed = query_live(&mut fixture, &permit, Some(&discarded));
    fixture.output_until(b"control_closed:true");
    original_observation(&observed, &prepared, &permit, child);
    assert_eq!(observed["stdin_closed"], false);
    assert_eq!(
        identity,
        actual_identity(&fixture, &prepared, child, "c03-after-query-child.json")
    );
    one_actual_child(&fixture, "c03-one-original-child-top.txt");
    assert_eq!(
        fixture.workload_stdout,
        format!("child:{child} control_closed:true\n").as_bytes()
    );
    let report = finish_original(&mut fixture, &prepared, &permit, child, &journal, &cli);
    assert!(report["input_intents"].as_array().unwrap().is_empty());
    assert_eq!(report["write_frames_queued"], 0);
    assert!(
        report["init_observation"]["writes"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

fn lose_progress_reply(fixture: &mut Fixture, permit: &Value) -> Value {
    // The original Write reply can precede actual pipe progress. Ask the same
    // init for a progress observation, then drop that actual complete reply.
    fixture.send(&json!({"kind":"query"}));
    let immediate = fixture.matching(|frame| frame["kind"] == "keeper_observation");
    assert_eq!(immediate["deadline"], permit["permit"]["deadline"]);
    assert_eq!(immediate["start_frames"], 1);
    retain(fixture, "c03-before-lost-progress-query.json", &immediate);
    let discarded = wait_json(
        &fixture.root.join("actual-discarded-reply.json"),
        Duration::from_secs(2),
    );
    assert_eq!(discarded["kind"], "result");
    assert_eq!(discarded["request_id"], "observe");
    assert_eq!(discarded["result"], "ok");
    discarded
}

fn retained_input_and_conflict(
    fixture: &mut Fixture,
    permit: &Value,
    id: &str,
    bytes_hex: &str,
) -> Value {
    fixture.send(&json!({"kind":"write","request_id":id,"bytes_hex":bytes_hex}));
    let retained = fixture.matching(|frame| frame["kind"] == "input_retained");
    assert_eq!(retained["request_id"], id);
    assert_eq!(
        retained["observation"]["absolute_deadline"],
        permit["permit"]["deadline"]
    );
    fixture.send(&json!({"kind":"write","request_id":id,"bytes_hex":"6261640a"}));
    assert_eq!(
        fixture.matching(|frame| frame["kind"] == "refused")["reason"],
        "original_input_conflict"
    );
    retained["observation"].clone()
}

fn lost_echo_progress() {
    const INPUT: &[u8] = b"c03-once-only\n";
    const INPUT_HEX: &str = "6330332d6f6e63652d6f6e6c790a";
    const FENCE: &[u8] = b"c03-fence\n";
    let mut fixture = Fixture::start_config("c03-lost-input-echo", "echo", |_, config| {
        config["reply_loss"] = json!("input_progress");
    });
    let prepared = fixture.prepared();
    let cli = Witness::open(prepared["attach_cli_pid"].as_u64().unwrap() as u32);
    retain(&fixture, "c03-original-attach-cli.json", &cli.record());
    let permit = fixture.permit(&prepared, 5000);
    let started = fixture.start_workload(&permit);
    let child = started["result"]["observation"]["child_pid"]
        .as_u64()
        .unwrap();
    let identity = actual_identity(&fixture, &prepared, child, "c03-before-loss-child.json");
    fixture.send(&json!({"kind":"write","request_id":"c03-echo-input","bytes_hex":INPUT_HEX}));
    fixture.output_until(INPUT);
    let discarded = lose_progress_reply(&mut fixture, &permit);
    original_observation(&discarded["observation"], &prepared, &permit, child);
    assert_eq!(
        sole_write(&discarded["observation"], "c03-echo-input", INPUT.len())["pipe_written_bytes"],
        INPUT.len()
    );
    let journal = journal_snapshot(&fixture, "c03-original-journal.json");
    let queried = query_live(&mut fixture, &permit, Some(&discarded));
    original_observation(&queried, &prepared, &permit, child);
    assert_eq!(
        sole_write(&queried, "c03-echo-input", INPUT.len())["pipe_written_bytes"],
        INPUT.len()
    );
    let retained = retained_input_and_conflict(&mut fixture, &permit, "c03-echo-input", INPUT_HEX);
    original_observation(&retained, &prepared, &permit, child);
    assert_eq!(
        sole_write(&retained, "c03-echo-input", INPUT.len())["pipe_written_bytes"],
        INPUT.len()
    );
    let after_replay = journal_snapshot(&fixture, "c03-after-retained-input-journal.json");
    assert_eq!(after_replay["inputs"], journal["inputs"]);
    assert_eq!(after_replay["workload"], journal["workload"]);

    // A distinct ordered echo is a positive output fence: a duplicated earlier
    // payload would precede it in the same actual stdin/stdout byte stream.
    fixture.send(
        &json!({"kind":"write","request_id":"c03-output-fence","bytes_hex":"6330332d66656e63650a"}),
    );
    fixture.output_until(FENCE);
    let mut expected = format!("child:{child} control_closed:true\n").into_bytes();
    expected.extend_from_slice(INPUT);
    expected.extend_from_slice(FENCE);
    assert_eq!(
        fixture.workload_stdout, expected,
        "input replay duplicated actual child bytes"
    );
    let final_live = query_live(&mut fixture, &permit, None);
    original_observation(&final_live, &prepared, &permit, child);
    let writes = final_live["writes"].as_array().unwrap();
    assert_eq!(writes.len(), 2);
    for (write, id, length) in [
        (&writes[0], "c03-echo-input", INPUT.len()),
        (&writes[1], "c03-output-fence", FENCE.len()),
    ] {
        assert_eq!(write["request_id"], id);
        assert_eq!(write["requested_bytes"], length);
        assert_eq!(write["pipe_written_bytes"], length);
        assert_eq!(write["outcome"], "pipe_written");
        // Independent echo does not rewrite the custody receipt's effect axis.
        assert_eq!(write["effect_outcome"], "unknown");
    }
    assert_eq!(
        identity,
        actual_identity(&fixture, &prepared, child, "c03-after-replay-child.json")
    );
    one_actual_child(&fixture, "c03-one-original-child-top.txt");
    let report = finish_original(&mut fixture, &prepared, &permit, child, &journal, &cli);
    assert_eq!(report["input_intents"].as_array().unwrap().len(), 2);
    assert_eq!(
        report["write_frames_queued"], 2,
        "only original input and distinct output fence were forwarded"
    );
    assert_eq!(report["input_intents"][0], journal["inputs"][0]);
    assert_eq!(report["init_observation"]["writes"], final_live["writes"]);
    assert_eq!(report["init_observation"]["root_exit_code"], 0);
}

fn lost_partial_progress() {
    let mut fixture = Fixture::start_config("c03-lost-input-partial", "hold", |_, config| {
        config["reply_loss"] = json!("input_progress");
    });
    let prepared = fixture.prepared();
    let cli = Witness::open(prepared["attach_cli_pid"].as_u64().unwrap() as u32);
    retain(&fixture, "c03-original-attach-cli.json", &cli.record());
    let permit = fixture.permit(&prepared, 5000);
    let started = fixture.start_workload(&permit);
    let child = started["result"]["observation"]["child_pid"]
        .as_u64()
        .unwrap();
    let identity = actual_identity(&fixture, &prepared, child, "c03-before-loss-child.json");
    let bytes_hex = "61".repeat(16_384);
    fixture.send(&json!({"kind":"write","request_id":"c03-partial-input","bytes_hex":bytes_hex}));
    let discarded = lose_progress_reply(&mut fixture, &permit);
    original_observation(&discarded["observation"], &prepared, &permit, child);
    let first_progress =
        sole_write(&discarded["observation"], "c03-partial-input", 16_384)["pipe_written_bytes"]
            .as_u64()
            .unwrap();
    assert!((1..=4096).contains(&first_progress));
    let journal = journal_snapshot(&fixture, "c03-original-journal.json");
    let mut queried = query_live(&mut fixture, &permit, Some(&discarded));
    for _ in 0..12 {
        if queried["writes"][0]["pipe_written_bytes"] == 4096 {
            break;
        }
        queried = query_live(&mut fixture, &permit, None);
    }
    original_observation(&queried, &prepared, &permit, child);
    assert_eq!(queried["pipe_capacity_bytes"], 4096);
    assert_eq!(
        sole_write(&queried, "c03-partial-input", 16_384)["pipe_written_bytes"],
        4096
    );
    assert_eq!(queried["writes"][0]["outcome"], "pending");
    let retained =
        retained_input_and_conflict(&mut fixture, &permit, "c03-partial-input", &bytes_hex);
    original_observation(&retained, &prepared, &permit, child);
    assert_eq!(
        sole_write(&retained, "c03-partial-input", 16_384)["pipe_written_bytes"],
        4096
    );
    let final_live = query_live(&mut fixture, &permit, None);
    assert_eq!(
        sole_write(&final_live, "c03-partial-input", 16_384)["pipe_written_bytes"],
        4096
    );
    assert_eq!(
        identity,
        actual_identity(
            &fixture,
            &prepared,
            child,
            "c03-after-retained-input-child.json"
        )
    );
    one_actual_child(&fixture, "c03-one-original-child-top.txt");
    let after_replay = journal_snapshot(&fixture, "c03-after-retained-input-journal.json");
    assert_eq!(after_replay["inputs"], journal["inputs"]);
    assert_eq!(after_replay["workload"], journal["workload"]);
    let report = finish_original(&mut fixture, &prepared, &permit, child, &journal, &cli);
    assert_eq!(report["input_intents"], journal["inputs"]);
    assert_eq!(
        report["write_frames_queued"], 1,
        "unknown suffix and retained request were never replayed"
    );
    let final_write = sole_write(&report["init_observation"], "c03-partial-input", 16_384);
    assert_eq!(final_write["pipe_written_bytes"], 4096);
    assert_eq!(final_write["outcome"], "partial");
    assert_eq!(final_write["effect_outcome"], "unknown");
    assert_eq!(
        16_384 - final_write["pipe_written_bytes"].as_u64().unwrap(),
        12_288
    );
}

#[test]
fn c03_lost_start_and_input_ack_preserve_original_live_attempt() {
    lost_start();
    lost_echo_progress();
    lost_partial_progress();
}
