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

The final source/test census is 3,510 formatted lines, including
664 lines of independent regression controls and 94 lines of TypeScript tests.
The small increase over the revised range records public-surface provenance,
explicit cfg selection for associated items and bounded file-read controls.
The same closed two-root scope remains; no general type checker or product
profile was added. A separate ordinary hosted tooling workflow retains the
actual source observations and runs the new tool's own gates. Its scope does
not claim central repository admission or repeat native lifecycle execution.
