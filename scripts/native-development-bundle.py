#!/usr/bin/env python3
"""Closed native TEST assets only; no workload or image-removal authority."""
import hashlib
from contextlib import ExitStack
import json
import os
from pathlib import Path
import platform
import re
import resource
import selectors
import shutil
import stat
import subprocess
import sys
import time
import zipfile

MIB = 1024 * 1024
TOTAL = 650 * MIB
LIMITS = {"keeper": 64 * MIB, "init": 64 * MIB, "node-image.tar": 512 * MIB,
          "payload.mjs": 4096, "bootstrap.mjs": 16384, "client.tgz": 65536,
          "contract.tgz": 16384, "notices.txt": 4 * MIB, "manifest.json": 65536}
MODES = {name: 0o755 if name in ("keeper", "init") else 0o644 for name in LIMITS}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def hashed(stream, limit):
    digest, count = hashlib.sha256(), 0
    while block := stream.read(65536):
        count += len(block)
        require(count <= limit, "bounded_asset_required")
        digest.update(block)
    return {"sha256": digest.hexdigest(), "bytes": count}


def file_fact(path, limit):
    require(stat.S_ISREG(path.lstat().st_mode), "ordinary_file_required")
    with path.open("rb") as stream:
        return hashed(stream, limit)


def run(args, seconds=30, output_limit=65536, file_limit=TOTAL):
    def bounds():
        resource.setrlimit(resource.RLIMIT_FSIZE, (file_limit, file_limit))
    child = subprocess.Popen(args, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                             env={**os.environ, "LC_ALL": "C"}, preexec_fn=bounds)
    output, until = bytearray(), time.monotonic() + seconds
    try:
        with selectors.DefaultSelector() as selected:
            selected.register(child.stdout, selectors.EVENT_READ)
            while selected.get_map():
                require(time.monotonic() < until, "original_command_deadline_unknown")
                for key, _ in selected.select(min(0.1, max(0, until - time.monotonic()))):
                    block = os.read(key.fd, 65536)
                    if not block:
                        selected.unregister(key.fileobj)
                    output.extend(block)
                    require(len(output) <= output_limit, "original_command_output_bound")
        code = child.wait(timeout=max(0.01, until - time.monotonic()))
        require(code == 0, f"original_command_failed:{code}:{output[-2048:].decode(errors='replace')}")
        return output.decode("utf8")
    finally:
        if child.poll() is None:
            child.kill()
            child.wait(timeout=5)
        child.stdout.close()


def host():
    os_release = dict(line.split("=", 1) for line in Path("/etc/os-release").read_text().splitlines() if "=" in line)
    require(os_release.get("ID", "").strip('"') == "ubuntu"
            and os_release.get("VERSION_ID", "").strip('"') == "24.04"
            and platform.machine() == "x86_64", "fixed_ubuntu_24_04_x64_required")
    image = os.environ.get("ImageVersion")
    require(image, "observed_runner_image_required")
    return {"os": "ubuntu-24.04", "arch": "x86_64", "runnerImage": image,
            "loaderCache": file_fact(Path("/etc/ld.so.cache"), MIB)}


def elf(path):
    header = run(["readelf", "-hW", str(path)])
    require("ELF64" in header and "Advanced Micro Devices X86-64" in header, "fixed_elf64_x64_required")
    program, dynamic = run(["readelf", "-lW", str(path)]), run(["readelf", "-dW", str(path)])
    require(not re.search(r"\((?:RPATH|RUNPATH)\)", dynamic), "ambient_elf_search_path_refused")
    interpreter = re.findall(r"Requesting program interpreter: ([^\]]+)", program)
    require(interpreter == ["/lib64/ld-linux-x86-64.so.2"], "fixed_elf_interpreter_required")
    return {"interpreter": interpreter[0], "needed": re.findall(r"\(NEEDED\).*\[([^\]]+)\]", dynamic)}


def source():
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
    checkout = run(["git", "rev-parse", "HEAD"]).strip()
    return {"repository": os.environ["GITHUB_REPOSITORY"], "run": os.environ["GITHUB_RUN_ID"],
            "attempt": os.environ["GITHUB_RUN_ATTEMPT"], "checkout": checkout,
            "head": event.get("pull_request", {}).get("head", {}).get("sha", checkout),
            "tree": run(["git", "rev-parse", "HEAD^{tree}"]).strip()}


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n")


