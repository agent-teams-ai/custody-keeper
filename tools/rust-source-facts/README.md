# Bounded Keeper Rust source facts

This development tool observes the two existing native source roots. It does
not grant product admission, choose a native execution profile, execute a
workload, or change the historical oracle. Its new Cargo workspace is a third
tooling root and retains a separate mandatory tool-check obligation; checking
the two native roots is not a census of the entire repository.

## Closed observation contract

The selected source profile is the existing Linux x86-64 debug/test build with
Rust 1.97.1. Cargo metadata supplies the original two workspace/package/target
identities and declared dependencies, including the cross-root paths to
atomic-state-file and boundary-protocol. Both original locks remain immutable.
Metadata is collected with `--locked --offline --no-deps`; it is not evidence of
compilation or native execution.

The producer uses the exact locked Rust AST parser, never regular expressions
as a parser. It reads all actual `.rs` source under the selected roots, records
content digests and accounts for target/module reachability. Regular files and
contained paths are required. A changed input, an unaccounted source file or an
unsupported generated source prevents completeness.

The supported source forms are ordinary and inline modules, literal `#[path]`
modules outside inline contexts, local/crate/dependency paths, grouped imports,
plain path type aliases, owned-module globs and republications. External globs
refuse because this tool has no external export census. Associated paths require
an observed enum variant or supported impl/derive item; a known prefix cannot
make an unknown tail resolve. Alias cycles and ambiguous names refuse. Physical
module directories remain separate from logical module names.

References in bodies, types, patterns and supported macro inputs participate.
Bindings follow their lexical scopes; a later, nested or inactive declaration
does not hide an unresolved name. Cfg is selected only against explicit
Linux/x86-64/gnu/unix/debug/test facts, including parameter, field and associated
item attributes. Unknown conditions and features refuse. Target and dev Cargo
dependencies retain their contexts; optional dependencies need a separate
resolved-feature adapter. Inactive module source remains in the hashed census;
it is not qualified for another target.

Macro handling is closed and explicit. Standard expression/format/vector/match
macros and exact serde/serde_json forms may be supported only when their
owned-source references are accounted for. Literal include_str inputs are
content-bound assets, not Rust imports. Cargo binary environment references
must identify actual declared targets. Arbitrary macro definitions, unsupported
attribute expansion, code includes, unknown cfg, ambiguous resolution and any
unobserved generated reference are failures, not empty edges.

Each output keeps source completeness separate from architecture. The public
FMS kernel remains the only FMS rule implementation. It consumes explicit
consumer-owned file/feature/role/surface facts and the resolved graph. This
collector's standalone route intentionally does not select a Rust FMS layout
profile. The adapter must refuse a missing mapping rather than assign invented production
roles to the retained oracle or to mixed-purpose files. A complete selected
source graph can therefore coexist with an unsuccessful architecture result.

`complete` describes this closed source/cfg/path observation contract. It is
not a Rust type-directed call graph, an account of external library internals,
a compilation result or production admission. Methods dispatched through value
types are not inferred as new file dependencies; their explicit owned type,
import and expression paths remain observed. `runtime` marks a value reference
or imported value, not a claim about Rust dynamic loading.

Each v2 owned edge preserves its original reference, typed Cargo context,
logical module origin, terminal definition and public reexport/type-alias surface chain. A caller
through `keeper::run` depends on the public owner; that owner's republication
separately depends on the implementation. A direct implementation path stays a
direct edge. `fms.ts` passes these surface-bound uses to two public kernel checks
and retains both full results. Module declarations remain topology, not use imports.

The production pass retains the complete supplied file/role/surface profile.
The test pass receives additional or changed test-context imports. An otherwise
identical test edge is linked to its production edge only within the same exact
manifest, target name/kind and source path. Equality includes physical/logical
origin, line, edge kind, mode, reference, reexport, definition, external package
and the complete surface chain. Context labels or file endpoints alone are
insufficient. Raw edge indices, production/test coverage links and declarations
form an exhaustive partition; no original fact is deleted.

