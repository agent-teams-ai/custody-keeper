# Bounded native init TEST slice

This separate Rust development subject implements the six init acceptance
boundaries in [NATIVE-CONTRACT.md](../NATIVE-CONTRACT.md). It runs under real Tini,
launches only fixed synthetic children, and owns one original child handle and
process group. It adds no production client, keeper journal, Runtime adapter,
execution profile or frozen wire API. Guardian source and its original lock and
toolchain remain unchanged; only its existing hello codec is reused here.

## Chosen development boundary

The controller passes one connected AF_UNIX stream as inherited descriptor 3.
Init checks the socket type, domain, peer uid and connected state and establishes
CLOEXEC before any child exists. The uid check is a disposable-fixture constraint,
not a production transport authentication scheme. A single stdout diagnostic
identifies init itself; the independent test verifies its PPid and executable
against the retained Tini process handle. That line conveys no launch readiness.

The existing hello acknowledgement must be completely written before Start can
be dispatched. Partial or blocked acknowledgement writes do not open that barrier.
Start must be a complete, typed bounded frame. Its attempt, purpose, closed mode,
lifetime and eventual success/refusal are retained; configuration is validated
before pipe preparation or spawn. All three
pipes are bounded **before** spawn; parent ends are nonblocking and child ends
remain blocking. Start returns success only after the original process and pipes
are owned. Repeating the same configuration returns the original result, including
failure; a conflicting configuration refuses. Lost readiness does not launch again.

The only purpose is `synthetic-workload`. Allowed modes are `echo`, `hold`, `flood`,
`tree`, and `ignore_eof`; there is no arbitrary executable, environment, mount or
workspace input. This connection has no reconnect/listen/reattach path. A later
keeper must reconcile its original attempt, not treat this test as a generic RPC
or a second launcher.

| Boundary | Development limit or observation |
| --- | --- |
| Frame | Existing 64 KiB hello limit also bounds the request buffer |
| Input | At most eight immutable request payloads, 16 KiB retained in total; one pending write |
| OS pipes | Each is configured and verified at 4096 bytes before spawn |
| Output | At most 8 KiB per stream is selected for control delivery; remaining kernel pipe bytes can be discarded only during cleanup |
| Control queue | At most 16 KiB retained serialized frames, including already written prefixes of incomplete frames |
| Control socket | `SO_SNDBUF` requests 4096 bytes; positive readback must be at most Linux's doubled 8192-byte setting, which includes accounting overhead. No kernel receive-capacity bound is claimed. |
| Lifetime | One monotonic acceptance instant; selected 100–5000 ms lifetime; at most two seconds to launch |
| Stop | Close original stdin first, attempt TERM after 100 ms, KILL after 200 ms; selected cleanup budget 20–1000 ms |

