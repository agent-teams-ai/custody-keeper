#!/usr/bin/env python3
"""Export this job's selected native development tools, never a user home.

This Python standard-library build helper packages files and calls the already
selected Rust tools. It does not implement a native client, product custody,
qualification verdict or compiler. Native tests keep their original checkout.
"""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import stat
import subprocess
import tarfile
import tomllib


TOOLCHAIN_LIMIT = 1536 * 1024 * 1024
VENDOR_LIMIT = 256 * 1024 * 1024
ARCHIVE_LIMIT = 512 * 1024 * 1024
LEGAL_LIMIT = 16 * 1024 * 1024
ROOT = Path(__file__).resolve().parent.parent
WORKSPACE = ROOT / "fixture-oracle"


def digest(path: Path) -> str:
    with path.open("rb") as handle:
        return hashlib.file_digest(handle, "sha256").hexdigest()


def run(arguments: list[str], *, environment: dict[str, str] | None = None) -> str:
    return subprocess.run(
        arguments,
        cwd=WORKSPACE,
        env=environment,
        text=True,
        stdout=subprocess.PIPE,
        check=True,
        timeout=480,
    ).stdout.strip()


def inventory(root: Path, limit: int, selected: list[str] | None = None) -> tuple[list[dict], int]:
    """Reject special files and links escaping the bounded exported root."""
    rows = []
    total = 0
    starts = [root / name for name in selected] if selected is not None else [root]
    for start in starts:
        if start.is_symlink() or not start.is_dir():
            raise ValueError("export root must be an actual directory")
        start.resolve(strict=True).relative_to(root.resolve(strict=True))
        for directory, directories, files in os.walk(start, followlinks=False):
            for name in sorted(directories + files):
                path = Path(directory) / name
                relative = path.relative_to(root).as_posix()
                info = path.lstat()
                row = {"path": relative, "mode": stat.S_IMODE(info.st_mode)}
                if stat.S_ISLNK(info.st_mode):
                    target = os.readlink(path)
                    if Path(target).is_absolute():
                        raise ValueError(f"absolute exported symlink: {relative}")
                    path.resolve(strict=True).relative_to(root.resolve())
                    row.update(type="symlink", target=target)
                elif stat.S_ISDIR(info.st_mode):
                    row.update(type="directory")
                elif stat.S_ISREG(info.st_mode):
                    total += info.st_size
                    if total > limit:
                        raise ValueError(f"expanded export exceeds {limit} bytes")
                    if info.st_mode & (stat.S_ISUID | stat.S_ISGID):
                        raise ValueError(f"privileged exported file: {relative}")
                    row.update(type="file", bytes=info.st_size, sha256=digest(path))
                else:
                    raise ValueError(f"special exported file: {relative}")
                rows.append(row)
    return sorted(rows, key=lambda row: row["path"]), total


def write_json(path: Path, value: dict) -> None:
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")


def compression_timeout(_signal: int, _frame: object) -> None:
    raise TimeoutError("offline archive compression exceeded 240 seconds")


