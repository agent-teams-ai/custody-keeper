# Custody Keeper native development preparation

Status: **NATIVE TEST CANDIDATE — MIXED-STACK SOURCE CONFIGURED; ADMISSION NOT CLAIMED**. The first-party repository
[`agent-teams-ai/custody-keeper`](https://github.com/agent-teams-ai/custody-keeper)
was created on **2026-11-29 at 19:48:50 UTC**, repository ID **1477001557**,
with default branch `main`. It owns this preparation for the native lane selected
by Agent Runtime. The original creation/preparation checkpoint is retained below;
current source and exact hosted receipts belong to
[the existing native-owner PR](https://github.com/agent-teams-ai/custody-keeper/pull/1).
Repository visibility is public; visibility does not prove required-check
enforcement, native Foundation support or production admission.

Independent source reviews are retained by hash in
[preparation provenance](provenance/preparation.json). At that original checkpoint,
Rust compilation, formatting, native execution and release were not claimed. Source commit,
workflow run and artifact fields in that provenance are deliberately `null` in
this prepublication snapshot; subsequent immutable publication and execution
evidence must record the actual values without rewriting this checkpoint as a
qualification result.

The retained negotiated Guardian slice implements one concrete guarantee: a development client must
finish explicit protocol negotiation before the fixture opens custody state or
dispatches a command. A successfully written handshake acknowledgement selects a
protocol; it is not execution authority, process readiness or a cleanup receipt.

The additive [bounded init TEST slice](init-fixture/README.md) now implements the
next six native acceptance cases: pre-spawn descriptor/pipe checks, one original
launch, partial I/O, bounded streams, EOF-first signal/wait under Tini, and retained
cleanup debt on controller loss. Its own exact-source Docker qualification is
required; it does not turn this repository or the native product into qualified
production infrastructure.

The same lane includes the host keeper's private original-attempt journal,
cleanup-only crash recovery and real Docker fault scenarios. Continue from the
[ordered keeper contract](NATIVE-CONTRACT.md#keeper-test-continuation--original-journal-and-cleanup-only-recovery)
and [lifecycle test matrix](init-fixture/README.md#additive-host-keeper-carrier-test--candidate).
The native-owner PR records the exact source and its executed qualification.

The additive [TypeScript development consumer](client-fixture/) supplies the
next native-owned contract/client fixture and isolated packed consumer. Its
versioned handshake precedes keeper allocation; the actual Docker run keeps
original attempt, clock, partial-input and cleanup facts. Follow the
[reviewed increment](NATIVE-CONTRACT.md#native-owned-typescript-development-consumer)
for its acceptance and limits. A development client and passing fixture do not
select a production client, Linux profile, artifact release or Runtime adapter.

## Ownership

The accepted [Runtime native coordination contract](https://github.com/agent-teams-ai/agent-runtime/blob/1490d08913e9be09e9fd161e033d705c8fd0652c/docs/architecture/agent-runtime-architecture-program-plan.md#native-team-coordination-contract-native-integration)
assigns keeper, init, native protocol, generic client and native artifacts to a
separate native owner. Runtime retains its existing seven consuming ports and
the product-owned execution adapter. This candidate adds no code to Runtime or
LMU. [NATIVE-CONTRACT.md](NATIVE-CONTRACT.md) separates those accepted boundaries
from this provisional development protocol and the remaining production work.

## What the candidate contains

`fixture-oracle/` retains the exact Rust workspace from
`agent-runtime@1490d08913e9be09e9fd161e033d705c8fd0652c`. It is historical source and
a behavioral oracle, not the greenfield production implementation. Its existing
Guardian remains the only process owner used by that retained fixture. The Supervisor
crate is retained solely to preserve the original workspace and Cargo lock;
this slice does not integrate or qualify a generation Supervisor.

Two additive Rust files provide that negotiated-fixture change:

- `fixture-oracle/crates/guardian/src/bin/negotiated-guardian-fixture.rs` connects
  the existing bounded handshake codec to the existing Guardian. Opening the
  Guardian follows successful acknowledgement, including its write and flush.
  The negotiated version remains fixed for the connection. A later hello or a
  request using another version is rejected without dispatch.
- `fixture-oracle/crates/guardian/tests/negotiated_fixture.rs` supplies a separate
  literal-wire Linux client. It runs the actual fixture binary and actual
  synthetic process tree, observes process birth/image identity independently,
  and checks original parent and descendant settlement after termination.

The existing Rust source files, `Cargo.toml`, `Cargo.lock`, toolchain file and
Apache-2.0 license are unchanged. [Source provenance](provenance/oracle-source.json)
records their original Git blobs and SHA-256 values. Original source attribution
is preserved. The new files are native development fixture code under the same
Apache-2.0 license. This is not a third shared-types repository or a Runtime
fallback implementation.

## Qualification commands

The retained toolchain is Rust **1.97.1**, edition 2024, with the existing locked
dependencies. Run from `fixture-oracle/` on an ordinary disposable Ubuntu 24.04
x86-64 runner:

```sh
rustup toolchain install 1.97.1 --profile minimal --component rustfmt --component clippy
cargo fmt --all -- --check
cargo clippy --locked -p atomic-state-file -p boundary-protocol -p execution-guardian -p boundary-supervisor --all-targets -- -D warnings
cargo test --locked -p atomic-state-file -p boundary-protocol -p execution-guardian -p boundary-supervisor --lib --bins
cargo test --locked -p execution-guardian --test guardian_evidence -- --test-threads=1
cargo test --locked -p boundary-supervisor --test supervisor_evidence -- --test-threads=1
cargo test --locked -p boundary-supervisor --test supervisor_host_evidence -- --test-threads=1
cargo test --locked -p execution-guardian --test unix_containment_evidence -- --test-threads=1
cargo test --locked -p execution-guardian --test negotiated_fixture -- --test-threads=1 --nocapture
```

The ordinary hosted route includes the nine existing Supervisor integration
tests and four ordinary Linux containment cases. The existing delegated-cgroup
case remains visibly ignored; its separate profile is not qualified by this
selection. Adding these 13 tests supplies missing CI coverage, not evidence that
the previously observed three-second Docker Create failure is repaired.
The [retained native TEST history](docs/qualification/native-test-history.md)
preserves original source/run identities, failed attempts and unresolved debt.

The [hosted workflow](.github/workflows/native-fixture.yml) records its
actual checkout, toolchain, lock digest, runner identity, logs and built binary
digests. All action references are full revisions. The init slice adds an isolated
container job and an always-evaluated final gate; the original Guardian job is
preserved. A hosted result applies only to its actual source, run attempt and
observed Ubuntu image. `ubuntu-24.04` is a runner label, not an immutable image
digest; the observed image version is retained in the evidence.

### Offline development tools from the first hosted run

The same workflow stages a separate development artifact from the **actual
selected** Rust 1.97.1 toolchain and `cargo vendor --locked --versioned-dirs`.
It includes compiler `bin`, `lib`, existing `libexec`, applicable license notices,
the exact lock/toolchain files, version observations and a complete file manifest.
It exports all 44 locked registry crates. No home directory, rustup state,
registry authentication, download cache, built product or Docker image is copied.

The [packaging helper](scripts/export-offline-tooling.py) measures the selected
compiler directories before copying, verifies copied file hashes, confines links,
checks the vendor closure and package checksums against the lock, and refuses an
oversized artifact. Limits are 1.5 GiB expanded compiler files, 256 MiB expanded
vendor files and 512 MiB compressed archive. These are bounds, not measured sizes;
actual sizes and SHA-256 values come from the original hosted exporter. Component
legal notices are retained even though bulk documentation is omitted.

A complete tooling archive is uploaded even if formatting or a subsequent native
gate fails. The original Rust gates still execute on the unchanged checkout after
toolchain setup, and every gate failure keeps the job failed. No error is hidden
with `continue-on-error`. Tool availability and native qualification remain
separate outcomes.

After verification and extraction into a new owned directory, invoke the actual
`toolchain/bin/{cargo,rustc,rustfmt,clippy-driver}` executables. Use a task-specific
PATH, Cargo home and target directory, then `--offline --locked` with Cargo's
explicit `source.crates-io.replace-with` and `source.vendored-sources.directory`
configuration pointing to that extracted vendor directory. The retained original
vendor config contains its producer path for provenance and must not be mistaken
for a portable local path. No local rustup installation is needed for those direct
binaries. Formatting corrections may touch the additive negotiated files or
`init-fixture/`; historical oracle bytes remain fixed.

The new acceptance cases are:

| Boundary | Independent expected result |
| --- | --- |
| Command before hello | Typed rejection, no owner state directory, no dispatch |
| No mutual version or malformed hello | Rejection before owner state exists |
| EOF before hello | Normal exit with no owner state |
| Oversized first frame | Existing bounded framing rejection before owner state |
| Failed acknowledgement write | No `Guardian::open`, even for a valid hello |
| Version change after negotiation | No forbidden operation; connection retains selected version |
| Replay and repeated hello | Same actual process identity, one spawn, repeated hello rejected |
| Lost spawn acknowledgement | Query observes the original process; another request for the same operation does not launch again |
| Successful explicit termination | Original parent and descendant identities disappear; original fixture process and reader are joined |

The test controller keeps the original fixture process handle. On a failed test,
it first stops and joins that original owner, then uses the same Guardian recovery
implementation to attempt cleanup of the two known disposable operation IDs.
Rescue is logged and does not convert a failed test to a pass. It does not signal
arbitrary process IDs or transfer a live owner to a second custodian.
The hosted test selects a unique, job-owned diagnostic root. Only unresolved
synthetic state retained by the test remains there; a bounded collection step
copies that root into the original evidence artifact. Special files and symlinks
are refused, with a 16 MiB bound. These are failure diagnostics, not proof that
cleanup completed. Ordinary successful temporary roots are removed by the test.

## Repository bootstrap source configuration

This intended owned native repository must complete the organization
[new repository bootstrap](https://github.com/agent-teams-ai/.github/blob/main/docs/repository-admission.md#new-repository-bootstrap):
full immutable FMS v1.1 adoption, Foundation quality/source coverage, the real
native route, identity/registration and required-check enforcement. The current
[source decision](docs/decisions/0001-mixed-stack-bootstrap.md) configures the
published Foundation 4.3.1 / FMS 0.4.14 / Stack 0.6.0 cohort and its actual
mixed-stack route. The one owned
[FMS adoption profile](architecture/feature-module-profile.json) binds that
decision. The private root package checks both SDK modules, the finite
native role/public-surface mapping, all three Cargo roots, historical sources,
client qualification and repository tooling. No maintained source is excluded.

The [ownership map](docs/architecture/mixed-stack-source-ownership.md) records
the complete source census, original dual toolchains and running instructions.
The unconditional [Repository Quality](.github/workflows/repository-quality.yml)
job executes root `pnpm run check`, including the original client build/tests
and complete existing native route. Foundation's protected typed lint applies
to the runtime SDK boundaries; strict compiler coverage and actual original
gates also cover development/test/tooling source. Those distinct observations
must not be described as an all-source typed-lint result.

The profile and final FMS join describe **source adoption configured for TEST**.
They grant neither repository nor production admission. Exact published-source
quality/native/relocation/Runtime checks, Central registration, installed remote
enforcement and resulting-main verification remain explicit obligations. The
canonical identity and admission callers are checked separately; workflow files
alone do not install required checks.

The bounded [Rust source-facts development tool](tools/rust-source-facts/README.md)
now provides a concrete step toward that adapter: original Cargo/source
observations, explicit refusals, and a public FMS kernel projection. Its separate
`Rust Source Facts` workflow qualifies this tooling and retains original reports.
Its original missing-profile refusal and `candidate-not-adopted` finite result
remain scoped controls. The root adoption join binds the selected profile and
complete source-quality inputs to fresh native receipts; it does not rewrite
those historical or scoped results into production admission or change the
native SDK's private TEST selection.

## Limits and continuation

The retained Guardian fixture uses the inherited trusted synthetic process-group profile. It does
not qualify hostile containment, Docker, init under Tini, production credentials,
an application turn, provider acceptance, process-independent deadlines, transport
authentication, or a durable production launch/recovery journal. An EOF or fatal
framing error after launch retains the historical Guardian recovery semantics;
pipe closure is not a promise of automatic cleanup. Current tests perform explicit
termination and independently observe it.

The borrowed protocol version numbers and Guardian response shape are provisional
development fixtures. Negotiated header behavior does not establish the complete
independently frozen N/N-1 production client/server matrix. No production package
or Runtime adapter may select this binary as a fallback.

The init stream/process and keeper journal/recovery candidate have their
[native acceptance and exact TEST image evidence](init-fixture/README.md).
Continue from the current native-owner PR and the
[TypeScript consumer increment](NATIVE-CONTRACT.md#native-owned-typescript-development-consumer)
without repeating the completed keeper recovery implementation. Runtime ordinary Linux
profile, credential mapping and authority receipts remain separate owner work.
H2's application-controlled continuing-turn loop belongs to its Host; this native
fixture neither implements that loop nor requires an LLM call.
