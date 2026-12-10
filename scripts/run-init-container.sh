#!/usr/bin/env bash
# Owned disposable init container and the host keeper TEST carrier profile.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
native_init_evidence="$PWD/evidence/init"
if test -n "${KEEPER_INIT_EVIDENCE+x}"; then
  native_init_evidence="$(python3 - "$KEEPER_INIT_EVIDENCE" "$PWD" <<'PYEVIDENCE'
import pathlib, sys
raw, source = sys.argv[1:]
destination = pathlib.Path(raw)
consumer = pathlib.Path(source).resolve(strict=True)
if not destination.is_absolute() or str(destination) != raw or not raw.isprintable():
    raise SystemExit('external init evidence must be an absolute canonical path')
if destination == consumer or consumer in destination.parents:
    raise SystemExit('external init evidence must stay outside the source checkout')
parent = destination.parent
if not parent.is_dir() or parent.resolve(strict=True) != parent:
    raise SystemExit('external init evidence requires an existing canonical parent')
if destination.exists() or destination.is_symlink():
    raise SystemExit('external init evidence must be fresh')
destination.mkdir(mode=0o700)
print(destination)
PYEVIDENCE
)"
fi
native_init_root="$(mktemp -d "${RUNNER_TEMP:-/tmp}/custody-init-test.XXXXXXXX")"
native_init_container=''
mkdir -p "$native_init_evidence" "$native_init_root/context" "$native_init_root/tini-config"
mkdir -p "$native_init_evidence/keeper"
cleanup() {
  native_init_cleanup_status=$?
  trap - EXIT
  if test -n "$native_init_container"; then
    if ! docker inspect "$native_init_container" > "$native_init_evidence/container-final.json"; then
      native_init_cleanup_status=1
    fi
    if ! docker rm --force "$native_init_container" > "$native_init_evidence/container-removal.txt"; then
      native_init_cleanup_status=1
    fi
  fi
  rm -rf -- "$native_init_root"
  exit "$native_init_cleanup_status"
}
trap cleanup EXIT

native_init_tini_source='de40ad007797e0dcd8b7126f27bb87401d224240'
git init -q "$native_init_root/tini-source"
git -C "$native_init_root/tini-source" remote add origin https://github.com/krallin/tini.git
git -C "$native_init_root/tini-source" fetch --depth=1 origin "$native_init_tini_source"
git -C "$native_init_root/tini-source" checkout --detach FETCH_HEAD
test "$(git -C "$native_init_root/tini-source" rev-parse HEAD)" = "$native_init_tini_source"
printf '#define TINI_VERSION "0.19.0"\n#define TINI_GIT " - git.de40ad0"\n' > "$native_init_root/tini-config/tiniConfig.h"
cc -std=gnu99 -Werror -Wextra -Wall -pedantic-errors -O2 -fstack-protector \
  --param=ssp-buffer-size=4 -Wformat -D_FORTIFY_SOURCE=2 \
  -I "$native_init_root/tini-config" -I "$native_init_root/tini-source/src" \
  "$native_init_root/tini-source/src/tini.c" \
  -Wl,-Bsymbolic-functions -Wl,-z,relro -Wl,-s -o "$native_init_root/context/tini"
"$native_init_root/context/tini" --version | tee "$native_init_evidence/tini.txt"
printf '%s\n' "$native_init_tini_source" >> "$native_init_evidence/tini.txt"
cc --version >> "$native_init_evidence/tini.txt"
cp "$native_init_root/tini-source/LICENSE" "$native_init_root/context/TINI-LICENSE"

export CARGO_TARGET_DIR="$native_init_root/target"
cargo +1.97.1 build --locked --manifest-path init-fixture/Cargo.toml
cargo +1.97.1 test --locked --manifest-path init-fixture/Cargo.toml --no-run --message-format=json > "$native_init_root/build.jsonl"
python3 - "$native_init_root/build.jsonl" "$native_init_root/context" "$native_init_root" <<'PY'
import json, pathlib, shutil, sys
messages = [json.loads(line) for line in pathlib.Path(sys.argv[1]).read_text().splitlines()]
executables = [m["executable"] for m in messages if m.get("reason") == "compiler-artifact"
               and m["target"]["name"] == "native_init" and m.get("executable")]
if len(executables) != 1:
    raise SystemExit("expected exactly the native integration-test binary")
shutil.copy2(executables[0], pathlib.Path(sys.argv[2]) / "native-init-tests")
keeper = [m["executable"] for m in messages if m.get("reason") == "compiler-artifact"
          and m["target"]["name"] == "native_keeper" and m.get("executable")]
if len(keeper) != 1:
    raise SystemExit("expected exactly the real host keeper integration-test binary")