def main() -> None:
    selection = tomllib.loads((WORKSPACE / "rust-toolchain.toml").read_text())
    selected = selection["toolchain"]["channel"]
    if selected != "1.97.1":
        raise ValueError("this reviewed export selects only Rust 1.97.1")
    run_id = os.environ["GITHUB_RUN_ID"]
    attempt = os.environ["GITHUB_RUN_ATTEMPT"]
    if not re.fullmatch(r"[0-9]+", run_id) or not re.fullmatch(r"[1-9][0-9]*", attempt):
        raise ValueError("invalid original workflow identity")
    runner_temp = Path(os.environ["RUNNER_TEMP"]).resolve(strict=True)
    stage = runner_temp / f"custody-native-tooling-{run_id}-{attempt}"
    stage.mkdir(mode=0o700, exist_ok=False)
    payload = stage / "payload"
    payload.mkdir(mode=0o700)
    publish = stage / "publish"
    publish.mkdir(mode=0o700)

    rustc = Path(run(["rustup", "which", "--toolchain", selected, "rustc"]))
    toolchain = rustc.resolve(strict=True).parent.parent
    versions = {
        "rustc": run([str(rustc), "--version", "--verbose"]),
        "cargo": run([str(toolchain / "bin/cargo"), "--version"]),
        "rustfmt": run([str(toolchain / "bin/rustfmt"), "--version"]),
        "clippy": run([str(toolchain / "bin/clippy-driver"), "--version"]),
    }
    if "release: 1.97.1" not in versions["rustc"].splitlines():
        raise ValueError("selected compiler release mismatch")
    if "host: x86_64-unknown-linux-gnu" not in versions["rustc"].splitlines():
        raise ValueError("the export supports only the observed Linux x86-64 host")
    if Path(run([str(rustc), "--print", "sysroot"])).resolve() != toolchain:
        raise ValueError("compiler sysroot differs from selected toolchain")

    exported_toolchain = payload / "toolchain"
    exported_toolchain.mkdir()
    selected_directories = [name for name in ["bin", "lib", "libexec"]
                            if (toolchain / name).is_dir()]
    if not {"bin", "lib"}.issubset(selected_directories):
        raise ValueError("required toolchain bin/lib directories are missing")
    # Measure and check the selected source before copying any large tree.
    source_files, source_bytes = inventory(toolchain, TOOLCHAIN_LIMIT, selected_directories)
    for name in selected_directories:
        source = toolchain / name
        shutil.copytree(source, exported_toolchain / name, symlinks=True)
    copied_files, _ = inventory(exported_toolchain, TOOLCHAIN_LIMIT, selected_directories)
    if copied_files != source_files:
        raise ValueError("staged compiler files differ from the actual selected toolchain")
    legal_bytes = 0
    for source in sorted(toolchain.rglob("*")):
        relative = source.relative_to(toolchain)
        if relative.parts[0] in ["bin", "lib", "libexec"] or not source.is_file():
            continue
        is_legal = source.name.upper().startswith(("LICENSE", "COPYRIGHT", "NOTICE"))
        is_legal |= any(part.lower() in ["license", "licenses"] for part in relative.parts)
        if not is_legal:
            continue
        source.resolve(strict=True).relative_to(toolchain)
        legal_bytes += source.stat().st_size
        if legal_bytes > LEGAL_LIMIT or source_bytes + legal_bytes > TOOLCHAIN_LIMIT:
            raise ValueError("component license export exceeds its bound")
        destination = exported_toolchain / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, destination, follow_symlinks=False)
    if legal_bytes == 0:
        raise ValueError("selected toolchain's redistribution licenses were not found")
    _, toolchain_bytes = inventory(exported_toolchain, TOOLCHAIN_LIMIT)

    # A fresh job-owned cargo home is useful to subsequent native gates but is
    # never part of the exported payload. No home config, auth or cache is copied.
    cargo_home = stage / "cargo-home"
    cargo_home.mkdir(mode=0o700)
    environment = dict(os.environ)
    environment["CARGO_HOME"] = str(cargo_home)
    environment["RUSTC"] = str(toolchain / "bin/rustc")
    vendor = payload / "vendor"
    lock_before = digest(WORKSPACE / "Cargo.lock")
    vendor_config = run([
        str(toolchain / "bin/cargo"), "vendor", "--locked", "--versioned-dirs", str(vendor)
    ], environment=environment)
    if digest(WORKSPACE / "Cargo.lock") != lock_before:
        raise ValueError("vendoring changed the original lock")
    locked = tomllib.loads((WORKSPACE / "Cargo.lock").read_text())["package"]
    packages = [package for package in locked if "source" in package]
    if any(package["source"] != "registry+https://github.com/rust-lang/crates.io-index"
           for package in packages):
        raise ValueError("reviewed exporter accepts only the original crates.io lock")
    expected = {f'{package["name"]}-{package["version"]}': package for package in packages}
    if {path.name for path in vendor.iterdir()} != set(expected):
        raise ValueError("vendored package closure differs from the exact lock")
    for name, package in expected.items():
        checksum = json.loads((vendor / name / ".cargo-checksum.json").read_text())
        if checksum["package"] != package["checksum"]:
            raise ValueError(f"vendored package checksum differs from lock: {name}")
    _, vendor_bytes = inventory(vendor, VENDOR_LIMIT)
    metadata = payload / "metadata"
    metadata.mkdir()
    for name in ["Cargo.lock", "rust-toolchain.toml"]:
        shutil.copyfile(WORKSPACE / name, metadata / name)
    (metadata / "original-vendor-config.toml.txt").write_text(vendor_config + "\n")
    identity = {
        "schema": "native-development-tooling/v1",
        "productionArtifact": False,
        "repository": os.environ["GITHUB_REPOSITORY"],
        "sourceCommit": run(["git", "rev-parse", "HEAD"]),
        "sourceTree": run(["git", "rev-parse", "HEAD^{tree}"]),
        "workflowRunId": run_id,
        "workflowRunAttempt": attempt,
        "runnerImageOS": os.environ.get("ImageOS"),
        "runnerImageVersion": os.environ.get("ImageVersion"),
        "toolchain": selected,
        "host": "x86_64-unknown-linux-gnu",
        "versions": versions,
        "cargoLockSha256": lock_before,
        "registryPackages": len(packages),
        "expandedToolchainBytes": toolchain_bytes,
        "expandedVendorBytes": vendor_bytes,
        "legalBytesOutsideBinLib": legal_bytes,
        "nativeQualification": "NOT_ASSERTED_BY_TOOLING_EXPORT",
    }
    write_json(metadata / "identity.json", identity)
    if run(["git", "status", "--porcelain=v1", "--untracked-files=no"]):
        raise ValueError("original checked-out source changed during export")
    files, expanded_bytes = inventory(payload, TOOLCHAIN_LIMIT + VENDOR_LIMIT + LEGAL_LIMIT)
    manifest = publish / "payload-manifest.json"
    write_json(manifest, {"schema": "native-tooling-files/v1", "files": files,
                          "expandedRegularFileBytes": expanded_bytes})
    archive = publish / "native-offline-rust.tar.xz"
    signal.signal(signal.SIGALRM, compression_timeout)
    signal.alarm(240)
    try:
        with tarfile.open(archive, "w:xz", preset=3) as output:
            output.add(payload, arcname="native-offline-rust")
    finally:
        signal.alarm(0)
    if archive.stat().st_size > ARCHIVE_LIMIT:
        raise ValueError("compressed tooling archive exceeds 512 MiB; do not upload")
    export = {**identity, "archiveBytes": archive.stat().st_size,
              "archiveSha256": digest(archive), "manifestSha256": digest(manifest)}
    write_json(publish / "export.json", export)
    with Path(os.environ["GITHUB_OUTPUT"]).open("a") as output:
        output.write(f"ready=true\ndirectory={publish}\narchive_sha256={export['archiveSha256']}\n")
    with Path(os.environ["GITHUB_ENV"]).open("a") as output:
        output.write(f"CARGO_HOME={cargo_home}\n")
    print(json.dumps(export, indent=2))


if __name__ == "__main__":
    main()
