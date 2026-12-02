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
| Launch configuration | Validated command/args/environment, mounts and descriptor mapping, explicit host versus container paths; PID/FD alone grants no acquisition authority | Guardian retains its fixed tree; init TEST has five closed synthetic modes, validated private descriptors and pipes established before spawn; general launch/mount codec remains unselected |
| Time and owner loss | Native acceptance of the selected clock/deadline, independent enforcement, stdin-first stop, reconnect cannot extend lifetime; unavailable Docker retains cleanup debt | Init TEST retains one monotonic lifetime and observable cleanup debt; the host carrier/absolute-deadline candidate now has source and real-Docker cases awaiting its original qualification; journal/reconnect/recovery remain |
| Streams and completion | Ready/start failure, bounded finite I/O, partial-write accounting, EOF and exit; transport completion never means provider-semantic acceptance | Init TEST distinguishes original custody, exact kernel-pipe writes, queued output, unknown effect, original wait and cleanup debt; production stream/API freeze remains pending |
| Query and recovery | Technical query and retained references; client launches/reattaches the single live/recovery owner; cleanup-only recovery cannot become a second launcher | Existing Guardian replay/query is observed; production bootstrap, exclusive recovery and durable Docker journal remain |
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
declared in-container TEST scope. Host keeper transport, production tuple and
repository bootstrap remain open.

## Next keeper TEST slice — carrier candidate, not qualified

The first [host carrier increment](init-fixture/README.md#additive-host-keeper-carrier-test--candidate)
now has a Rust keeper and three host test functions in the existing native lane.
It uses explicit Docker CLI attach-before-start and an isolated stdio TEST mode,
binding one same-boot/time-namespace absolute deadline. Its eight scenario runs
exercise carrier/refusal, controller loss/stall and honest cleanup-debt outcomes;
they are not completion of all eight lifecycle cases below. Original hosted
qualification is required before continuing the journal/recovery increment.

Keep this continuation in the native owner: one host-side Rust keeper, one
disposable container and the existing synthetic workload. Preserve the Guardian
and init cases. No production transport, client/image tuple, Runtime adapter or
new execution profile is selected by this plan.

The current [image entrypoint](init-fixture/Dockerfile) is Tini → test runner;
the controller and each case's Tini/init are inside that container. Its fd3/peer
checks therefore do not establish host keeper → container init transport. The
next fixture must put controller/keeper on the host and use Tini → init as the
container entrypoint. Namespace PID1 exit terminates remaining namespace
processes ([Linux PID namespaces](https://man7.org/linux/man-pages/man7/pid_namespaces.7.html));
init cleanup debt, that later termination and Docker removal are separate facts.
The current inner-process TEST rescue is not external keeper recovery evidence.

Implement in this order:

1. **Prove the actual carrier first.** Evaluate the frozen Runtime
   [attach-before-start and exact-ID reconciliation behavior](https://github.com/agent-teams-ai/agent-runtime/blob/be8a55df3f5cf177a08fe7e2c5492c957872cbaf/packages/contexts/agent-execution/src/features/contained-agent-turn/adapters/outbound/host-custody/docker/engine/node-unix-socket-docker-engine.ts)
   as an oracle; it does not supply a Rust transport or authorize a TS fallback.
   Record one provisional TEST carrier, actual daemon endpoint/version, image/init
   identities and descriptor ownership. Prove bounded I/O and identity rejection
   across the real host/container boundary before workload Start. A pathname
   AF_UNIX alternative must experimentally establish its mount/UID/PID-namespace
   peer checks; inheriting or serializing the number `3` is not that proof.
2. **Bind original intent, clock and recovery before lifecycle effects.** Retain
   the acknowledged attempt/purpose key before preparation, then acknowledge the
   immutable Docker intent before create. Specify the journal write/ack failure
   contract and lifetime-exclusive live/recovery lock. The retained
   [atomic replacement primitive](fixture-oracle/crates/atomic-state-file/src/lib.rs)
   expressly provides no fsync/power-loss guarantee; keep a process-crash-only
   test claim explicit until stronger durability is qualified. Bind the original
   engine/host/boot identity, create fingerprint, accepted clock/deadline and
   returned container ID. Recovery cannot reset a duration or infer original
   release from a different daemon. Unprovable identity/deadline permits no new
   workload and retains debt. Recovery remains cleanup-only for the same key.
   The carrier's SO_PEERCRED peer may be a socket-activation listener rather than
   dockerd; peer PID/birth and persistent Engine.ID alone do not qualify restart
   generation. Prove that generation before the changed-daemon recovery case,
   or retain unknown/debt without claiming absence.
3. **Run the eight cases below through that keeper and carrier.** Use real Docker
   operations, original process handles and independent resource observations.
   Drop actual replies or kill/stall the owned controller/keeper at the named
   windows; a synthetic daemon does not qualify these lifecycle results.

| Case | Required discriminator and refusing outcome |
| --- | --- |
| Intent before effect | Unacknowledged Docker intent prevents create. Missing validated workload dispatch permit prevents workload Start; init-only preparation retains its separate bounded authority. A changed request cannot reuse the original attempt/purpose identity. |
| Lost create ACK | Independently observe the real created ID, lose its reply, then reconcile that same ID without another create. An unknown create followed by an early 404 stays unknown; inject late creation and require cleanup. Name/label alone cannot authorize a mismatching resource. |
| Host-to-init transport | The real host keeper reaches only the intended daemon/container/image/init. Wrong identity, incompatible hello or incomplete ACK starts no workload; a paired valid run proves the same carrier works. |
| Lost Start/input ACK | Observe one workload incarnation and query the original attempt without a second launch. Exercise partial input and stalled output through the complete carrier; distinguish transport acceptance, child-pipe bytes and unknown effect, with no ambiguous replay. |
| Controller death/stall | Kill the external controller or stop it reading. The live keeper still enforces the original deadline and EOF-first cleanup; attach/output backpressure cannot stall that enforcement. |
| Keeper crash/recovery | Kill keeper after intent, after create before ID persistence, and after workload start before its receipt. Recovery acquires exclusive ownership, finds/cleans original resources and never restarts workload; a second live owner refuses. |
| Docker unavailable | Deny Docker access during cleanup: retain a recoverable reference and debt, not release. Restored access reconciles the original ID; changed daemon/boot identity refuses an unsupported absence claim. |
| Exact release and isolation | Observe original child/init settlement, container removal and the declared residue scope separately. Unrelated container/process witnesses and a read-only source-mount sentinel survive. A replacement with the same name is not the original owned ID. |

Accept this TEST slice only from the exact published source's original hosted
run: retain all eight outcomes, source/lock/toolchain and carrier/image/profile
identities, original resource IDs and cleanup/debt observations. The negative
cases must retain their refusing outcomes; harness rescue is separate evidence.
Native fixture acceptance does not close production API/bootstrap or the later
TS client → keeper → init → Docker product/Host acceptance.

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
including full FMS v1.1 adoption and actual native Foundation coverage. Its current
Rust stack remains `unsupported_stack_pending` under the existing configuration
checker until the Foundation/Central owners deliver a reviewed native adapter.
Native fixture PASS, an absent JavaScript manifest, a plan or a private repository
does not satisfy or exempt that route. Do not fabricate a pnpm/Bun package to
obtain a green bootstrap. Implementation and fixture evidence can advance while
this precise owner prerequisite remains pending.