shutil.copy2(keeper[0], pathlib.Path(sys.argv[3]) / "native-keeper-tests")
child_io = [m["executable"] for m in messages if m.get("reason") == "compiler-artifact"
            and m["target"]["name"] == "native_child_io" and m.get("executable")]
if len(child_io) != 1:
    raise SystemExit("expected exactly the main-thread child custody integration-test binary")
shutil.copy2(child_io[0], pathlib.Path(sys.argv[3]) / "native-child-io-tests")
relay_io = [m["executable"] for m in messages if m.get("reason") == "compiler-artifact"
            and m["target"]["name"] == "relay_io" and m.get("executable")]
if len(relay_io) != 1:
    raise SystemExit("expected exactly the private Unix relay control binary")
shutil.copy2(relay_io[0], pathlib.Path(sys.argv[3]) / "relay-io-tests")
client_protocol = [m["executable"] for m in messages if m.get("reason") == "compiler-artifact"
                   and m["target"]["name"] == "native_client_protocol" and m.get("executable")]
if len(client_protocol) != 1:
    raise SystemExit("expected exactly the native client negotiation test binary")
shutil.copy2(client_protocol[0], pathlib.Path(sys.argv[3]) / "native-client-protocol-tests")
PY
cp "$CARGO_TARGET_DIR/debug/custody-init-fixture" "$native_init_root/context/"
cp init-fixture/Dockerfile "$native_init_root/context/"
(cd "$native_init_root/context" && sha256sum tini custody-init-fixture native-init-tests Dockerfile) > "$native_init_evidence/binaries-sha256.txt"
(cd "$CARGO_TARGET_DIR/debug" && sha256sum custody-keeper-fixture custody-controller-fixture custody-daemon-relay-fixture) > "$native_init_evidence/keeper/binaries-sha256.txt"
(cd "$native_init_root" && sha256sum native-keeper-tests) >> "$native_init_evidence/keeper/binaries-sha256.txt"
(cd "$native_init_root" && sha256sum native-child-io-tests relay-io-tests) >> "$native_init_evidence/keeper/binaries-sha256.txt"
(cd "$native_init_root" && sha256sum native-client-protocol-tests) >> "$native_init_evidence/keeper/binaries-sha256.txt"

# Literal-wire original keeper processes qualify the pre-acquisition boundary.
# They do not supply a Docker target or replace the actual consumer E2E below.
export CUSTODY_CLIENT_PROTOCOL_EVIDENCE="$native_init_evidence/client-protocol"
mkdir -m 0700 "$CUSTODY_CLIENT_PROTOCOL_EVIDENCE"
timeout --signal=KILL 30s "$native_init_root/native-client-protocol-tests" --test-threads=1 --nocapture 2>&1 | tee "$native_init_evidence/client-protocol.log"
python3 - "$native_init_evidence/client-protocol.log" "$CUSTODY_CLIENT_PROTOCOL_EVIDENCE" <<'PYCLIENTPROTOCOL'
import json, pathlib, sys
expected = 'test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;'
if pathlib.Path(sys.argv[1]).read_text().count(expected) != 1:
    raise SystemExit('the four native client negotiation functions did not complete without skips')
reports = list(pathlib.Path(sys.argv[2]).glob('*/protocol-result.json'))
if len(reports) != 19 or not all(isinstance(json.loads(path.read_text()), dict) for path in reports):
    raise SystemExit('expected nineteen original pre-acquisition keeper observations')
PYCLIENTPROTOCOL

# Real keeper main-thread processes exercise original-handle I/O before Docker.
# These replace the two former worker-thread capture units, preserving their
# exact 500ms bounds, and add real wait-loss/descriptor/admission evidence.
timeout --signal=KILL 20s "$native_init_root/native-child-io-tests" --test-threads=1 --nocapture 2>&1 | tee "$native_init_evidence/keeper/child-io-tests.log"
python3 - "$native_init_evidence/keeper/child-io-tests.log" <<'PY'
import pathlib, sys
expected = 'test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;'
if pathlib.Path(sys.argv[1]).read_text().count(expected) != 1:
    raise SystemExit('the eight-case main-thread child custody profile did not complete without skips')
PY

# Actual private Unix relay controls are a required hosted OS gate. A local
# socket-policy refusal is neither a skip nor a substitute for this campaign.
export CUSTODY_RELAY_EVIDENCE="$native_init_evidence/relay-controls"
mkdir -m 0700 "$CUSTODY_RELAY_EVIDENCE"
timeout --signal=KILL 60s "$native_init_root/relay-io-tests" --test-threads=1 --nocapture 2>&1 | tee "$native_init_evidence/relay-controls.log"
python3 - "$native_init_evidence/relay-controls.log" "$CUSTODY_RELAY_EVIDENCE" <<'PYRELAY'
import json, pathlib, sys
expected = 'test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;'
if pathlib.Path(sys.argv[1]).read_text().count(expected) != 1:
    raise SystemExit('the nine Unix relay controls did not complete without skips')