def tuple_binding(manifest):
    files, node = manifest["files"], manifest["tuple"]
    require(re.fullmatch(r"sha256:[a-f0-9]{64}", node["imageId"])
            and re.fullmatch(r"node@sha256:[a-f0-9]{64}", node["baseDigest"]), "immutable_node_image_required")
    require(files["keeper"]["sha256"] == manifest["keeperSha256"]
            and files["init"]["sha256"] == node["initSha256"]
            and files["bootstrap.mjs"]["sha256"] == node["bootstrapSha256"]
            and files["payload.mjs"]["sha256"] == node["payloadSha256"] == node["expectedPayloadSha256"], "same_qualified_tuple_required")


def export():
    evidence = Path(os.environ["NATIVE_KEEPER_EVIDENCE"])
    summary = json.loads((evidence / "ts-client/summary.json").read_text())
    require(summary["status"] == "passed" and summary["nativeTests"] == 11, "original_signed_qualification_required")
    identity = source()
    require(summary["head"] == identity["checkout"] and summary["tree"] == identity["tree"], "original_source_mismatch")
    directory = Path(os.environ["RUNNER_TEMP"]) / "custody-node-development-export"
    directory.mkdir(mode=0o700)
    inputs = {"keeper": Path(os.environ["NATIVE_KEEPER_EXECUTABLE"]), "init": Path(os.environ["NATIVE_KEEPER_INIT_EXECUTABLE"]),
              "payload.mjs": Path(os.environ["NATIVE_KEEPER_NODE_PAYLOAD"]), "bootstrap.mjs": evidence.parent / "node/bootstrap.mjs",
              "client.tgz": evidence / "ts-client/archives/custody-fixture-client-0.0.0.tgz",
              "contract.tgz": evidence / "ts-client/archives/custody-fixture-contract-0.0.0.tgz"}
    for name, path in inputs.items():
        file_fact(path, LIMITS[name])
        with path.open("rb") as src, (directory / name).open("xb") as dst:
            size = 0
            while block := src.read(65536):
                size += len(block)
                require(size <= LIMITS[name], "producer_asset_changed_beyond_bound")
                dst.write(block)
        (directory / name).chmod(MODES[name])
    abi = {"host": host(), "keeperElf": elf(inputs["keeper"]), "guestInitElf": elf(inputs["init"]),
           "compiler": run(["rustc", "+1.97.1", "--version", "--verbose"])}
    # Only the original trusted producer binary is inspected with ldd. A consumer
    # hashes this exact recorded system closure before any native binary launch.
    linked = run(["ldd", str(inputs["keeper"])])
    require("not found" not in linked, "unresolved_producer_abi")
    paths = sorted({str(Path(path).resolve()) for path in re.findall(r"(/[^\s]+)\s+\(", linked)})
    require(1 <= len(paths) <= 16, "bounded_system_closure_required")
    abi["systemFiles"] = [{"path": path, **file_fact(Path(path), 64 * MIB)} for path in paths]
    # Notices cover the qualified Linux target, without fetching unused Windows crates.
    cargo = json.loads(run(["cargo", "+1.97.1", "metadata", "--locked", "--offline", "--format-version", "1",
                           "--filter-platform", "x86_64-unknown-linux-gnu",
                           "--manifest-path", "init-fixture/Cargo.toml"], output_limit=MIB))
    notices = [Path("LICENSE").read_text(), Path(os.environ["NATIVE_KEEPER_TINI_LICENSE"]).read_text()]
    for package in cargo["packages"]:
        for path in sorted(Path(package["manifest_path"]).parent.iterdir()):
            if path.is_file() and path.name.upper().startswith(("LICENSE", "COPYRIGHT", "NOTICE")):
                fact = file_fact(path, 256 * 1024)
                notices.append(f"\n{package['name']} {package['version']} {path.name} {fact['sha256']}\n" + path.read_text())
    (directory / "notices.txt").write_text("\n".join(notices))
    image = summary["nodeTuple"]["imageId"]
    run([os.environ["NATIVE_KEEPER_DOCKER"], "--host", os.environ["NATIVE_KEEPER_ENDPOINT"],
         "image", "save", "--output", str(directory / "node-image.tar"), image], 120, file_limit=LIMITS["node-image.tar"])
    files = {name: {**file_fact(directory / name, LIMITS[name]), "mode": MODES[name]} for name in LIMITS if name != "manifest.json"}
    manifest = {"schema": "closed-native-development-export-v1", "productionArtifact": False,
                "source": identity, "abi": abi, "tuple": summary["nodeTuple"], "packages": summary["packages"],
                "keeperSha256": summary["artifact"]["keeper"]["sha256"], "files": files}
    tuple_binding(manifest)
    write_json(directory / "manifest.json", manifest)
    require(sum(file_fact(directory / name, LIMITS[name])["bytes"] for name in LIMITS) <= TOTAL, "expanded_bundle_bound")
    with open(os.environ["GITHUB_OUTPUT"], "a") as output:
        output.write(f"export_directory={directory}\nexport_source={json.dumps(identity, separators=(',', ':'))}\n")
    print(json.dumps({"export": str(directory), "source": identity, "files": files}))


