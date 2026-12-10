# Bounded native init TEST slice

This separate Rust development subject implements the six init acceptance
boundaries in [NATIVE-CONTRACT.md](../NATIVE-CONTRACT.md). It runs under real Tini,
launches only fixed synthetic children, and owns one original child handle and
process group. Its additive host keeper has a private TEST journal; it adds no
production client, released journal format, Runtime adapter,
execution profile or frozen wire API. Guardian source and its original lock and
toolchain remain unchanged; its hello codec and atomic-file replacement
primitive are reused here.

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
workspace input. This connection has no reconnect/listen/reattach path. The host keeper below reconciles the original attempt; this init connection
does not become generic RPC or a second launcher.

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
peer's kernel send buffer or claim a total socket-memory ceiling. The separate host-to-container carrier below qualifies its own selected
sender/backpressure behavior.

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

The serialized four-field Rust data type is owned by `deadline::Deadline` and
remains available through the `clock::Deadline` re-export. OS-dependent budget
observation is the static `clock::remaining(&Deadline, boot)` function. The former
inherent `Deadline::remaining` method is removed; all five repository
call sites use the static function. This source API change does not assert
compatibility for unreviewed external Rust callers. The wire data, clock identity
checks, error order and original budgets are unchanged. This source separation
does not establish FMS adoption or a production native profile.

## Six native cases and focused regression checks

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
That checkpoint retained the three-second Docker command bound. A first `docker info` delay
is not classified as transient or plugin-related without that observed evidence.

The identity-reader parser unit accepts only complete HTTP 200 Engine.ID JSON.
It refuses redirects, other statuses, missing or duplicate status markers,
partial JSON, duplicate IDs and invalid/control-bearing IDs. This is parser
evidence; it does not replace the actual daemon read in the host cases.

The two capture regressions now execute through fixed `--child-io-probe` modes
of the actual keeper binary, on its main thread. They retain the same literal
stdout/stderr, 500 ms bound, pre-cleanup EOF/status and original-join assertions.
The runner requires all eight `native_child_io` cases, without skips, before
Docker runs. The additional cases establish exit-readiness versus actual wait,
real competing reaping and sticky `ECHILD` debt, capture's poll-error diagnostic,
worker-thread refusal, parent-death configuration after exec, and complete
descriptor closure after rejected or truncated `SCM_RIGHTS` messages. A second
real spawn with an already retained pidfd verifies the received fd is CLOEXEC.
These are local OS cases; they do not replace the original Docker profile.