reports = list(pathlib.Path(sys.argv[2]).glob('*/relay-report.json'))
if len(reports) != 15 or not all(isinstance(json.loads(path.read_text()), dict) for path in reports):
    raise SystemExit('expected fifteen original relay case reports')
PYRELAY

# Resolve the selected development base once, then build by immutable digest.
docker pull ubuntu:24.04
native_init_base="$(docker image inspect ubuntu:24.04 --format '{{index .RepoDigests 0}}')"
case "$native_init_base" in ubuntu@sha256:????????????????????????????????????????????????????????????????) ;;
  *) printf 'Expected immutable Ubuntu fixture base: %s\n' "$native_init_base" >&2; exit 1 ;;
esac
printf '%s\n' "$native_init_base" > "$native_init_evidence/base-image.txt"
docker image inspect "$native_init_base" > "$native_init_evidence/base-image.json"
docker build --build-arg "BASE_IMAGE=$native_init_base" --iidfile "$native_init_root/image-id" "$native_init_root/context"
native_init_image="$(cat "$native_init_root/image-id")"
docker image inspect "$native_init_image" > "$native_init_evidence/image.json"
docker version > "$native_init_evidence/docker-version.txt"
docker version --format '{{json .Client}}' > "$native_init_evidence/docker-client.json"
python3 - "$native_init_evidence/docker-client.json" <<'PYCLIENT'
import json, pathlib, sys
client = json.loads(pathlib.Path(sys.argv[1]).read_text())
if client.get('Version') != '28.0.4' or client.get('ApiVersion') != '1.48':
    raise SystemExit('the reviewed Docker CLI 28.0.4 / API 1.48 TEST profile is required')
PYCLIENT
native_init_container="$(docker create --network none --read-only --cap-drop ALL \
  --security-opt no-new-privileges --memory 128m --pids-limit 64 --cpus 1 \
  --tmpfs /tmp:rw,noexec,nosuid,nodev,size=32m --stop-timeout 3 "$native_init_image")"
printf '%s\n' "$native_init_container" > "$native_init_evidence/container-id.txt"
docker inspect "$native_init_container" > "$native_init_evidence/container-before.json"
timeout --signal=TERM --kill-after=5s 90s docker start --attach "$native_init_container" 2>&1 | tee "$native_init_evidence/native-tests.log"
native_init_status="$(docker wait "$native_init_container")"
printf '%s\n' "$native_init_status" > "$native_init_evidence/container-exit.txt"
test "$native_init_status" = '0'
python3 - "$native_init_evidence/native-tests.log" <<'PY'
import pathlib, sys
expected = 'test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;'
if pathlib.Path(sys.argv[1]).read_text().count(expected) != 1:
    raise SystemExit('the selected six-case native profile did not complete without skips')
PY

# The test binary runs on the host. Only Tini/init and its closed synthetic
# child run in each independently identified disposable container.
export NATIVE_KEEPER_DOCKER="$(command -v docker)"
readlink -f "$NATIVE_KEEPER_DOCKER" > "$native_init_evidence/keeper/docker-executable.txt"
sha256sum "$NATIVE_KEEPER_DOCKER" > "$native_init_evidence/keeper/docker-sha256.txt"
export NATIVE_KEEPER_CURL="$(readlink -f "$(command -v curl)")"
"$NATIVE_KEEPER_CURL" -q --version > "$native_init_evidence/keeper/curl-version.txt"
sha256sum "$NATIVE_KEEPER_CURL" > "$native_init_evidence/keeper/curl-sha256.txt"
export NATIVE_KEEPER_ENDPOINT="$(docker context inspect --format '{{.Endpoints.docker.Host}}')"
case "$NATIVE_KEEPER_ENDPOINT" in unix:///*) ;;
  *) printf 'Expected explicit local Docker TEST endpoint\n' >&2; exit 1 ;;
esac
export NATIVE_KEEPER_IMAGE="$native_init_image"
export NATIVE_KEEPER_EVIDENCE="$native_init_evidence/keeper"
export NATIVE_KEEPER_EXECUTABLE="$CARGO_TARGET_DIR/debug/custody-keeper-fixture"
export NATIVE_KEEPER_INIT_EXECUTABLE="$CARGO_TARGET_DIR/debug/custody-init-fixture"
# Aggregate TEST ceiling only: 35 keeper attempts, six lifecycle functions plus
# the original eight carrier scenarios, independent readback and a real 30s
# expired-preparation recovery window. Create-only 8s, other commands 3s,
# hello 2s, workload <=5s
# and each cleanup-attempt authority remain unchanged. The 15min job is retained.
timeout --signal=KILL 600s "$native_init_root/native-keeper-tests" --test-threads=1 --nocapture 2>&1 | tee "$native_init_evidence/keeper/native-tests.log"
python3 - "$native_init_evidence/keeper/native-tests.log" <<'PY'
import pathlib, sys
expected = 'test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;'
if pathlib.Path(sys.argv[1]).read_text().count(expected) != 1:
    raise SystemExit('the nine-function real host keeper profile did not complete without skips')
