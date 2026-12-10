#!/usr/bin/env python3
"""One private cold relay sample; unchanged bundle verification and native custody."""
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import stat
import sys
import zipfile

spec = importlib.util.spec_from_file_location("native_bundle", Path(__file__).with_name("native-development-bundle.py"))
bundle = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bundle)
require = bundle.require
out = Path("evidence/cold-create").resolve()
work = Path(os.environ["RUNNER_TEMP"]) / "custody-cold-create"
selected = "cold-node-pass-v1"
test_name = "create_ack::c02_lost_and_late_original_create_ack_reconcile_without_replay"


def save(name, value):
    path = out / name
    with path.open("x") as stream:
        json.dump(value, stream, indent=2)
        stream.write("\n")


def output(name, value, target="GITHUB_OUTPUT"):
    require("\n" not in str(value), "single_line_output_required")
    with open(os.environ[target], "a") as stream:
        stream.write(f"{name}={value}\n")


def download(kind, artifact_id, digest, limit, source, token):
    require(re.fullmatch(r"[0-9]+", artifact_id) and re.fullmatch(r"[a-f0-9]{64}", digest), "exact_artifact_identity_required")
    url = f"https://api.github.com/repos/{source['repository']}/actions/artifacts/{artifact_id}"
    command = ["curl", "--disable", "--fail", "--silent", "--show-error", "--location", "--proto", "=https",
               "--proto-redir", "=https", "--max-time", "120", "-H", "Authorization: Bearer " + token]
    metadata = json.loads(bundle.run(command + ["--max-filesize", "65536", url], 120))
    require(str(metadata["id"]) == artifact_id and not metadata["expired"], "current_artifact_required")
    require(metadata["digest"].removeprefix("sha256:") == digest and 0 < metadata["size_in_bytes"] <= limit, "artifact_digest_bound")
    require(str(metadata["workflow_run"]["id"]) == source["run"]
            and metadata["workflow_run"]["head_sha"] == source["head"], "artifact_run_source_mismatch")
    require(metadata["name"] == f"{kind}-{source['run']}-{source['attempt']}", "artifact_attempt_mismatch")
    path = work / (kind + ".zip")
    bundle.run(command + ["--max-filesize", str(limit), url + "/zip", "--output", str(path)], 120, file_limit=limit)
    require(bundle.file_fact(path, limit) == {"sha256": digest, "bytes": metadata["size_in_bytes"]}, "download_identity_mismatch")
    save(kind + "-provider.json", metadata)
    return path