def extract(archive, expected_digest, target):
    require(re.fullmatch(r"[a-f0-9]{64}", expected_digest), "external_zip_digest_required")
    require(stat.S_ISREG(archive.lstat().st_mode), "ordinary_zip_required")
    with ExitStack() as scope:
        raw = scope.enter_context(archive.open("rb"))
        require(hashed(raw, TOTAL)["sha256"] == expected_digest, "external_zip_digest_mismatch")
        raw.seek(0)
        expected_source = json.loads(os.environ["CUSTODY_EXPORT_SOURCE"])
        bundle = scope.enter_context(zipfile.ZipFile(raw))
        members = bundle.infolist()
        require(len(members) == len(LIMITS) and {row.filename for row in members} == set(LIMITS), "exact_member_census_required")
        require(sum(row.file_size for row in members) <= TOTAL, "expanded_bundle_bound")
        for row in members:
            require(stat.S_ISREG(row.external_attr >> 16) and not row.is_dir() and not row.flag_bits & 1
                    and row.compress_type in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED)
                    and 0 <= row.file_size <= LIMITS[row.filename], "ordinary_bounded_member_required")
        manifest = json.loads(bundle.read("manifest.json"))
        require(manifest["schema"] == "closed-native-development-export-v1" and manifest["productionArtifact"] is False,
                "development_bundle_required")
        require(manifest["source"] == expected_source, "externally_pinned_source_required")
        require(expected_source["tree"] == run(["git", "rev-parse", "HEAD^{tree}"]).strip(), "same_qualified_harness_tree_required")
        require(set(manifest["files"]) == set(LIMITS) - {"manifest.json"}, "exact_file_facts_required")
        tuple_binding(manifest)
        for name, fact in manifest["files"].items():
            with bundle.open(name) as stream:
                require(hashed(stream, LIMITS[name]) == {"sha256": fact["sha256"], "bytes": fact["bytes"]}
                        and fact["mode"] == MODES[name], "member_identity_mismatch")
        require(manifest["abi"]["host"] == host(), "observed_fixed_host_abi_required")
        system = manifest["abi"]["systemFiles"]
        require(1 <= len(system) <= 16 and len({row["path"] for row in system}) == len(system), "bounded_system_closure_required")
        for row in system:
            path = Path(row["path"])
            require(str(path).startswith(("/usr/lib/", "/usr/lib64/", "/lib/", "/lib64/")) and str(path.resolve()) == str(path)
                    and file_fact(path, 64 * MIB) == {"sha256": row["sha256"], "bytes": row["bytes"]}, "system_abi_identity_mismatch")
        # All members and the system ABI are checked before writing any member.
        target.mkdir(mode=0o700)
        for name in LIMITS:
            with bundle.open(name) as src, (target / name).open("xb") as dst:
                shutil.copyfileobj(src, dst, 65536)
            (target / name).chmod(MODES[name])
    require(elf(target / "keeper") == manifest["abi"]["keeperElf"], "relocated_keeper_elf_mismatch")
    require(elf(target / "init") == manifest["abi"]["guestInitElf"], "relocated_guest_elf_mismatch")
    print(json.dumps({"externalZipSha256": expected_digest, "source": expected_source, "abi": "exact-observed-host", "extracted": len(LIMITS)}))


if __name__ == "__main__":
    if sys.argv[1:] == ["export"]:
        export()
    elif len(sys.argv) == 5 and sys.argv[1] == "extract":
        extract(Path(sys.argv[2]), sys.argv[3], Path(sys.argv[4]))
    else:
        raise SystemExit("only closed export or exact externally pinned extract is supported")