Only the secondary test view omits `compositionSurface`, because test edges do
not establish production assembly and that marker grants them no access. All
other surfaces, republications and declarations remain intact. Additional test
origins use their real physical paths as `testFiles` in that view; production
imports from the same file remain independently checked. Overall architecture
success requires both reports to pass. No diagnostics are filtered.

Every observed source file still needs exactly one explicit ownership entry in
the supplied production/test partition. An active production file cannot be
classified only as a test. Active production/test file sets, inactive module
indices and files inactive under all selected contexts remain in the coverage
receipt. Inactivity grants no other-platform qualification. Mixed-purpose
source still needs a faithful owning mapping; the tool does not assign one.
An absent mapping is recorded as
`missing-owned-rust-fms-profile`.

The authoritative discriminating example is the actual
`init-fixture/src/bin/custody-keeper-fixture.rs` path module, its keeper child
modules and `io_probe` republication, and journal's cross-root dependency on
atomic-state-file. A crate list or `imports: []` does not represent that graph.

## Verification boundary

Tool tests must parse real Rust files and verify resolved positive and rejecting
cases. The actual two-root command must retain all source hashes, target/cfg
selection, macro assumptions and diagnostics. Public-kernel tests separately
prove that emitted references reach the existing FMS rules. Successful parser
execution alone is not successful source completeness or repository bootstrap.

The SDK remains private and TEST-only. Cargo/native lifecycle qualification,
the tool's own coverage, strict TypeScript adapter checks, Foundation adoption,
central admitted package graph and hosted enforcement remain distinct gates.

## Owning commands and retained output

The separate `Rust Source Facts` workflow runs on the actual pull-request/main
checkout with Rust 1.97.1, Node 26.12.1 and pnpm 11.28.10. It fetches all three
locked Cargo closures, then uses offline locked commands. It checks only this
new tool's formatting, Clippy, Rust tests and strict TypeScript/public-kernel
controls; it preserves the original native workflow and its qualification.

For a local run, use those exact tools and a fresh absolute evidence directory
outside the checkout. `KEEPER_RUST_FACTS_TEST_EXPORT_DIR` must be an existing
fresh absolute directory. The Rust fixture tests write public/deep, inline-test,
changed-alias and composition-wiring JSON bundles once. They contain actual parsed reports plus original temporary
source bytes; TypeScript checks every bundled hash before using the reports.
The fixture Cargo metadata is explicitly test data and is not the actual
Keeper metadata observation.

```sh
cargo fmt --manifest-path tools/rust-source-facts/Cargo.toml --all -- --check
cargo clippy --locked --offline --jobs 1 --manifest-path tools/rust-source-facts/Cargo.toml --all-targets -- -D warnings
cargo test --locked --offline --jobs 1 --manifest-path tools/rust-source-facts/Cargo.toml -- --test-threads=1
cargo build --locked --offline --jobs 1 --manifest-path tools/rust-source-facts/Cargo.toml
pnpm install --frozen-lockfile --ignore-scripts --engine-strict --strict-peer-dependencies
pnpm --filter keeper-rust-source-facts-development --fail-if-no-match run check
node tools/rust-source-facts/collect.ts ROOT EVIDENCE RUSTC CARGO PRODUCER CARGO_HOME
```

The last command takes six absolute paths. RUSTC and CARGO identify actual
compiler/toolchain binaries, not rustup shims. PRODUCER is the just-built
`keeper-rust-source-facts` binary. The launcher runs rustc identity, each original
Cargo metadata command and the producer as sequential direct children through
the public `node-or-bun@0.3.0` executor. Each has a 60-second deadline and strict
UTF-8 capture; the combined stdout/stderr limit is 64 KiB for identity and 4 MiB
for metadata/producer. Rust itself starts no subprocesses. Original streams,
exit/signal/close facts, executable digests and source snapshots are retained.