def prepare():
    out.mkdir(parents=True, mode=0o700)
    work.mkdir(mode=0o700)
    source = json.loads(os.environ["CUSTODY_EXPORT_SOURCE"])
    require(source == bundle.source(), "current_checkout_run_attempt_required")
    require(not bundle.run(["git", "status", "--porcelain=v1", "--untracked-files=no"]).strip(), "clean_source_required")
    token = os.environ.pop("GH_TOKEN")
    artifact_id = os.environ["EXPORT_ARTIFACT_ID"]
    digest = os.environ["EXPORT_ARTIFACT_DIGEST"].removeprefix("sha256:")
    failed = download("native-node-relocation", os.environ["FAILURE_ARTIFACT_ID"],
                      os.environ["FAILURE_ARTIFACT_DIGEST"].removeprefix("sha256:"), 16 * bundle.MIB, source, token)
    names = ["ts-client/failed-create-events.json", "ts-client/failure.json", "ts-client/export-input.json",
             "ts-client/ts-node-positive/report.json", "ts-client/ts-node-positive/config.json"]
    with zipfile.ZipFile(failed) as archive:
        members = archive.infolist()
        require(len(members) <= 512 and len({row.filename for row in members}) == len(members), "unique_bounded_evidence_required")
        require(sum(row.file_size for row in members) <= 32 * bundle.MIB, "expanded_evidence_bound")
        for row in members:
            parts = row.filename.rstrip("/").split("/")
            require(all(part not in ("", ".", "..") for part in parts) and "\\" not in row.filename and "\0" not in row.filename,
                    "confined_evidence_path_required")
            require(not row.flag_bits & 1 and row.file_size <= 8 * bundle.MIB
                    and row.compress_type in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED)
                    and stat.S_IFMT(row.external_attr >> 16) in (0, stat.S_IFREG, stat.S_IFDIR), "ordinary_evidence_required")
        require(archive.testzip() is None, "original_evidence_crc_failure")
        present = {row.filename for row in members}
        for name in names:
            if name not in present:
                continue
            require(not archive.getinfo(name).is_dir() and archive.getinfo(name).file_size <= 65536
                    and stat.S_IFMT(archive.getinfo(name).external_attr >> 16) in (0, stat.S_IFREG), "bounded_original_document_required")
            target = out / "original" / name
            target.parent.mkdir(parents=True, mode=0o700, exist_ok=True)
            for parent in (out / "original", out / "original/ts-client", target.parent):
                parent.chmod(0o700)
            with target.open("xb") as stream:
                stream.write(archive.read(name))
            target.chmod(0o600)
    result = json.loads(bundle.run(["node", "client-fixture/tools/failed-create-diagnostics.ts", "--cold-create-eligibility",
        str(out / "original/ts-client"), artifact_id, digest, json.dumps(source)], 30))
    save("eligibility.json", result)
    save("source.json", {"source": source, "failureArtifactId": os.environ["FAILURE_ARTIFACT_ID"],
        "failureZipSha256": os.environ["FAILURE_ARTIFACT_DIGEST"].removeprefix("sha256:"),
        "exportArtifactId": artifact_id, "exportZipSha256": digest, "originalFailureUnchanged": True})
    if result["eligible"]:
        download("native-development-export", artifact_id, digest, bundle.TOTAL, source, token)
    output("eligible", str(result["eligible"]).lower())
    print(json.dumps(result))


def stage():
    require(json.loads((out / "eligibility.json").read_text())["eligible"] is True, "eligible_failure_required")
    require(json.loads((out / "source.json").read_text())["source"] == bundle.source(), "current_source_required")
    assets = work / "verified-export"
    bundle.extract(work / "native-development-export.zip", os.environ["EXPORT_ARTIFACT_DIGEST"].removeprefix("sha256:"), assets)
    manifest = json.loads((assets / "manifest.json").read_text())
    build = bundle.file_fact(work / "build.jsonl", 4 * bundle.MIB)
    messages = [json.loads(line) for line in (work / "build.jsonl").read_text().splitlines()]
    binaries = [row["executable"] for row in messages if row.get("reason") == "compiler-artifact"
                and row["target"]["name"] == "native_keeper" and row["target"]["kind"] == ["test"] and row.get("executable")]
    require(len(binaries) == 1, "one_original_native_keeper_test_binary_required")
    target = Path(os.environ["CARGO_TARGET_DIR"])
    harness = {str(path): bundle.file_fact(path, 64 * bundle.MIB) for path in
               [Path(binaries[0]), target / "debug/custody-daemon-relay-fixture", target / "debug/custody-controller-fixture"]}
    save("before-effects.json", {"source": manifest["source"], "manifestSha256": bundle.file_fact(assets / "manifest.json", 65536)["sha256"],
        "files": manifest["files"], "tuple": manifest["tuple"], "harness": harness, "buildLog": build, "imageLoadRequested": False})
    docker, curl = str(Path(shutil.which("docker")).resolve()), str(Path(shutil.which("curl")).resolve())
    config = work / "docker-config"
    config.mkdir(mode=0o700)
    args = [docker, "--host", "unix:///var/run/docker.sock", "--config", str(config)]
    save("image-load-intent.json", {"imageId": manifest["tuple"]["imageId"], "originalLoadOutcome": "unknown", "noImageRemovalAuthority": True})
    loaded = bundle.run(args + ["image", "load", "--input", str(assets / "node-image.tar")], 120)
    (out / "image-load.log").write_text(loaded)
    images = json.loads(bundle.run(args + ["image", "inspect", manifest["tuple"]["imageId"]], 3))
    require(len(images) == 1 and images[0]["Id"] == manifest["tuple"]["imageId"]
            and images[0]["Os"] == "linux" and images[0]["Architecture"] == "amd64", "original_loaded_image_mismatch")
    save("loaded-image.json", images[0])
    evidence = out / "sample"
    evidence.mkdir(mode=0o700)
    (evidence / "curl-version.txt").write_text(bundle.run([curl, "-q", "--version"], 3))
    (evidence / "curl-sha256.txt").write_text(bundle.file_fact(Path(curl), 64 * bundle.MIB)["sha256"] + "\n")
    for name, value in {"CUSTODY_COLD_CREATE_CASE": selected, "NATIVE_KEEPER_EXECUTABLE": str(assets / "keeper"),
            "CUSTODY_COLD_EXPORT_MANIFEST": str(assets / "manifest.json"),
            "CUSTODY_COLD_EXPORT_MANIFEST_SHA256": bundle.file_fact(assets / "manifest.json", 65536)["sha256"],
            "NATIVE_KEEPER_EVIDENCE": str(evidence), "NATIVE_KEEPER_IMAGE": manifest["tuple"]["imageId"],
            "NATIVE_KEEPER_DOCKER": docker, "NATIVE_KEEPER_CURL": curl, "NATIVE_KEEPER_ENDPOINT": "unix:///var/run/docker.sock"}.items():
        output(name, value, "GITHUB_ENV")
    output("test_executable", binaries[0])


