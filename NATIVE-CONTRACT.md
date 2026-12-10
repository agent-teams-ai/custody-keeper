# Native custody owner contract preparation

Status: **DRAFT FOR NATIVE OWNER REVIEW — NOT A FROZEN PROTOCOL OR RELEASE**.
The ownership split below is selected by the accepted Runtime plan. Wire DTOs,
artifact identities, exact container profile and consumer admission are not
accepted merely by this document or by a successful fixture run.

## Canonical authority

The source is Agent Runtime's
[NATIVE-INTEGRATION contract](https://github.com/agent-teams-ai/agent-runtime/blob/be8a55df3f5cf177a08fe7e2c5492c957872cbaf/docs/architecture/agent-runtime-architecture-program-plan.md#native-team-coordination-contract-native-integration),
Git blob `c5f98d7bb9998d1a9a535bc2d83395a382d9afcd`, and its
[Rust custody continuation](https://github.com/agent-teams-ai/agent-runtime/blob/be8a55df3f5cf177a08fe7e2c5492c957872cbaf/docs/architecture/rust-custody-migration-follow-up.md).
The source treats `custody-keeper` and `custody-init` as working first-party
repository names. Actual repository IDs, revisions, client packages, binaries,
images and signed/provenance-bearing artifacts must be recorded after delivery;
they are not invented in this draft.

The retained Rust experiment is eligible for audit and selective reuse. Its
technical feasibility evidence does not qualify the native product. The proposed
[Rust production gates](https://github.com/agent-teams-ai/agent-runtime/blob/be8a55df3f5cf177a08fe7e2c5492c957872cbaf/docs/spikes/rust-system-boundaries-production-gates.md)
provide useful exact-target evidence criteria, not already accepted production
results. The retained Guardian fixture covers negotiation before an owner opens.
The additive [init TEST slice](init-fixture/README.md) implements the bounded
stream/process continuation; its actual-source container gate remains distinct
from production API, repository and consumer acceptance.

## Single-owner responsibilities

| Component | Owns | Does not own |
| --- | --- | --- |
| Keeper, Rust host process | One attempt's Docker/native resource lifecycle, original technical intent, owned resource identities, init connection, autonomous technical deadlines, cleanup-only recovery, broker process custody | Runtime policy, PostgreSQL product state, distributed grants, provider protocol or a host-wide daemon without a concrete need |
| Init, Rust process under Tini | Child process and descriptor setup, bounded stdin/stdout/stderr transport, partial writes, close-input, signal and wait observations | PID1 replacement, Docker/OCI engine, product admission, provider-semantic acknowledgement |
| Native protocol/client/release, native owner | Small versioned native contract, generic TypeScript client, compatibility fixtures, native artifact closure and native conformance | Runtime/GM/PostgreSQL imports, provider SDKs or a third shared-types repository |
| Runtime consumer adapter and Host | Existing technical execution ports, validated dispatch claim, product operation/authority state, PA/RS credential mapping, provider protocol, public Host lifetime and product assertions | A second spawn/lock/signal owner, another Docker wrapper, native journal or copied native transport |
| LMU Host | Update authority, generation admission/cutoff and supported replacement | Native process custody, kernel containment, another canonical runtime store |

Dependency direction remains Runtime consumer adapter → native client/keeper API
→ init. The ordinary Runtime dependencies remain `operationStore`, `security`,
`providerAccess`, `workspace`, `artifacts`, `process`, and `provider`, declared in
[`ordinary-ports.ts`](https://github.com/agent-teams-ai/agent-runtime/blob/be8a55df3f5cf177a08fe7e2c5492c957872cbaf/packages/contexts/agent-execution/src/features/contained-agent-turn/application/ordinary-ports.ts).
There is no eighth port or generic RPC service bag in this preparation.

## Requirements before production API/codec freeze

The following are required by the canonical owner contract. The fixture's borrowed
wire format is not a substitute for satisfying them.

| Required boundary | Production behavior to bind | Current slice |
| --- | --- | --- |
| Connection and artifacts | Exact client/keeper/init/image tuple; versions, transport authentication, typed errors and disconnect behavior | Existing bounded hello and immutable connection version are connected to one experimental owner; no authenticated production transport or released tuple |
| Attempt and effect identity | Immutable attempt and purpose keys before every native effect, including preparation; lost acknowledgement reconciles the same attempt; workload starts only after the consumer's validated dispatch claim | Historical operation/fence fixture demonstrates one spawn and query/replay; no production attempt/preparation/claim codec is frozen |
| Launch configuration | Validated command/args/environment, mounts and descriptor mapping, explicit host versus container paths; PID/FD alone grants no acquisition authority | Guardian retains its fixed tree; init TEST has five closed synthetic modes and one fixed Node document mode, validated private descriptors and pipes established before spawn; general launch/mount codec remains unselected |
| Time and owner loss | Native acceptance of the selected clock/deadline, independent enforcement, stdin-first stop, reconnect cannot extend lifetime; unavailable Docker retains cleanup debt | Init TEST retains one monotonic lifetime and observable cleanup debt; the bounded host carrier/absolute-deadline scope has retained original qualification below; the journal/recovery candidate below adds a separate original-source gate; production reconnect remains |
| Streams and completion | Ready/start failure, bounded finite I/O, partial-write accounting, EOF and exit; transport completion never means provider-semantic acceptance | Init TEST distinguishes original custody, exact kernel-pipe writes, queued output, unknown effect, original wait and cleanup debt; production stream/API freeze remains pending |
| Query and recovery | Technical query and retained references; client launches/reattaches the single live/recovery owner; cleanup-only recovery cannot become a second launcher | Existing Guardian replay/query is observed; bounded TEST journal/exclusive recovery is implemented below as a candidate; production bootstrap and compatibility remain |
| Release facts and authority | Resource identity mismatch refuses; a mount path is not delete authority; technical cleanup facts do not mint product truth or grants | Known disposable process identities are independently observed; production resource release receipts remain unimplemented |

Native journals may contain necessary technical facts, not credential values,
provider output, arbitrary argv/environment or product authorization decisions.
Public/native state must preserve unknown outcomes and cleanup debt rather than
turning a timeout, disconnected pipe or durable terminal bit into proof of release.

## What the retained negotiated Guardian fixture chooses

For this development test only, the existing NDJSON framing and hello codec are
reused without a new parallel protocol. A first malformed, unsupported, oversized
or absent hello leaves the owner unopened. A failed acknowledgement write or flush
also leaves it unopened. After a successful hello acknowledgement, exactly one
Guardian is opened and all requests must use that connection's selected version.
A second hello does not renegotiate or replace the owner.

The handshake acknowledges protocol selection only. `Guardian::open` can still
fail after that acknowledgement. Its start/recovery/error behavior remains the
historical oracle's behavior; this fixture adds no false ready event. Commands
do not receive additional application authority from negotiation.

The old process owner and atomic state mechanism are retained unchanged. They
remain trusted synthetic-process evidence, with their documented limitations.
In particular, fatal framing or disconnect after launch does not establish
autonomous cleanup; the production keeper must later enforce its own deadline.

The Linux test client uses literal protocol data and the actual binaries. It
checks OS process birth/image identity while the child is alive, reconciles a
lost response without a second launch, and observes the original process tree
gone after explicit termination. No real LLM, provider account or secret is
needed. This is not the full independently frozen N/N-1 response/streaming matrix.

## Init development acceptance and next production slice

The separate `init-fixture/` candidate implements this next development slice;
its original hosted workflow must qualify the exact claimed scope before it is
credited. Keeper remains the eventual sole outer physical owner. The slice is an actual
synthetic child with inherited private control descriptors, bounded stdin/output
and explicit start, partial-write, close-input, exit and wait observations under
Tini. Use the accepted Rust/Linux/Docker direction; do not move keeper duties
back into TypeScript or make init a replacement container engine. The
[selected TEST vocabulary, bounds and six independent cases](init-fixture/README.md)
are local acceptance inputs, not a production wire or artifact freeze.

Before that slice's wire is frozen, native and Runtime owners must agree its
concrete attempt/purpose envelope and phase semantics. Runtime's existing
`process.reserve(...).start(dispatch_claim, signal)` and release fact boundary
remain the integration seam. An opaque technical attempt ID is not authorization;
the Runtime adapter owns validation of the application claim before workload
dispatch. Pre-claim credential/broker preparation stays within the existing
bounded PA/RS preparation contract.

The init acceptance must execute real processes and establish at least:

1. Rejected handshake/configuration or unavailable descriptors start no child.
2. The one valid launch returns readiness from actual established process/pipe
   custody; a repeated attempt cannot create a second child.
3. Partial stdin write and peer loss retain the exact accepted-byte/unknown
   outcome; reconnect does not replay an ambiguous input as fresh work.
4. Output and input limits hold under a stalled reader or writer, and close-input
   remains distinct from child exit and physical release.
5. EOF-first stop, process signals and original-handle wait terminate and reap the
   owned synthetic tree; init runs beneath Tini in the declared container image.
6. Parent/controller loss does not extend the original accepted deadline, and
   failed cleanup stays observable to the keeper.

Keeper then owns Docker intent-before-effect, original returned container/resource
identity, unknown-create reconciliation, init transport, bounded deadlines,
cleanup-only crash recovery and owned broker lifecycle as one coherent custody
path. The production image digest, Docker profile, native artifacts and journal compatibility
must be actual delivery inputs. They are presently unbound, not silently selected.

### Retained init TEST qualification

At [`e696ac43fdb99ae42e99d2c5a08148ffd1a150dc`](https://github.com/agent-teams-ai/custody-keeper/commit/e696ac43fdb99ae42e99d2c5a08148ffd1a150dc),
[original run 46787294872/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46787294872/attempts/1)
passed all four jobs and 43 tests: 36 retained workspace/Guardian, one short-write
unit and six real Docker/init cases. The
[original init artifact 15559902250](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46787294872/artifacts/15559902250)
matched the provider ZIP SHA-256
`fa6a3c2ce978625a94191deddb440c0ab914c0fe62ca40361d893fe5d0eaabaf`;
ZIP CRC, 56 source-file hashes, actual binary/image/container/profile identities,
exit 0 and owned container removal were checked. This qualifies that source's
declared in-container TEST scope; that historical run did not qualify host keeper
transport. Production tuple and repository bootstrap remain open.

## Keeper TEST continuation — original journal and cleanup-only recovery

The [host carrier](init-fixture/README.md#additive-host-keeper-carrier-test--candidate)
has a Rust keeper and external controller on the host, with Tini PID1 → init in
separate disposable containers. The original six init cases still run with their
controller inside their own fixture container; their inherited fd3 peer checks
alone never proved host transport. At exact source
[`60d4cb52`](https://github.com/agent-teams-ai/custody-keeper/commit/60d4cb52f0303b7b18cde90dc6f6e9631f7aebd7),
[original run 46808704692/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46808704692/attempts/1)
passed four jobs and 48 tests, including three host test functions covering eight
real container scenarios. Those scenarios qualify the declared carrier/refusal,
controller loss/stall and negative cleanup-debt scope; they do not complete the
six lifecycle cases below. The earlier failed campaigns remain retained. The
separate curl identity-reader source
[`73b790ed`](https://github.com/agent-teams-ai/custody-keeper/commit/73b790ed08f91a38b2bc0c41ca44e082b804bc23)
passed [original run 46811786174/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46811786174/attempts/1):
four jobs, 49 tests, the same eight host scenarios, exact 66-file source manifests
and eight actual curl executable/version receipts. The journal/recovery surface
below is implemented as a TEST candidate. Its exact-source qualification is owned
by [the existing native PR](https://github.com/agent-teams-ai/custody-keeper/pull/1),
including the original hosted run, retained failures and artifact verification.
The earlier carrier campaign does not qualify this continuation.

Keep this continuation in the existing native owner and native lane. Preserve
Guardian, init and carrier cases. This is a closed TEST composition, not a
production transport/client/image tuple, Runtime adapter, new execution profile
or repository-bootstrap result. Its dispatch `Permit` is TEST input, not product
authorization. Namespace PID1 termination, init settlement, container removal
and TEST rescue remain separate facts; no rescue repairs a failed assertion.

### Selected TEST journal schema and authority

The implementation uses `keeper-test-journal-v1`, a complete typed JSON
record bounded to 64 KiB. Unknown versions/fields, malformed data, mismatching
key/fingerprints and missing recovery records refuse new work. This is a private
fixture schema, not the production protocol or journal compatibility contract.

| Retained field | Exact selected meaning |
| --- | --- |
| Key and allocation | Original valid `attempt` plus fixed purpose `synthetic-workload`; one atomically allocated owned namespace. Existing allocation is spent, including a crash before the first valid record. |
| Nonce | One original 128-bit OS-random nonce encoded as 32 lowercase hex characters; discovery name `custody-test-<nonce>`. Neither a name nor a label grants cleanup authority. |
| Preparation | `normal_30s` selects 30,000 ms; named fault-only `held_ack_1s` selects 1,000 ms. Persist the selected profile, actual acceptance time and one absolute `CLOCK_MONOTONIC` expiry with original boot/time namespace at reservation. These are authority expiries, not total startup/cleanup wall-time guarantees. |
| Target and route | Original canonical real Unix endpoint, Engine.ID, observed peer PID/birth/UID, socket device/inode and host boot. A TEST relay endpoint/peer is a separate route observation and never substitutes for the real target. Generation remains unqualified. |
| Create intent | Typed canonical `keeper-test-create-v1` specification: original image ID, init entrypoint/argv, selected user/stdio/resource/network/security/tmpfs settings, nonce/name/attempt labels and the one optional declared read-only TEST bind. SHA-256 covers this ordered typed serialization, excluding the derived fingerprint label itself. Retain the specification as well as its fingerprint. |
| Bind witness | For that one bind, retain canonical source path, regular-file device/inode/content SHA-256, fixed destination `/fixture/source-sentinel`, and read-only mode. Inspect the actual mount/source/destination and `RW=false`; no arbitrary mount codec. |
| Created/init-start | Add the full observed ID and matching immutable inspect projection once. The separate init-start intent binds that original ID, attach/start operation and original preparation authority. |
| Workload | Only after actual ID binding, retain the accepted full TEST permit, actual acceptance time, original absolute workload deadline and canonical launch fingerprint before sending `start_before`. Never backdate a full-ID permit into the pre-Create reservation. |
| Inputs | At most eight original request IDs representing at most 16 KiB of total payload; retain each exact byte length and SHA-256 before send. Correlated transport/pipe/receipt observations are separate; an unknown suffix is never automatically replayed. |
| Outcome/tombstone | Separate Create, input/effect, original CLI wait/exit, init settlement, exact-ID removal, residue and generation facts. Retain cutoff and the spent key/fingerprints/deadlines in the terminal tombstone, including debt. Unknown facts improve only through their own positive evidence. |

Use the existing [atomic replacement primitive](fixture-oracle/crates/atomic-state-file/src/lib.rs),
Guardian lock pattern, init owner and already vendored SHA-256 closure. Keep the
frozen oracle files unchanged. Journal durability is process-crash-only, without
an fsync or power-loss claim. Keep the hello two-second, workload
at-most-five-second and cleanup bounds unchanged. The explicit responsive Create
successor below replaces only the normal Create capture cap; every other command
retains its three-second cap.

Recheck the original preparation expiry, clock identity and cutoff after every
held journal ACK or blocking identity step, during Create capture and immediately
before actual Create or init start; an outer check before an internal
`same_daemon()` is insufficient. The Create owner also reads bounded Stop/control
input during that wait and before accepting success.
Recheck the workload permit after its ACK and before forwarding Start; init also
checks the same expiry immediately before spawn. Reopening never creates a fresh
preparation/workload duration. Delayed recovery gets a separate 45,000 ms
cleanup-I/O attempt budget, recorded with its own same-boot/time-namespace clock.
Every newly started probe/command checks its remaining budget; capture bounds
stay at three seconds or the smaller remainder. Original-handle join retains its
separate existing bound. This does not renew workload/preparation permission or
promise a hard real-time total wall-clock limit.

#### Responsive Create wait — explicit TEST successor

The [reviewed successor plan](docs/qualification/create-wait-successor.md)
deliberately replaces the previous three-second normal Create cap with a fixed
eight-second capture window, bounded by the same original preparation expiry.
Fix its deadline before the original spawn; never renew it after progress,
controller input or a reply. The short preparation fault profile remains short.
Eight seconds is a selected finite TEST budget, not a measured tail-latency
guarantee or an established cause of the historical Docker failures.

Use the existing Child/pidfd owner and bounded I/O loop. Its Create-only guard
observes original authority, real controller loss and strict versioned Stop on
each tick and immediately before success. Set cutoff before cleanup. Retain
partial input and bounded non-Stop frames for the existing Session without
executing Dispatch/Write during preparation. Check pending Stop again before
actual init start. No second Create, reconnect or replay is permitted; late
outcomes retain their independent unknown/debt facts. Existing cleanup and all
non-Create capture limits remain unchanged. Exact-source native qualification
is required; this successor grants no production or repository admission.

### Ordered journal and effect boundaries

The rows below are private TEST phases under one lifetime lock. Independent
unknown outcomes never collapse into one success/failure bit.

| Order | Retained fact and acknowledgement boundary | Permitted next action |
| --- | --- | --- |
| 0. Own | Allocate the owned namespace if new, then acquire one stable lock inode with `flock(EX\|NB)` before journal load/repair or lifecycle effects. Persist its device/inode in the reservation. Recovery opens the existing inode without create and compares it before effects. Retain it through completion; do not replace/unlink it or leak it into executed children. | Read and validate the existing record, or explicitly reserve a new key. |
| 1. Reserve | Persist the original attempt/purpose, nonce, clock/boot/time namespace, accepted preparation time and absolute preparation expiry. A persisted reservation remains spent even if its ACK is lost. | Read-only target/profile discovery within the original preparation authority. |
| 2. Create intent | Persist the canonical real target binding, immutable image/init/profile, nonce-derived name and canonical create fingerprint. Record a TEST relay route separately from its real target. | Recheck deadline, cutoff and target after ACK; invoke **one Docker Create**. |
| 3. Created | Retain the actual full returned/discovered ID and matching inspected immutable projection. A missing ACK or failed ID persistence leaves the create intent recoverable and uncertain. | Persist the separate init-preparation start intent. |
| 4. Init start intent | Acknowledge the original full ID, preparation authority and the exact attach/start operation. | Recheck authority; invoke **one `docker start -ai <full-id>`**. Complete the real hello barrier; no workload yet. |
| 5. Workload start intent | Accept the existing full-bound dispatch permit while preparation authority is still valid. Persist the actual acceptance time, exact launch fingerprint and the permit's original absolute workload deadline. | Recheck authority after ACK, then queue **one init `start_before`** on the original carrier. Init still rechecks that deadline immediately before its actual child spawn. |
| 6. Input intent/observations | Before forwarding an input, retain its request ID and exact payload identity. Add real correlated acceptance/pipe-progress/receipt observations without rewriting original intent. | Forward once on the original live carrier; query that carrier to resolve a lost reply. No automatic ambiguous replay. |
| 7. Stop/reconcile | Set cutoff in memory immediately and retain separate resource/effect uncertainties. Attempt persistence without making cleanup conditional on its ACK. Retain stronger in-memory Child/ID custody even if a journal write fails. | Close original stdin first, perform bounded original-handle cleanup and exact-ID reconciliation. Recovery never performs Create, init start, workload Start or Write. |
| 8. Tombstone | Retain the spent key, immutable fingerprints/deadlines and final observations, including unresolved debt. | Repeat read/query or cleanup-only reconciliation when needed. Never turn the same key into a fresh attempt. |

Wrong/unobservable boot or time namespace permits no new work.

The canonical create specification must cover the complete selected closed
inputs and their inspected projection, including the one allowed read-only TEST
bind. The candidate carrier `Binding` includes the nonce/create fingerprint and is
checked against the full canonical specification and actual attempt labels.
Name/label lookup discovers a candidate; full ID plus the matching immutable projection
establishes positive cleanup authority. A candidate's self-declared hash label
does not establish that match. Do not hash raw inspection JSON with mutable state.

Journal ACK means successful return from atomic replacement of the complete
record, not controller delivery or effect success. Exercise failure before
replacement, replacement completed but ACK lost, and a held ACK that crosses
deadline/cutoff. For the last two, preserve the spent key; re-entry cannot retry
the effect. Corrupt/unsupported records or a missing record in recovery mode
refuse new work; do not delete/truncate evidence to obtain a fresh start.

Make create-new/live admission distinct from cleanup-only recovery. Atomically
allocate a keeper-owned attempt namespace within the existing TEST evidence
root; an existing allocation is never a fresh key. Crash or initial-write failure
after directory/lock allocation but before a valid first journal therefore
leaves a spent/unresolved allocation. Repeated live open refuses, and recovery
with a missing/corrupt record retains unknown without creating new authority.
Test this pre-first-record window explicitly; no power-loss premise is needed.

Recovery loads the original record under the lock before constructing its
adapter. A fresh probe is a current observation to compare with the original
target, never a replacement original identity. Validate/reuse the owned private
Docker config directory: initial open creates it; recovery validates and
reuses the original empty directory without deleting old state. Keep new recovery
diagnostics separate from the existing create-new snapshots. Failed terminal
persistence prevents a successful terminal ACK; cleanup still proceeds.

### Six lifecycle functions and their real fault gates

| Case | Ordered fault and required observations |
| --- | --- |
| Intent before effect | At each applicable boundary above, fail before replacement, lose ACK after actual replacement, or hold ACK past expiry/cutoff. Independently count Create/init-start/workload-start sends; the forbidden next effect count is zero. Changed request under the original key refuses. Reopen only for cleanup; compare original deadline/fingerprint bytes. |
| Lost Create ACK | First create a real resource and discard its actual reply before returned-ID persistence; independently retain full ID/profile, recover that same ID, owner Create count exactly one. Separately run the late-original-request sequence below. A mismatching candidate with the same discovery name/label must survive refusal. |
| Lost Start/input ACK | On the same live original carrier, discard an actual reply after independent workload birth/actual input progress. Query the original attempt; require the same PID/birth, one launch and unchanged workload deadline. Use request-correlated `writes[]`, exact bytes and independent workload output where applicable. Distinguish host-pipe acceptance, child-pipe bytes and unknown effect; preserve the unknown suffix. Same input ID/different bytes conflicts. |
| Keeper crash/recovery | SIGKILL after acknowledged create intent/before send; after actual Create/before ID persistence; after init-start intent; and after workload birth/before its receipt is durable. Open original process witnesses while alive. Require original CLI exit observation, then two competing recoverers: one lock winner, loser zero lifecycle effects. Repeat delayed recovery and prove no deadline renewal or Create/Start/Write. Missing original wait/init receipts remain unknown. |
| Docker access unavailable | After real resource creation, remove execute permission only from a job-owned exact-byte CLI copy. A fresh cleanup invocation must fail with actual EACCES; independent original CLI observes the retained resource. Restore the same copy's mode/path/inode/hash and reconcile the original target/full ID. This proves CLI access denial/restoration, not daemon outage/restart. |
| Exact release/isolation | Observe original CLI/init settlement, exact container removal and declared transient-residue retirement separately. Unrelated full-ID container and PID/birth witnesses survive owner cleanup. Mount the actual sentinel read-only in the selected TEST profile; inspect `RW=false`, retain source identity and before/after bytes. If claiming write refusal, make the fixture file otherwise writable by the selected UID and observe the actual read-only failure, avoiding a permission-based false positive. After original cleanup, a foreign same-name replacement survives repeated reconciliation; names never become deletion authority. |

#### Late original Create: no manufactured retry

Qualify a no-fault run through the same bounded transparent Unix relay first.
The relay forwards real protocol traffic and holds the complete bytes of exactly
one original CLI Create before forwarding them. Reject unqualified framing; do
not manufacture a daemon reply. Retain original CLI peer/birth, real target,
method/path/body fingerprint, nonce and forward count.

Required order: acknowledged intent → complete original request held → keeper
and original CLI independently observed dead → direct-target early absence →
journal still unknown/debt → those same bytes forwarded once → real full ID and
profile independently observed → cleanup-only recovery removes that exact ID.
Recovery sends no Create. Partial/unknown transmission cannot trigger reconnect
and resend. The relay is an explicitly owned TEST fault actor, not a successor
effect owner; its failure retains uncertainty. This proves late delivery of the
original request, not cancellation or quiescence of an already accepted daemon
operation. CLI death does not cancel work already accepted by Docker.

### Process ownership and failure exits

- Apply the selected parent-death protection before exec on the original
  ChildIo route. Capture the original parent PID before spawn; constrain the
  keeper to the reviewed lifetime main-thread spawner. In `pre_exec`, set
  `PR_SET_PDEATHSIG=SIGKILL`, then compare `getppid()` with that captured parent;
  fail before exec on mismatch. Use async-signal-safe operations only. No
  credential-changing hooks, set-ID executable or file capabilities. This does
  not cover descendants or cancel daemon requests.
- Keep the original Child and its pre-exec transferred pidfd until actual
  wait/cleanup disposition. The candidate routes poll failures through bounded
  original-handle cleanup and retains sticky original-wait debt, including real
  ECHILD. Drop only signals through that retained original pidfd; it never mints
  a successful wait. Eight process-only controls cover this route. Prepared
  pipe errors before spawn and failures after obtaining a Child are different
  stages. Never manufacture a returned Child/wait after a spawn error.
- Do not turn poll-error handling into unconditional `Child.kill()` on a numeric
  PID. In particular, ECHILD may mean lost wait ownership and a reusable PID.
  Signal only through a retained original pidfd/verified handle acquired while
  that original process was observable, or retain honest original-child debt.
  Drop must respect the same loss-of-ownership distinction. The selected
  single-thread TEST with no external reaper is not a general reaper guarantee.
- SIGKILL bypasses Drop. The independent harness retains original pidfd/birth
  witnesses and observes actual exit. Exit readability is not a recovered wait
  status: without a retained original wait receipt, `joined` remains unknown.
  Recovery must not rediscover a numeric PID and signal it as the original.
- Current `start -ai`/StdinOnce/EOF semantics do not provide reconnectable init
  query after keeper death. Lost-reply query uses the still-live original
  carrier; crash recovery is cleanup-only. Do not add a second attach/start or
  claim a lost init receipt was reconstructed from Docker process listings.

### Acceptance and retained evidence

Persist independent outcome axes: Create reconciliation, Start/input effect,
original CLI wait/exit, init settlement, exact-ID removal, transient residue and
daemon-generation qualification. A successful rm or empty listing cannot clear
other unknowns. In particular, unknown Create plus early 404 remains unknown;
reconnect/endpoint equality does not close the late-create window.

Recovery may positively match and remove the original full ID/profile at the
observed target. With unproved generation, absence after reconnect is not full
release. A deliberately wrong expected identity qualifies refusal only, not an
actual daemon restart. A trusted-host generation probe, if later adopted, needs
its own positive evidence; peer PID 1/Engine.ID are not that evidence.

Retain exact source/lock/tool/native executable identities, raw journal snapshots
at each gate, actual command/request counts, timestamps in the original clock,
real container IDs, original process witnesses, original errors and cleanup
results. Original wait/init facts remain separate from the typed
`recovery_exact_removal` binding. A retained original release is queried without
new Docker probes; positive recovery removal can remain retained while original
wait/init/generation debt persists. Diagnostic snapshots never become removal
authority; their write failures, including the identity-reader receipt, do not
skip cleanup after recovery admission.

Preserve tombstone/lock/journal as declared retained scope. Retire only regular,
owned, singly-linked `.journal.json.<positive-PID>.<counter>.tmp` files in that
private namespace; unrelated near-match sentinels survive. TEST rescue is separately logged after the expected outcome
and never repairs a failed assertion. Intent/crash tests independently read real
Docker events, require their actual create/start fence in every unfiltered window
and refuse a potentially truncated 256-event history. Those observed zero effects
do not prove daemon quiescence or close late Create. See the
[Docker event boundary](https://docs.docker.com/reference/cli/docker/system/events/).
Acceptance requires the final published
source's original hosted run, including expected debt/refusal outcomes and the
unchanged carrier/init/Guardian regression scope. Local checks are preparation.

Behavioral oracles remain Runtime's frozen
[intent ACK loss/cutoff cases](https://github.com/agent-teams-ai/agent-runtime/blob/be8a55df3f5cf177a08fe7e2c5492c957872cbaf/packages/contexts/agent-execution/tests/features/contained-agent-turn/docker-host-custody-claim-init.test.ts)
and [attach-before-start/unknown-create reconciliation](https://github.com/agent-teams-ai/agent-runtime/blob/be8a55df3f5cf177a08fe7e2c5492c957872cbaf/packages/contexts/agent-execution/src/features/contained-agent-turn/adapters/outbound/host-custody/docker/engine/node-unix-socket-docker-engine.ts).
Their synthetic results do not replace real Docker qualification. Parent-death
implementation follows the narrow [Linux creating-thread semantics](https://man7.org/linux/man-pages/man2/PR_SET_PDEATHSIG.2const.html)
and [Rust pre-exec constraints](https://doc.rust-lang.org/std/os/unix/process/trait.CommandExt.html).

## Native-owned TypeScript development consumer

This next increment supplies a **versioned development fixture**, consumed from
the separate contract and client packages under [client-fixture/](client-fixture/).
It qualifies the missing TypeScript → keeper → init → Docker path on the same
closed synthetic profile. It does not select a generic production launch codec,
Linux execution profile, public package, native release tuple or fallback.
The native owner retains the wire and implementation; Runtime's seven ports do
not change. The nested JavaScript workspace supports these real TEST packages
and does not convert the root Rust repository's pending bootstrap into admission.

### Reviewed increment and acceptance

The implementation review on 2026-12-02 covered ownership, pre-acquisition
negotiation, independent clocks, original-attempt uncertainty, bounded transport
and packaging. A separate Runtime integration review required the unread-ACK
case below and rejected forwarding `performance.now()` as a native deadline.
These are engineering reviews of this TEST increment, not acceptance of the
product's Linux profile or a frozen production API.

| Ordered change | Independent acceptance |
| --- | --- |
| Native negotiation before any journal allocation, recovery admission or Docker observation/effect | Literal-wire mismatch, command-before-hello, EOF, oversized/unfinished frame and actual failed ACK leave the namespace unallocated. Recovery negotiates the original key and cannot create it. |
| One explicitly fixture-only protocol/version and original attempt/purpose/mode | The kernel-checked inherited TEST descriptor is still required. Unknown fields, another profile/mode, unsupported version and production selection refuse. Later commands carry the selected version; there is no legacy fallback. |
| Original native clock observation and one workload deadline | The prepared response reports its real `CLOCK_MONOTONIC` sample, boot and time namespace. A consumer derives one deadline from that original sample; delayed admission refuses and neither query nor reconnect renews it. |
| Bounded native-owned TypeScript contract/client packages | Strict TypeScript 7.0.2, compiled ESM/declarations, isolated packed consumer, bounded raw framing and application queues, exact artifact hashes and an explicit development-only selection. No Runtime/GM/PG/provider dependency and no copied native custody. |
| Actual original-child and Docker consumer sequence | Preserve the original keeper handle and distinct wait/init/removal/debt facts; execute echo, lost-reply reconciliation without another launch, partial input without replaying the unknown suffix, exclusive recovery and keeper-crash cleanup-only recovery. Original native reports remain evidence, not product receipts. |
| Existing native regressions | All retained Guardian/init/IO/relay/keeper functions still execute; the 30 original Docker attempt census remains separate from the new client controls and consumer attempts. |

The chosen inherited-channel development contract reuses the selected keeper.
Its estimated incremental scope is 0 production LOC, 700–1,200 TypeScript TEST
LOC and 250–450 Rust TEST/integration LOC, excluding tooling and documentation;
1.5–3 focused engineer-days. Confidence/reliability/complexity are 9/8/5 out of
10 for this bounded scope, not measured availability or a delivery promise.
The production generic contract is a separate viable follow-up requiring the
joint profile, transport/authentication, artifact compatibility and release
decisions below. Adding a second Runtime client or relabelling the old Rust-only
campaign would not exercise the missing consumer boundary.

The completed source candidate was counted separately on 2026-12-02, retaining
those original estimates: 0 production LOC; 711 TypeScript lines in the TEST
contract/client, 463 in the external consumer and 303 in independent boundary
tests, plus 187 in qualification tooling (1,664 total). The native Rust change
adds 713 lines and removes 40, including the independent literal-wire controls
and config-file/FIFO refusal. These are physical source-line counts, including
comments and blank lines; generated files, locks and documentation are excluded.
The increase over the estimate was reviewed with the original-attempt,
configuration binding, bounded-input and isolated-package controls retained.
Neither this count nor local preparation closes the original hosted E2E gate.

### Negotiation and uncertainty

`custody-keeper-client-fixture` version 1 uses the already-owned inherited
AF_UNIX descriptor. The kernel descriptor acquisition and same-UID peer check
are its selected local TEST boundary; a serialized FD number alone grants no
authority, and no hostile same-UID or production transport-authentication claim
follows. A hello is at most 4 KiB including its newline; reading and fully writing
the ACK share one two-second budget. No attempt state is opened before that
native write completes. The hello/ACK also bind the SHA-256 of the exact bounded
configuration bytes that native parsed; no second pathname read may supply that hash. The native
loader opens a nonblocking, no-follow descriptor and requires an actual regular
file before its bounded read; an original FIFO input is independently refused.
The next command is a closed versioned envelope.

The independent Rust harness prepares and records its controller before spawning
the keeper, captures the keeper's original process identity before hello, and
persists those captured facts after ACK. Its first `c01` case deliberately pauses
controller setup for 2.1 seconds while no keeper exists; the native hello budget
remains two seconds. Original Child guards retain failed bootstrap wait/error
facts. Missing process identity still fails the test and never implies release.

A native failed or incomplete ACK write prevents allocation. **A consumer that
did not receive the complete ACK cannot infer that no allocation happened**:
the native owner may already have fully written it and spent the original key.
The independent unread-ACK case observes precisely this ordering. Preserve the
same attempt and its uncertainty; never manufacture a new attempt to hide the
missing acknowledgement. Native exclusion and cleanup-only recovery still own
re-entry. The hello grants neither workload dispatch nor release.

The prepared monotonic sample is the original budget base, not wall time and
not a new lifetime on each query. JavaScript's clock may bound the consumer's
local wait only. The existing native preparation and workload rechecks remain
immediately before their actual effects, including after held ACKs.

Terminal `report.json` and recovery reports remain bounded, original native
TEST observations at the known evidence root after the original process wait.
A process `close`, transport EOF or successfully parsed file cannot fill in an
unknown init/wait/removal fact. The consumer validates and preserves those axes;
it does not turn them into Runtime permission or product truth.

Exact source, package/binary/image inputs, original hosted run and executed
counts belong to the existing native-owner PR. Local compilation and this
reviewed plan are not that hosted qualification.

## Closed Node document TEST continuation

The next bounded native preparation uses the same keeper, journal, init Owner,
control channel and packed client. It adds one fixed `node_document` mode; no
caller-selected executable, environment, mounts or generic launch API is added.
This is the dedicated disposable Linux/no-network experiment already selected
by [LMU I](https://github.com/agent-teams-ai/live-module-updates/blob/main/docs/plans/competitive-extension-implementation-plan.md#135-i--qualify-one-genuinely-isolated-execution-lane),
not Runtime profile admission, a production protocol freeze or hostile shared-host
qualification. The original 88 cases and their retained evidence remain distinct.

The fixed Node 24.22.3 bootstrap is compiled from strict TypeScript 7.0.2. Its
separate TEST image starts from the exact-version official `trixie-slim` image,
resolved once to an observed immutable digest before build. Qualification records
the base, built image, native binaries, bootstrap and expected payload digests.
Only the expected payload digest is built into the read-only image; the actual
self-contained payload bytes arrive through the original bounded input channel.
The bootstrap compares those bytes before importing them. The trusted host never
imports guest source. This proves content-integrity transfer against the native
image's fixed expectation; EF's signature admission and `copyContent()` join stay
at their existing owner and are not replaced by a new verifier here.

The same native CreateSpec applies before any evaluation: network `none`, UID
65532, read-only root, dropped capabilities, no-new-privileges, 128 MiB memory,
64 PIDs, one CPU and a 32 MiB noexec/nosuid/nodev scratch mount. No secrets,
customer workspace, provider command or sandbox-escape probe is part of these
tests. The original <=5-second workload budget and cleanup bounds do not change.

The installed packed consumer exercises three independent native cases:

| Case | Required observation |
| --- | --- |
| Useful document read | The real Node payload asks for one fixed read-only TEST document through the bounded original channel; a host-owned receiver supplies independently expected bytes. Native input/output acceptance and the receiver's useful result remain separate. |
| Changed payload | A mismatched transferred digest refuses before guest evaluation and before any document request. Original Node/init/wait and exact-ID container removal still settle. |
| Current refusal and stop | After one accepted read, the receiver revokes its TEST authority while the original Node remains alive. Wrong scope, stale incarnation and another current-scope request refuse, with only one accepted read. Stop uses the existing owner; original child/group disposition, init settlement and exact removal are retained separately. |

The receiver is bounded development-harness behavior, with no new grant store or
product authority. It does not qualify Runtime PA/RS or a real product receiver.
Initial estimate: 40–80 Rust native-candidate lines, 150–250 executable bootstrap
and payload TypeScript lines, 200–350 consumer/harness lines and 50–100 build/
qualification lines; zero promoted production LOC. Complexity 5/10, expected
reliability 8/10 and fitness confidence 8/10 apply only to this closed TEST scope.
Exact source, actual counts, independent review and the original hosted run must
be recorded before this candidate is described as qualified.

### Signed-byte join within the same native TEST owner

The next narrow continuation consumes the same qualified private EF archive
already pinned by LMU G: producer `d1a711d8772c2c7498c1710d7837552ef3fc0975`,
archive SHA-256 `4731b6cdff8c33b2d133c9ffdb1b1f25d2ecb690a7daf11eecbc90416cb4e537`.
Its public `verify()` then `copyContent()` supplies the actual module bytes before
any keeper acquisition or original five-second dispatch. The image's independent
expected digest, closed Node bootstrap and original native lifecycle stay fixed.
No verifier, signing registry owner, grant store or general dispatcher is added:
the exact producer's TEST registry/tool fixtures are borrowed unchanged, with a
separate source/hash/LOC census and license; only the public installed EF package
is the consumer's runtime verification API.

The three Node cases use that captured executable copy. A fourth case changes a
real signature and requires `artifact.signature` before allocation, independently
checking the unchanged native evidence namespace and absence of its attempt
root. Thus eleven packed consumer cases still create ten original keeper attempts.
Changed copied bytes must still refuse in the actual Node before evaluation, and
the useful/revocation cases retain the same original cleanup evidence. The inert
signing-fixture labels asset is not transferred or activated by the Node receiver.
This proves the narrow signed executable-byte join, not complete artifact runtime
adoption, a new G carrier, a published native binary/image export or production
Runtime/PA/RS qualification. Estimated new code: 100–180 TEST TypeScript lines,
20–50 harness-wiring lines and 30–60 build/input-provenance lines, plus the separately
counted unchanged borrowed fixtures; zero new Rust or production LOC. Root and
independent source review precede publication and the original hosted native gate.

### Bounded development export and relocation preparation

The next native-owned TEST increment exports the exact qualified keeper/init,
saved fixed Node image, existing client/contract archives, payload expectation
and notices. It does not rebuild those inputs. A fresh dedicated Ubuntu 24.04
x64 job consumes an externally pinned original artifact ZIP digest and exact
source/run tuple before any extraction, image load or native launch. A fixed
member census, per-file hashes and expanded bounds close the bundle; the image
archive is limited to 512 MiB and the whole ZIP/expanded closure to 650 MiB.
The observed compiler/ELF interpreter and system shared-library hashes constrain
host eligibility; the exact saved image separately supplies the guest ABI.
Another runner revision may refuse rather than claiming general Linux portability.

Host admission fixes the same Ubuntu/x64 runner-image version and the exact
three-library closure (`libgcc_s.so.1`, `libc.so.6`, `ld-linux-x86-64.so.2`).
Producer and consumer require a unique plain x64 cache row for each name, its
canonical system path and identical bytes, the interpreter's canonical target,
and recursively closed ELF `DT_NEEDED`. Unknown/duplicate/hwcaps candidates,
loader search/audit/filter directives in any closure object, nonempty `LD_*` or
`GLIBC_TUNABLES`, and active system preloads refuse. No keeper, `ldd` or loader
execution is needed to inspect this host closure. The whole cache hash remains
an expected/actual diagnostic, since unrelated entries do not identify these
three dependencies. The read-only `ldconfig -p` inventory has a separate 1 MiB
bound; ordinary command output remains 64 KiB. The saved image owns the guest ABI.

The existing development-only FixtureArtifact/client and the four unchanged
signed Node cases qualify relocation: four tests, three original keeper attempts,
plus wrong-ZIP-digest and corrupted-binary refusals before native effects. No
Rust, protocol, guest, journal, engine or Runtime/G carrier changes are planned.
The loaded image remains within the dedicated ephemeral job until runner disposal;
this adds no image deletion authority. Only original private staging is cleaned
after established workload/registry settlement. Unknown load or cleanup retains
its root and debt without retry. The strict final gate requires the fresh job
whenever the original trusted selector selects native work.

The seven finite relocation controls in `client-fixture/tools/qualify.ts` use
the exact public `node-or-bun@0.3.0` root development dependency and its explicit
Node adapter. Each request requires strict UTF-8 and keeps its original timeout
and expected exit code. Wrong-digest refusal, verified extraction, original image
load and image observation share a 64 KiB stdout/stderr budget per command;
the two executable lookups and relocated-binary refusal each use 4 MiB combined.
The evidence retains the shared executor's original error code, neutral facts
and nullable bounded output availability. These direct-child control facts do
not establish native resource release.

The pnpm-generated age exception names only this exact freshly qualified public
release. Its source-bound OIDC archive, registry bytes and integrity are verified
before adoption; the normal minimum-age policy for other versions stays active.

Both producer and fresh jobs check out their exact Keeper harness source and
install its frozen root lock before the isolated packed consumers install
offline. The runner is part of that development preparation closure, not a
runtime dependency of `client.tgz`: the client still declares only the private
contract package. The fixed nine-member export and native lifecycle owner stay
unchanged. Qualification of the actual changed control calls belongs to the
original hosted relocation gate and the native-owner PR.

Reviewed estimate: 345–470 helper/wiring/documentation lines, zero native Rust or
production LOC; review again if approximately 500 lines are exceeded. Complexity
6/10, expected reliability 8/10 and fitness confidence 8/10 apply only to this
fixed-host TEST. Root and independent review precede publication and actual
hosted relocation; none is asserted by this preparation plan.

### Shared development configuration and original observation

The private client adds `@custody-fixture/client/development-support` inside the
existing bounded `client.tgz`. `prepareDevelopmentFixture` requires explicit
development selection and an existing private evidence parent. It creates one
new attempt configuration from snapshotted inputs; it does not launch, dispatch
or recover. Production selection refuses before filesystem acquisition.

`awaitOriginalDevelopmentClose` observes only the retained original bootstrap
handle under a fixed 15-second local wait, including failure before Prepared.
`observeOriginalDevelopmentFixture` then reads that attempt's original report
through a nonblocking no-follow descriptor, with a 64 KiB bound and strict UTF-8.
It correlates the original reference, Prepared binding, optional dispatch permit,
clock, keeper/init/container/image and attach identities. A supplied permit is
checked even when the report has no accepted deadline. It performs no stop,
query, dispatch, recovery, Docker inspection or cleanup action.

The versioned observation keeps final init and latest init separate, preserving
false/null facts, cleanup debt, incomplete output and unknown write effects.
The owner report remains opaque evidence for Runtime; product tests consume the
typed observation. The existing packed native consumer reuses this preparation
and observation while retaining its environment, trace, private Docker oracle,
recovery and failure-only rescue. Root SDK exports, protocol v1, contract package,
SDK runtime dependency closure and the nine outer export members are unchanged.

This is the bounded native half of the Runtime PostgreSQL/native DEV join.
Current-run qualification must precede consuming its authenticated original
export. Stable SDK, native executable and used payload bytes can be pinned to a
qualified support checkpoint; a rebuilt image is not assumed identical. Freeze
the current export's exact image ID and image-archive digest before acquisition,
load that original archive once, and retain the current source/run/attempt and
image qualification. Historical image identity is provenance, not equivalence.
Strict boundary tests plus actual packed producer/fresh native gates qualify the
helper; production profile and release admission remain separate.

The relocation harness may retain one failure-only event observation after its
original native consumer/rescue and signing cleanup attempt. The fixed positive
Node case must have retained an unknown create outcome at this source's original
normal Create CLI deadline (eight seconds under the explicit successor; the
retained earlier campaigns used three). Shorter preparation expiry or controller
loss is not eligible for this sample. Its regular, no-follow report/config reads stay within the canonical
owned private attempt. These reads and the single read-only Docker events command
each have a 64 KiB bound; the command has a 3-second bound
and strict UTF-8. It queries a completed wall-time window on the selected endpoint
and existing private config, then checks every retained event against the exact
attempt, nonce, name, create fingerprint, image and time window. Unmatched output
is counted without retaining its attributes. Empty/refused/incomplete history
remains unknown. Even a matching event does not establish original-daemon progress:
daemon generation remains unqualified. This diagnostic is neither a closure nor
an admission receipt. It creates, retries and removes nothing; evidence failure
does not replace the original failure or make cleanup depend on diagnostics.

## Consumer work that remains separate

The current ordinary Runtime profile is explicitly
`ordinary-codex-macos-arm64-0.153.4-v1`. A Linux native implementation requires its
own closed accepted execution profile, technical receipts, limits, credential
and PA/RS mapping, and public Host acceptance. Swapping a process implementation
does not extend that Darwin profile.

The existing Darwin real-process tests can continue their exact qualified scope
in parallel. They do not qualify Docker, hostile Linux, H2 continuing-turn
semantics or LMU's hostile-code profile. H2's request-correlated tool offer and
app-controlled model loop belong to its Host. LMU profile I consumes real native
containment and current receiver authority; it cannot use the trusted fixture
as a sandbox. C0–C3 capacity and release accounting must use the actual native
unit and observed release facts, not introduce a second global allocator or
reuse a process exit as proof that an external effect settled.

This first fixture is an engineering prerequisite. Native production execution,
the exact artifact/client tuple and final Runtime/LMU adoption remain unfinished.

The intended owned repository also owes the organization
[new repository bootstrap](https://github.com/agent-teams-ai/.github/blob/main/docs/repository-admission.md#new-repository-bootstrap),
including full FMS v1.1 adoption and actual native Foundation coverage. The
[mixed-stack source decision](docs/decisions/0001-mixed-stack-bootstrap.md) now
configures real root Foundation/FMS/Stack tooling, complete source ownership and
the original native execution route. Its exact historical compatibility scope
does not exempt native source from quality gates. The final source result keeps
both admission fields false. Published-source qualification, Central
registration, installed required-check enforcement and resulting-main evidence
are still required before repository admission can be claimed. No source profile
or native fixture result selects a production Runtime/LMU profile.