Every selected CLI child creates a pidfd for itself before exec and transfers
exactly one reference through a pre-created private, nonblocking channel. The
keeper uses that retained handle for exit observation, signals and
[`waitid(P_PIDFD)`](https://man7.org/linux/man-pages/man2/waitid.2.html).
Readiness, EOF and successful join remain separate facts. Lost wait stays debt;
neither cleanup nor Drop falls back to a numeric PID signal. Diagnostics omit
unqualified `/proc/<numeric-pid>` lookups. A failed handoff after spawn records
unknown original join, and the attach owner cannot report join from an empty
`ChildIo` slot after a spawn attempt.

The closed owner admits child creation only from its lifetime main thread.
Before fork it captures the parent PID; before exec it installs
[`PDEATHSIG SIGKILL`](https://man7.org/linux/man-pages/man2/PR_SET_PDEATHSIG.2const.html)
and immediately checks the captured parent. The callback uses only fixed stack
storage and syscalls. This assumes the selected unprivileged executables do not
change credentials or clear the setting. Local tests observe the actual signal
setting and descriptor closure after exec. Actual keeper death during Docker
operations, durable intent/recovery and the fate of non-owned descendants still
require the separate phase2 original Docker campaign. Drop is only best-effort
signalling of the retained original handle, never a successful-release receipt.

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
qualification includes the negative debt cases. The curl successor
[`73b790ed`](https://github.com/agent-teams-ai/custody-keeper/commit/73b790ed08f91a38b2bc0c41ca44e082b804bc23)
passed [its original campaign](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46811786174/attempts/1):
49 tests, the same eight host scenarios, and verified 66-file source manifests.
The journal/recovery candidate requires its own later exact-source campaign.

The provisional carrier is Docker CLI `start --attach --interactive <full-id>`.
The reviewed [Docker CLI v28.0.4 implementation](https://github.com/docker/cli/blob/v28.0.4/cli/command/container/start.go)
attaches before starting. The runner requires client 28.0.4/API 1.48 and retains
its canonical executable/hash plus actual CLI/server versions. Every operation
supplies an explicit local Unix endpoint and empty owned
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
The journal/recovery candidate retains this uncertainty. It can positively
match and remove the original full ID/profile; early absence or reconnection
cannot establish a strong release claim.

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

The original eight carrier scenarios remain in their three functions. Six
additional lifecycle functions implement the ordered TEST contract in
[NATIVE-CONTRACT.md](../NATIVE-CONTRACT.md#keeper-test-continuation--original-journal-and-cleanup-only-recovery):

| Function | Required independent observation |
| --- | --- |
| `c01` | Real atomic replacement before/after ACK loss, expired/disconnected authority, no forbidden Create/Start, spent allocation, corrupt input/clock/spec records and missing/replaced lock refusal. The actual init reports zero launch/input after refused workload/input intents. |
| `c02` | A bounded Unix relay passes actual Docker framing, then loses a real Create response or forwards the one held original request after keeper/CLI death and early absence. Recovery never retries Create; a foreign candidate survives mismatch refusal. The Create-wait successor also checks real delayed 201 beyond three seconds, pending Query/Stop, partial Stop, controller EOF and the original short preparation expiry; partial non-Stop frames and exact request counts survive successful preparation. |
| `c03` | Lost Start/input reply on the original live carrier, unchanged PID/birth/deadline, literal echo and partial pipe bytes. Identical input retains, changed input refuses, ambiguous suffix never replays. |
| `c04` | Four actual SIGKILL windows, including Create before ID persistence and child birth before receipt persistence. Original CLI pidfds observe exit; two recoverers contend for the same lock; delayed recovery keeps both original deadlines. A diagnostic receipt collision still permits exact cleanup. |
| `c05` | Actual EACCES on an exact-byte, inode-retained private CLI copy; restore that same copy and remove the positively matched ID while missing original receipts remain debt. |
| `c06` | Kernel read-only mount refusal with otherwise writable sentinel, original release and transient retirement, unrelated process/container survival, and later same-name/label replacement survival. |

One `flock` inode and the original nonce/config/create/launch/input fingerprints
survive the live owner and cleanup-only recovery. The complete versioned record
is bounded to 64 KiB and atomically replaced using the existing primitive; this
is process-crash durability without fsync/power-loss claims. Initial allocation
is spent even without a first record. Preparation authority is recorded once
(30 seconds, or the named one-second held-ACK fault); the full-ID workload permit
is accepted separately before Start. Recovery never issues Create, init start,
workload Start or input Write and never renews either expiry.

Each recovery has a separate 45-second cleanup-I/O attempt budget. Per-command
capture remains three seconds or the smaller remaining budget. Original wait/init
facts, exact removal and diagnostic failures are separate; a missing wait is not
reconstructed from PID exit or container removal. A retained clean release skips
new Docker probes. Terminal journal/lock stay as a spent-key tombstone; only the
declared atomic-file temporary namespace is retired.

Intent/crash cases observe Docker events with a real positive create/start fence,
exact attempt/full-ID correlation and rejection of truncated history. This does
not establish daemon quiescence. The relay's nine Unix controls (15 retained case
reports) are a separate required hosted OS gate; local AF_UNIX policy refusal is
retained as blocked, never PASS. The nine-function Docker campaign and current
source/receipts are owned by
[the existing native PR](https://github.com/agent-teams-ai/custody-keeper/pull/1).
Local compile/process checks are preparation. Separately logged TEST rescue
never repairs a failed assertion or qualifies this candidate.

## Responsive Create wait TEST successor

The [explicit successor](../docs/qualification/create-wait-successor.md) selects
an eight-second normal Create capture window within the original preparation
expiry. It reuses the original Child/pidfd and capture owner, observes bounded
Stop/EOF/authority while waiting and checks again before success or init start.
Partial frames and bounded pending non-Stop requests survive into the existing
Session. No workload request runs during preparation. The SDK and original
hello, non-Create command, workload and cleanup limits remain unchanged.

This is a deliberate TEST-contract change; it does not establish why the earlier
direct Create commands timed out. Delayed real response, Stop, controller loss,
short authority and full-timeout cases must qualify the changed owner before
fresh relocation and Runtime join. Earlier failures and debts stay retained.

The delayed-success case uses the distinct closed TEST relay selection
`hold_create_response_then_deliver`: hold the one real response, then deliver its
original bytes on the same socket under the existing I/O and lifetime bounds.
The older `hold_create_response` remains hold-and-discard for negative cases.
The first successor campaign used that negative selection in the positive case;
its failed result is retained in the linked plan and requires a fresh campaign.

## Separate cold Create measurement

The [bounded source plan](../docs/qualification/cold-create-measurement.md) adds
a failure-only fresh job after the original direct relocated t08 records
`original_cli_deadline`. Current run/attempt/source and both artifact digests,
the recomputed original report digest, unchanged nine-member export and fixed
host ABI are checked before image load or native acquisition. Missing or
mismatched failure evidence means `NOT_EXECUTED`, with no native sample.

The private `CUSTODY_COLD_CREATE_CASE=cold-node-pass-v1` selector runs only
`create_ack::c02_lost_and_late_original_create_ack_reconcile_without_replay`
with `--exact --test-threads=1 --nocapture`. The job requires one actual passed
test and eight filtered tests. It hashes the exported keeper against the
verified manifest; compiling the relay/controller/harness cannot replace it.
The image loads once and paired-pass is the first Create on that fresh worker.

Ordinary INIT start/attach and immediate Stop remain; workload Start/Write and
launches are zero and accepted deadline is null. The cold path omits the event
oracle's warming fence, retaining `actual_docker_events:null` and
`eventHistoryQualified:false`. The default nine functions and original four c02
subcases retain their event oracle and all original assertions. The five added
Create-wait cases run only in the ordinary c02 branch; the paired-only cold
selector still executes its original single sample.

Seven nullable CLOCK_MONOTONIC marks in the existing relay report observe actual
connection acceptance, complete request, forward start/return, complete response
and delivery start/return. Empty preconnects and pings do not acquire Create
marks. Clock/record loss is unknown; operation and cleanup errors retain priority.
Existing request/response capture remains, without new critical-path file writes.
This relay topology and its observer effect do not prove the cause of an earlier
direct failure or pure daemon time. Native's failed result and six retained
unknown Create debts remain unchanged; this sample cannot qualify production.
The original measurement checkpoints used a 3000 ms Create cap; the current
normal Create cap is selected by the explicit successor above. The sample's
60-second harness ceiling never extends preparation, hello, command or cleanup
authority. Only after a cold
Prepared panic, the test attempts the existing relay finish (up to 8 seconds for
its child, then 1 second for pidfd exit and 1 second for the report) before
resuming the original panic. Nested diagnostic failure cannot replace it;
missing reports and unsuccessful settlement remain unknown. The default path
and Drop/cleanup limits are unchanged.

Cold paired-pass alone selects the private `cold_pass_8s` response observer. After
one complete forward and the normal three-second response-read timeout, it may
only read the same socket and partial buffer until the original forward epoch
plus eight seconds, capped by relay lifetime. Ready declares that formula with
a null forward-dependent deadline; the final report records the observed bound.
Timely responses retain ordinary delivery. A late response is retained only as
evidence: delivery bytes are zero, delivery marks remain null and the original
timeout/Prepared panic still fail the sample. No reconnect, resend, new Docker
operation or cleanup authority is added. The original direct failure and all
historical cleanup debts remain open. The added timely/late Unix controls are
required by the existing same-source Native chain; old failure artifacts cannot
qualify a different source revision.

## Versioned host client TEST

The native-owned [TypeScript development consumer](../client-fixture/) uses the
existing inherited host descriptor and keeper; it adds no second Docker owner.
Its explicit fixture-only hello must match version, profile, original
attempt/purpose, exact parsed configuration SHA-256 and create-new versus
cleanup-only mode. Reading and fully
writing its ACK share a two-second budget, with a 4 KiB hello limit. This
negotiation now precedes journal allocation, recovery admission and Docker
discovery. Existing Rust callers use independent literal wire data.

Four additional native functions execute 19 pre-acquisition process controls,
including real FIFO-configuration refusal, EPIPE on ACK, no-hello EOF, bounded
incomplete input, identity and
version refusals, missing recovery state and a fully written but unread ACK.
The last case proves that a consumer's missing ACK does not mean that the
original key remains unspent. Its optional original journal is retained only
when the actual clock domain permits one; an allocated namespace with an early
failure remains spent. These controls supply no Docker target and do not claim
Docker or production authentication evidence.

The prepared message reports the original native monotonic sample and clock
identity. The TS consumer derives its first deadline once; delayed dispatch
cannot renew it. Later requests and observations retain the selected protocol
version. Existing carrier tests also reject a changed version, repeated hello,
legacy unwrapped request and unknown envelope fields before workload execution.

The same hosted job installs the exact Node 24.22.3, pnpm 11.25.0 and strict
TypeScript 7.0.2 TEST closure. It then runs an isolated packed consumer through
the actual keeper/init and built Docker image. The contract/client packages,
native artifacts, raw observations and original process waits are recorded
separately from the retained Rust campaign. See the
[reviewed owner contract](../NATIVE-CONTRACT.md#native-owned-typescript-development-consumer)
and the native-owner PR for the exact source and executed result.

## Execute and interpret evidence

From the repository root, with the retained Rust 1.97.1 toolchain:

```sh
cargo +1.97.1 fmt --manifest-path init-fixture/Cargo.toml --all -- --check
cargo +1.97.1 clippy --locked --manifest-path init-fixture/Cargo.toml --all-targets -- -D warnings
cargo +1.97.1 test --locked --manifest-path init-fixture/Cargo.toml --bins
pnpm --dir client-fixture install --frozen-lockfile --ignore-scripts --engine-strict --strict-peer-dependencies
pnpm --dir client-fixture check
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
init artifact. The runner requires four client-negotiation functions (19
original process controls), eight original-child IO controls, nine Unix relay
controls, six unchanged native init cases and nine host keeper functions,
each with zero skips, followed by the packed TS consumer on the same actual
native tuple. The host campaign has an aggregate 600-second harness
ceiling, including a deliberate 30-second expired-preparation window; relay
controls have 60 seconds and original-child controls 20 seconds. These suite
ceilings do not extend command, hello, workload or cleanup authority. Client
negotiation controls have a separate 30-second suite ceiling. The
existing 15-minute init job remains the outer gate. The separate failure-only cold
measurement does not change that gate or its default campaign. The existing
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
product-consumer E2E remain separate prerequisites.