Linux [unix(7)](https://man7.org/linux/man-pages/man7/unix.7.html) specifies that
`SO_RCVBUF` has no effect for AF_UNIX. Its successful set/get cannot prove bounded
reception, so init configures only its effective send setting. The frame, retained
input and control queue limits above bound userspace data; they do not set the
peer's kernel send buffer or claim a total socket-memory ceiling. The next
host-to-container transport must qualify its own sender/backpressure behavior.

`pipe_written_bytes` means bytes accepted by the original kernel pipe. It does
not mean child consumption, provider acceptance or an external effect. Input
replay compares retained exact bytes and the original request ID; a changed
payload refuses, and no ambiguous write is automatically replayed. The emitted
`effect_outcome` remains `unknown`. Retained input bytes never enter the diagnostic
report. `stdout_queued_bytes` and `stderr_queued_bytes` mean selected control-queue
bytes, not delivery or consumption. The incomplete-delivery flag only accumulates;
peer loss, discarded output and undrained frames cannot be turned back into a
complete-delivery observation.

`signals_attempted` records attempts, including a possible ESRCH, rather than
proof of delivery. Init retains the unreaped original root through its final group
signal, then calls the original `Child` wait. No signal is sent using that numeric
identity after reaping. Group absence is an additional observation, not a substitute
for wait. Tini reaps the deliberately orphaned synthetic descendant. This closed
group fixture does not qualify a hostile process that escapes the group.

Deadline checks continue while control reads, control writes or child output are
stalled. Controller death/EOF starts cleanup without replacing the accepted clock.
Close-input alone does not establish exit or release. If cleanup cannot establish
original wait, group absence and stream closure within its budget, init emits
`cleanup_debt: true` and exits 2. The outer keeper remains responsible for that
holder; process exit or a transport failure cannot mint a successful release.

## Six native cases and four focused unit cases

The client uses literal JSON instead of importing the owner's request DTOs.
It independently checks actual PPid, executable, process birth and descriptors,
holds pidfds for only its known subjects and retains the original Tini handle.

| Case | Positive and refusing evidence |
| --- | --- |
| `a01` | Invalid hello/configuration and missing private descriptor launch nothing; real EMFILE during pre-spawn pipe setup remains the same failure on replay. A saturated ACK channel owns no child pipes; the paired permitted launch in that same init establishes exactly three pipes and a real child. |
| `a02` | Actual echo through owned pipes, control FD absent from the child, same PID/birth on replay, changed launch refuses, original handle joins. |
| `a03` | A stalled reader admits exactly 4096 of 16384 bytes; replay preserves one input, changed bytes refuse, another pending input refuses. Peer loss retains partial bytes and unknown effect, then joins the original child. |
| `a04` | Oversized input refuses without a write. A non-reading controller and flooding child cannot grow the queue/output beyond the selected limits or block deadline/signal/wait progress. |
| `a05` | Close-input reports neither wait nor release; root observes EOF and exits 0, while the owned descendant still requires group signals and actual Tini reaping. |
| `a06` | Repeated Start does not reset the accepted deadline. A real sole-controller process is killed; a deliberately insufficient cleanup budget retains a live original holder and observable debt. |

The separate short-write unit case drives a writer one byte at a time, including
WouldBlock and BrokenPipe, and refuses to release the hello barrier before its
last byte. Native tests do not synthesize pipe capacities, process exit, wait,
Tini, or cleanup success. The negative `a06` case uses a separately logged pidfd
TEST rescue **after** original init/Tini exit; the debt report remains unchanged.
Failure cleanup follows that same original-owner-first order and cannot turn a
failed assertion into PASS.

The keeper capture regression runs an actual short-lived process that emits
literal stdout and stderr. Both original pipe EOFs and exit 0 must arrive within
the unchanged bound. `Command` must release its configured child pipe ends after
spawn; holding those parent-side copies caused the
[first host campaign](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46804630634/attempts/1)
to fail before container creation. That original failure remains retained; the
local regression does not replace the corrected source's Docker qualification.

A separate real-process timeout case retains the original child's pre-cleanup
status, both actual EOF flags, bounded stdout/stderr excerpts and original join.
Docker failures preserve the exact operation and bootstrap stage, so a command
still running and a completed child with an open writer remain distinguishable.
The three-second Docker command bound is unchanged. A first `docker info` delay
is not classified as transient or plugin-related without that observed evidence.

The identity-reader parser unit accepts only complete HTTP 200 Engine.ID JSON.
It refuses redirects, other statuses, missing or duplicate status markers,
partial JSON, duplicate IDs and invalid/control-bearing IDs. This is parser
evidence; it does not replace the actual daemon read in the host cases.

## Additive host keeper carrier TEST — candidate

The same runner now builds a separate host `custody-keeper-fixture` and external
controller relay. The original six tests still run inside their own container.
Three additional host tests use separate containers with Tini PID1 → init;
independent PID, birth, parent and namespace observations establish that the
keeper/controller remain on the host. These cases require their own exact-source
original hosted qualification. At source
[`60d4cb52`](https://github.com/agent-teams-ai/custody-keeper/commit/60d4cb52f0303b7b18cde90dc6f6e9631f7aebd7),
the [original campaign](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46808704692/attempts/1)
passed all four jobs and 48 tests: 36 Guardian, three unit, six init and three
host test functions covering eight actual container scenarios. That retained
qualification includes the negative debt cases; the identity-reader successor
requires its own original source-bound campaign.

The provisional carrier is Docker CLI `start --attach --interactive <full-id>`.
The reviewed [Docker CLI v28.0.4 implementation](https://github.com/docker/cli/blob/v28.0.4/cli/command/container/start.go)
attaches before starting; actual CLI/server versions remain in each hosted
receipt. Every operation supplies an explicit local Unix endpoint and empty owned
Docker config. Binding checks the engine ID, socket inode/device, actual peer
PID/birth/UID/boot, full container ID, immutable image ID and inspected closed
create profile. `OpenStdin`, `AttachStdin` and `StdinOnce` must be true and TTY
false. A name or label is not cleanup authority. The container receives neither
a Docker socket nor a keeper/controller executable.

Only Engine.ID observation uses the selected existing curl executable, with a
fixed `GET /v1.48/info` on that original Unix socket. This removes the separate
plugin-metadata child path in
[Docker CLI v28.0.4 `info`](https://github.com/docker/cli/blob/v28.0.4/cli/command/system/info.go).
It does not establish the cause of the earlier first-info timeout, which did not
recur in the retained diagnostic campaign. The helper sets `-q` first, clears the
environment and disables proxying, redirects and retries. It enables no netrc,
authentication, compression or output-file option. Each captured subprocess
retains its own three-second owner bound and 64 KiB stdout/stderr bounds; startup
version, digest and HTTP reads are separate captures, not a three-second aggregate
startup promise. Cleanup/join has its existing separate bound.

The HTTP read requires the original successful exit, both pipe EOFs, exactly one
HTTP 200 marker and complete JSON with a valid ID. Both initial and later peer/ID
checks use it. Each case records the actual canonical binary, SHA256, curl/libcurl
versions and UnixSockets support and compares the hash/version against independent
runner observations. The executable hash does not claim a hermetic dynamic-library
closure. Docker lifecycle and attach operations remain on their existing CLI.

The observed endpoint/peer binding is not a dockerd restart-generation proof.
With socket activation the peer can belong to systemd while Engine.ID persists
across restarts. Receipts therefore retain `daemon_generation_qualified: false`.
The next journal/recovery slice must qualify actual daemon generation before
using it for recovery/absence; unprovable identity retains debt.

The separate `--docker-stdio-test` mode uses non-TTY pipes, with no AF_UNIX
peer-authentication claim. Inherited fd3 checks remain unchanged. Shared Rust
building blocks belong to this unpublished TEST crate, not a released client API.
The fd3 observation gains `absolute_deadline: null`; its relative Start remains.

After bounded init-only preparation and complete hello ACK, the closed TEST
dispatch supplies one absolute `CLOCK_MONOTONIC` expiry, boot ID and Linux time
namespace. Keeper and init check the same clock domain. Only stdio accepts
`start_before`; fd3 refuses it, and stdio refuses relative Start. Init checks the
original expiry immediately before spawn and in every owner tick. Repeated
dispatch keeps that expiry and queues no second Start. Delayed Docker stdin
cannot acquire a fresh duration. No suspend-time, remote-clock or hard real-time
guarantee is claimed.

The host loop checks expiry before bounded I/O. Its frontend queue is 16 KiB;
backend queue/frame buffers are 64 KiB; CLI parent pipes are prepared at 4096
bytes; at most 64 frontend commands are accepted. Backend draining continues
independently of frontend delivery. `backend_transport_written_bytes` counts
host-pipe acceptance of serialized frames; init's `pipe_written_bytes` counts
the distinct child pipe. Neither counts provider effect. Both incomplete-delivery
flags accumulate. Backend stdin closes first. The keeper never uses TERM on
`docker start`, which would forward a signal. If the original attach cannot
finish within its cleanup bound, its original Child is killed/joined; container
removal and missing init settlement are retained as separate facts.

| Host case | Actual discriminator |
| --- | --- |
| `b01` | Independent Tini PID1 → init → child, private-descriptor startup and literal echo. Wrong container/image/daemon, boot or time namespace refuses; repeat retains one child. Incompatible hello and a discarded actual ACK byte launch nothing. The stopped/resumed original attach delivers an expired Start to init, which must report `original_deadline_refused`, not merely disappear after removal. |
| `b02` | A separate external controller is killed after real 4096/16384 child-pipe acceptance. The live keeper closes stdin before expiry; init reports peer loss, preserved partial bytes/unknown effect and original settlement. |
| `b03` | An alive controller stops reading while the original Docker attach is stopped. Docker independently observes deadline exit; resuming that CLI yields the original init receipt. Prolonged stall retains init-receipt debt despite exact removal and CLI join. A diagnostic-file create collision still performs cleanup and reports failure. |

These are eight disposable-container scenarios in three host test functions,
not completion of the eight lifecycle cases in NATIVE-CONTRACT. Preparation files
are diagnostic snapshots, not a process-crash journal. Exclusive cleanup-only
recovery, create/Start reply loss, keeper death windows, Docker access loss and
unrelated-resource isolation remain the next slice after this carrier's original
hosted qualification. A separately retained TEST rescue never counts as release.

## Execute and interpret evidence

From the repository root, with the retained Rust 1.97.1 toolchain:

```sh
cargo +1.97.1 fmt --manifest-path init-fixture/Cargo.toml --all -- --check
cargo +1.97.1 clippy --locked --manifest-path init-fixture/Cargo.toml --all-targets -- -D warnings
cargo +1.97.1 test --locked --manifest-path init-fixture/Cargo.toml --bins
bash scripts/run-init-container.sh
```

The container runner builds upstream Tini v0.19.0 at exact source
`de40ad007797e0dcd8b7126f27bb87401d224240`, retains its license and compiler identity,
and records binary hashes. It resolves `ubuntu:24.04` once and builds by the actual
immutable digest. The actual image/container IDs and inspected configuration are
retained: uid/gid 65532, no network, read-only root, all capabilities dropped,
no-new-privileges, 128 MiB memory, 64 pids, one CPU, 32 MiB noexec tmpfs. Only the
job-owned container is removed. This is a disposable TEST profile; the production
keeper/init/client/image tuple remains unselected.

Host cases use that same image/profile with interactive stdin and the explicit
init entrypoint. Their binaries, original identities, independent observations
and negative reports are retained under `evidence/init/keeper/` in the existing
init artifact. The runner requires both the six-case and three-case summaries
with zero skips. No extra unfiltered job or selector is introduced. The existing
selector's input map covers `init-fixture/**` and this runner; the current
bootstrap PR conservatively runs FULL because its actual base has no selector.
Workflow execution and remotely required enforcement remain separate.

The additive workflow retains the original Guardian job. For PRs, only the exact
base revision's selector may skip init; first adoption without that selector runs
the full lane. Selection records the actual checkout SHA/tree and event. A PR
checkout that is neither its exact head nor a merge of its exact base/head forces
the full lane; an old event cannot authorize omission on a different subject.
The complete diff includes deleted and renamed inputs. Only the
explicit README/license prose map may skip; contracts, source, pins, Dockerfile,
workflow, tests, selector and unknown paths select the lane. Main/dispatch always
run it. The always-evaluated final gate rejects failed/cancelled/missing work and
unexpected skips. This workflow gate does not establish required-check enforcement.

Local process-only runs with `NATIVE_INIT_TINI=/absolute/path/to/the/pinned/tini`
can exercise `cargo ... test --test native_init -- --test-threads=1 --nocapture`; they cannot claim
the Docker profile. Hosted acceptance belongs to the original run and attempt
for the exact published source and retained image/runner identities. Repository
bootstrap, native Foundation adapter, production admission and Runtime/LMU
consumer E2E remain separate prerequisites.