The source command exits zero only for complete selected source observations.
`source-result.json` separately retains the architecture refusal or kernel
result, and always records `repositoryAdmission: false`. The public-kernel
positive and negative fixtures are development controls. The separate root
[source adoption decision](../../docs/decisions/0001-mixed-stack-bootstrap.md)
selects the exact owned profile and joins this tool's fresh output to the
complete source census and original native checks; it does not change this
standalone collector contract.

## Proposed finite module candidate

### Current workspace installation owner

The root mixed-stack continuation makes this private tool an actual workspace
dependency with three explicit source subpath exports. Current qualification
uses Node 26.12.1 / pnpm 11.28.10 and the **root `pnpm-lock.yaml`** frozen install,
then runs this package's original check through the root package filter and
runs the native collector. The filter keeps dependency verification under the
root owner; `--dir tools/rust-source-facts` selects the retained standalone
workspace and can reinstall a different peer closure before the script. The nested lock
and workspace policy are retained standalone snapshots. They do not describe
the executed current install: the root FMS 0.4.14 instance also has the root's
optional EF 4.3.1 peer binding. Source Facts CI records both lock identities and
names the root as installer. The separate Node24 client keeps its original lock.

`keeper-module-candidate.ts` is a separate source-only candidate check. It reads
the original two-root evidence without launching Cargo, the observer, native
custody or a workload. The implementation plan is
[finite-rust-module-join-plan.md](../../docs/architecture/finite-rust-module-join-plan.md).

The fixed candidate accounts for all 46 native Rust files: 29 in native custody,
two additive Guardian files and 15 historical files. Six exact owners are joined
to the real Cargo target/source contexts before any kernel projection. The two
additive files remain separate from historical Guardian even though they share
its Cargo package. Module declarations, inactive observations, external
references and every original production/test link remain in the result.

The public FMS kernel checks the native custody and additive Guardian mappings
in both existing production and additional-test views. Before projection,
literal caller, public reference, mode, owner and surface rules check every
cross-owner edge. Unknown/private paths and unsupported surface chains refuse.
The legacy public `MAX_FRAME_BYTES` constant is a finite compatibility boundary;
it does not classify the whole historical protocol implementation as contracts.

Historical compatibility requires the exact authority digest of
`provenance/oracle-source.json` and all 33 unchanged entries, including the
original locks, toolchain, package manifests, license and protocol assets.
The pure module join reports historical identity as pending. Only the concrete
entrypoint can attach the verified byte proof, original Cargo/context joins and
source snapshots. Historical compatibility is not historical FMS conformance,
and all ordinary native coverage obligations remain.

```sh
node tools/rust-source-facts/keeper-module-candidate.ts \
  --root /absolute/checkout --observed /absolute/evidence/observed \
  --output /absolute/evidence/module-candidate.json
```

The output is a fresh bounded file outside the checkout; refusal or failed
candidate checks return nonzero. `candidateOk` covers only the stated finite
candidate. Every result says `candidate-not-adopted`, `repositoryAdmission: false`
and `productionAdmission: false`. The original collector's missing-profile
refusal remains beside it. The implementation plan records the actual combined
source checkpoint: strict TypeScript, all 18 test groups, fresh 46-file source
collection and both kernel views for each checked module passed locally with
the original FMS 0.4.11 pin. Its 1,641 owned edges and 5,440 external references
come from the new observations, not from relabeled historical evidence.
The root bootstrap continuation now uses FMS 0.4.14 for both the source tool and
root public kernel, preserving the original Rust/source contracts and regression
controls. Its full route covers the third Rust root, both actual SDKs and other
maintained tooling. The root result is `source-adoption-configured_TEST` and
requires current native receipts; this finite subresult remains
`candidate-not-adopted`. Exact published-source qualification, remote admission,
native release and product policy remain separate obligations. Neither a local
candidate PASS nor the new source configuration closes old failure/debt records.