PY
# Keep the synthetic image and its original campaign unchanged. This separate
# closed Node image carries one independently expected digest, never the payload
# itself; the real bytes arrive through the original keeper/init input channel.
mkdir -p "$native_init_root/node-context" "$native_init_evidence/node"
cp "$native_init_root/context/tini" "$native_init_root/context/TINI-LICENSE" \
  "$native_init_root/context/custody-init-fixture" "$native_init_root/node-context/"
cp init-fixture/NodeDockerfile "$native_init_root/node-context/Dockerfile"
cp client-fixture/node-payload/dist/bootstrap.js "$native_init_root/node-context/node-bootstrap.mjs"
export NATIVE_KEEPER_NODE_PAYLOAD="$PWD/client-fixture/node-payload/dist/payload.js"
sha256sum "$NATIVE_KEEPER_NODE_PAYLOAD" | cut -d ' ' -f 1 > "$native_init_root/node-context/node-payload.sha256"
docker pull node:24.22.3-trixie-slim
native_init_node_base="$(docker image inspect node:24.22.3-trixie-slim --format '{{index .RepoDigests 0}}')"
case "$native_init_node_base" in node@sha256:????????????????????????????????????????????????????????????????) ;;
  *) printf 'Expected immutable Node fixture base: %s\n' "$native_init_node_base" >&2; exit 1 ;;
esac
printf '%s\n' "$native_init_node_base" > "$native_init_evidence/node/base-image.txt"
docker image inspect "$native_init_node_base" > "$native_init_evidence/node/base-image.json"
docker build --build-arg "BASE_IMAGE=$native_init_node_base" --iidfile "$native_init_root/node-image-id" "$native_init_root/node-context"
export NATIVE_KEEPER_NODE_IMAGE="$(cat "$native_init_root/node-image-id")"
docker image inspect "$NATIVE_KEEPER_NODE_IMAGE" > "$native_init_evidence/node/image.json"
(cd "$native_init_root/node-context" && sha256sum tini custody-init-fixture node-bootstrap.mjs node-payload.sha256 Dockerfile) > "$native_init_evidence/node/image-inputs-sha256.txt"
cp "$NATIVE_KEEPER_NODE_PAYLOAD" "$native_init_evidence/node/payload.mjs"
cp "$native_init_root/node-context/node-bootstrap.mjs" "$native_init_evidence/node/bootstrap.mjs"
export NATIVE_KEEPER_NODE_TUPLE="$native_init_evidence/node/tuple.json"
python3 - "$NATIVE_KEEPER_NODE_TUPLE" "$native_init_node_base" "$native_init_root/node-context" "$NATIVE_KEEPER_NODE_PAYLOAD" <<'PYNODE'
import hashlib, json, os, pathlib, sys
context = pathlib.Path(sys.argv[3])
digest = lambda path: hashlib.sha256(path.read_bytes()).hexdigest()
tuple = {'scope': 'closed-node-document-test', 'productionArtifact': False,
         'node': '24.22.3', 'typescript': '7.0.2', 'baseReference': 'node:24.22.3-trixie-slim',
         # Source of the selected version, not a pulled-image build attestation.
         'officialVersionSource': '1274f3ee37d4d0e59d308ea25b83d9e21e4db862',
         'baseDigest': sys.argv[2], 'imageId': os.environ['NATIVE_KEEPER_NODE_IMAGE'],
         'bootstrapSha256': digest(context / 'node-bootstrap.mjs'),
         'payloadSha256': digest(pathlib.Path(sys.argv[4])),
         'expectedPayloadSha256': (context / 'node-payload.sha256').read_text().strip(),
         'tiniSha256': digest(context / 'tini'), 'initSha256': digest(context / 'custody-init-fixture')}
if tuple['payloadSha256'] != tuple['expectedPayloadSha256']:
    raise SystemExit('Node image expectation differs from captured payload')
pathlib.Path(sys.argv[1]).write_text(json.dumps(tuple, indent=2) + '\n')
PYNODE
pnpm --dir client-fixture qualify 2>&1 | tee "$native_init_evidence/keeper/ts-client-qualification.log"
test -z "$(git status --porcelain=v1 --untracked-files=no)"
export NATIVE_KEEPER_TINI_LICENSE="$native_init_root/context/TINI-LICENSE"
python3 scripts/native-development-bundle.py export