def finish():
    status = os.environ["COLD_TEST_OUTCOME"]
    result = {"status": "FAILED", "diagnosticOnly": True, "originalNativeGateUnchanged": True, "sampleOutcome": status}
    if status == "success":
        log = out / "sample.log"
        require(log.stat().st_size <= 8 * bundle.MIB, "bounded_sample_log_required")
        require(log.read_text().count("test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 8 filtered out;") == 1,
                "one_actual_exact_c02_required")
        root = out / "sample/c02-relay-pass"
        require(sorted(path.name for path in (out / "sample").iterdir()) ==
                ["c02-relay-pass", "curl-sha256.txt", "curl-version.txt"], "paired_pass_only_required")
        observation_fact = bundle.file_fact(root / "create-ack-observation.json", 65536)
        require(f"test {test_name} ... " in log.read_text(), "exact_c02_name_required")
        observation = json.loads((root / "create-ack-observation.json").read_text())
        require(observation["case"] == "paired_pass" and observation["actual_docker_events"] is None
                and observation["eventHistoryQualified"] is False, "cold_history_not_qualified")
        exchanges = [row for row in observation["relay"]["requests"] if row["method"] == "POST"]
        require(len(exchanges) == 1, "one_original_create_required")
        names = ["connection_accepted", "request_complete", "forward_started", "forward_returned",
                 "response_complete", "delivery_started", "delivery_returned"]
        phases = {name: exchanges[0][name + "_monotonic_ms"] for name in names}
        values = list(phases.values())
        complete = all(type(value) is int for value in values) and values == sorted(values)
        result.update(status="MEASURED" if complete else "MEASUREMENT_INCOMPLETE", phases=phases,
            bootId=observation["relay"]["boot_id"], eventHistoryQualified=False,
            log=bundle.file_fact(log, 8 * bundle.MIB), observation=observation_fact)
    require(not bundle.run(["git", "status", "--porcelain=v1", "--untracked-files=no"]).strip(), "unchanged_tracked_source_required")
    save("measurement.json", result)
    print(json.dumps(result))


if sys.argv[1:] == ["prepare"]:
    prepare()
elif sys.argv[1:] == ["stage"]:
    stage()
elif sys.argv[1:] == ["finish"]:
    finish()
else:
    raise SystemExit("only closed prepare/stage/finish are supported")
