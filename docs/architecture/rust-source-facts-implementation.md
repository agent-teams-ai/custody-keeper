# Keeper Rust source facts implementation

Status: implementation plan for independent review; not repository admission or
production qualification.

## Source and scope

The starting Keeper source is
`be596fc9d39ad992b05fadf18f412efc78e55a52`, the current head of Draft PR #1.
The accepted bootstrap route is the organization repository-admission contract
at `12898ac4df702a5716c1d0adbc0931db04454745`. The native ownership and
TEST-only limits remain those in `AGENTS.md` and `NATIVE-CONTRACT.md`.

Add one repository-owned producer of Rust source facts for the existing
`fixture-oracle/Cargo.toml` and `init-fixture/Cargo.toml` roots. Consume the real
Cargo manifests, lock identities, module files, syntax, conditional branches
and external dependency identities. Reuse a real Rust AST parser already
present in the dependency closure: `syn = 3.0.3`, with its existing exact
`proc-macro2 = 1.0.107` and `quote = 1.0.47` identities. Keep both historical
Cargo locks unchanged; an isolated development tool has its own generated lock.

Connect complete supported facts to the public, language-neutral
`@agent-teams/feature-module-standard` kernel. Do not replace its rules with a
second engine, use its TypeScript/OXC Node runner for Rust, or turn an incomplete
graph into a successful result. The ordinary library implementation in the two
existing TypeScript SDK packages can receive source-quality coverage without
changing its private TEST product selection.

## Implementation sequence

1. Read all actual Rust syntax in both roots. Record the exact supported module,
   path, visibility, cfg and macro forms in the producer contract. Establish
   explicit ownership of retained oracle source, native implementation, test
   modules and the SDK; do not infer ownership from filenames or invent product
   features for the oracle.
2. Add an isolated Rust development tool. Parse complete files with the pinned
   parser, resolve ordinary and `#[path]` modules, local/crate/path dependencies,
   explicit imports, aliases and republications. Observe references inside
   declarations and bodies, not only `use` lines. Bound and contain file reads.
   Missing, ambiguous, unsupported or incompletely expanded facts must refuse.
3. Preserve cfg branches and target identities. Treat macro/derive expansion as
   an explicit completeness boundary: support only forms whose owned-source
   references are established, and report every unsupported form. Cargo metadata
   provides target/package facts; it never substitutes for module dependencies.
4. Add a strict TypeScript adapter that validates producer/source identities,
   maps real consumer-owned structure into public FMS kernel input, and retains
   both source-completeness failures and kernel diagnostics. Empty source or an
   unaccounted source file cannot produce success. No implicit declaration that
   the retained historical oracle is a production module is permitted.
5. Qualify the producer against the actual Keeper binary -> `#[path]` module ->
   journal -> cross-root atomic-state-file chain. Add focused rejecting cases
   for an omitted file, unresolved/deep path, incorrect republication, unsupported
   generated syntax and changed manifest/source identities. These tests must
   inspect real parsed source and the public kernel, not handwritten empty facts.
6. Freeze the complete patch for independent review. Only after that review may
   the existing Draft delivery lane be updated. Keep production and bootstrap
   claims pending until their separate owning full gates and enforcement pass.

## Exclusions and preserved facts

Do not modify files listed by `provenance/oracle-source.json`, either existing
Cargo lock, SDK wire behavior, native custody, Docker ownership, image/profile
selection, production authority, freshness, capacity or H1/H2 decisions.
Do not add a universal Rust framework, change immutable FMS v1.1 or silently
weaken quality-source-coverage/v5. A pure-Rust quality profile is a separate
possible future contract, not a prerequisite for evaluating the existing mixed
repository honestly. This increment does not itself install central admission
callers, publish packages or change GitHub protection.

## Estimate and verification route

Expected increment: 900–1,500 Rust tooling lines, 150–250 TypeScript adapter
lines, 250–450 focused test lines, and 100–180 data/configuration/documentation
lines; approximately 1,400–2,400 lines total. This is an estimate before the full
syntax census, not a promised final count. Reassess before widening the scope.

Complexity: **7/10**. Reliability target: **8/10**. Implementation confidence:
**7/10**, primarily limited by complete Rust name/cfg/macro observations. These
are engineering judgments, not measured qualification results. On an unsupported
case, an explicit failure is preferable to an invented complete graph.

While Engineering Foundation's current `check:changed` is active, perform only
source analysis and implementation. After its owner confirms the heavy lane is
free, use the exact Rust 1.97.1 toolchain and locked offline dependencies for this
small tool's tests, then the actual two-root fact command and focused public-FMS
positive/negative tests under strict TypeScript 7.0.2. Run formatting/lint for the
changed tool. Do not rerun Docker/native lifecycle campaigns merely to validate
source-architecture tooling. Report missing tools or incomplete facts truthfully;
never count a parser-only result as whole bootstrap qualification.

### Implementation checkpoint

The first formatted Rust implementation is 2,187 lines. Its first compiler
check passed; source completeness and architecture qualification are still
pending. Formatting expanded the initial compact draft, and independent review
required explicit refusal and scope handling for associated paths, globs,
platform/dev dependencies, lexical bindings and physical module directories.
The revised total estimate is 2,900–3,400 formatted lines including the strict
launcher and meaningful rejecting controls. This does not expand the supported
language contract or add a general type checker. Reassess again before widening
the selected syntax rather than accepting unknown references.

Rust launches no child processes. The strict TypeScript entrypoint uses the
existing `node-or-bun@0.3.0` executor to capture each direct rustc/Cargo/producer
child under its own deadline, combined output bound and original close facts.
It passes original bounded Cargo stdout and manifest/lock hashes to the Rust
producer. This avoids a Cargo grandchild surviving a producer deadline.

The first increment's final source/test census is 3,510 formatted lines, including
664 lines of independent regression controls and 94 lines of TypeScript tests.
The small increase over the revised range records public-surface provenance,
explicit cfg selection for associated items and bounded file-read controls.
The same closed two-root scope remains; no general type checker or product
profile was added. A separate ordinary hosted tooling workflow retains the
actual source observations and runs the new tool's own gates. Its scope does
not claim central repository admission or repeat native lifecycle execution.

### Context-preserving follow-up

Base: published Draft source `93c57ec5048100cc8ccf24214f71771d14e214db`.
Its original v1 source reports and qualification remain immutable history.
The new v2 report adds typed Cargo context identity and logical module origin;
the selected Linux/debug/test scope and the two observed roots remain unchanged.
This is a bounded 220–360 source-line and 100–180 test/documentation-line
increment, subject to an actual final census. Complexity: 4/10; reliability
target: 8/10; confidence: 8/10. These remain engineering estimates.

The production kernel pass checks every production-context import with the
complete supplied profile. Test-context facts retain exact coverage links to
identical imports of the same manifest/target/source/kind production peer;
only additional or changed test facts enter the test pass. Every raw active
edge must be accounted for, and every inactive file remains in the hashed
ownership census. The secondary test view removes only the composition-surface
marker, which its test-edge rules do not use. The full raw profile, all other
surfaces/declarations and every production wiring obligation are retained.
Architecture success requires both kernel reports to pass; no diagnostic is
filtered. Real parsed controls cover inline private tests, changed aliases,
ordinary production violations and required production composition wiring.
No oracle, native lifecycle, Deadline policy or repository admission change is
part of this follow-up.

The follow-up's measured source/test census is 3,994 lines, a net increase of
484: 165 implementation lines and 319 Rust/TypeScript control lines. The 899-line
regression file contains 14 cases; all Rust tests total 17, and the strict
TypeScript suite has 8 cases. The larger test share covers the exact peer join,
private inline access, changed aliases and mandatory production wiring without
expanding the supported syntax. One local combined execution passed formatting,
Clippy, all 17 Rust tests, the build, strict TypeScript and all 8 kernel/input
controls. The actual two-root collection remained complete with 45 files,
63 source snapshots, 42 typed target contexts, 95 module observations and
1,626 owned edges; its missing-profile architecture refusal remained explicit.
These local tooling results do not replace the new source's hosted gates.

The [remaining mixed-stack bootstrap plan](mixed-stack-bootstrap-plan.md)
preserves the independently reviewed staged proposal and its current local
Supervisor baseline. It is explicitly not an adopted profile or authorization
for all later increments. The native TEST caller separately adopts Runtime's
qualified resulting-main `f231c4df4950e46bcd716cc65f9e8bf8b65a9fe3`, whose complete
tree equals its former PR source `a2a4fbeee7c8f995a9cf0469308402738df76537`.
Only that immutable reusable-workflow reference changes; current-run native
export inputs, prerequisites, permissions and selection remain unchanged.
The earlier source93 native run's zero-job failure has no proven cause; this
ordinary resulting-main adoption is not a claim to have diagnosed it.
