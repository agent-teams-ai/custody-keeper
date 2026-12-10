# Finite Rust module join: implementation plan

Status: **engineering plan and combined source reviewed; scoped local candidate
qualification passed; hosted qualification pending**.
Root approved the original plan digest `c5af5a70d0a5b89a5395398dc75b7ef4a5094d93b03b2e20ce5b3f86096b9087`
before implementation. The executed checkpoint below remains separate from
an adopted repository profile, a historical-source exemption, or production
admission. Keeper PR #1 stays Draft.

## Combined source checkpoint

The original finite candidate tree
`2f3e00636f7674664b2fd169674d2d28181e8f17` was recovered from its retained exact
patch and qualification evidence. Its nine-file algorithm, caller-bound rules
and dependency pins were then combined without overlap with the separately
reviewed [cold passive observer](../qualification/cold-create-measurement.md)
on baseline `9d3fba7390fc390d158372e57a8d15d47faa5946`.

The complete pre-documentation tree
`eb73cdaf2fce4ba29a7fd8bb9ab58e61e8b03ff1` received independent technical source
review. Local qualification used that actual 153-file indexed tree, Node
26.12.1, pnpm 11.28.10, TypeScript 7.0.2, Rust 1.97.1 and the unchanged public
FMS 0.4.11. Frozen install, the locked offline producer build, strict TypeScript,
all 18 TypeScript test groups, fresh actual source collection, the concrete
finite command and the changed workflow's Actionlint check passed. All stage
input manifests matched the initial source census; source remained unchanged,
original process groups were empty and no cleanup signals were required.

Fresh observations contain 46 Rust files, 64 snapshots, 42 typed contexts,
97 module observations, 1,641 owned edges, 5,440 external references and zero
diagnostics. Their complete partition is 49 declarations, 593 production edges,
593 exact production/test links and 406 additional-test edges. Six inactive
module observations remain explicit. The one new semantic owned edge relative
to `9d` is the type-only `Fixture` reference from `create_ack.rs` to its owning
`native_keeper.rs` test module. All 198 cross-owner raw edges are unchanged:
the same 12 groups, 90 literal caller-bound tuples and seven directions.

Both public kernel views passed for native custody and additive Guardian;
all 33 historical entries, including 15 Rust files, were verified. The fresh
producer output SHA-256 is
`9883487538bafa00f4c59ec83d167dc7f3cbb140728b55e13a9a37f22be8edcb`;
the concrete finite result SHA-256 is
`d3f154a9821652e15c799713f3e7d447b16ab3fdfb12864a3f04b0320f18d311`.
The original `missing-owned-rust-fms-profile` refusal remains beside the
successful candidate. Neither local source qualification nor this factual
documentation update executes native socket/Docker tests, adopts a profile,
repairs an earlier Create failure or closes cleanup debt. The final published
commit still requires its ordinary same-source hosted workflows.

## Original source and retained evidence

- Original preparation checkout: `/var/tmp/keeper-finite-fms-join-20261210`, branch
  `feat/keeper-finite-module-join-20261210`.
- Published baseline: `b201bdb5d493ed25263f7fbc899be276810bdc96`, tree
  `af54ab36f9e53746e5b0c3b5fa948da9875607d3`. The isolated checkout was advanced
  normally from `d8897298c461317a59b51c5df1d20a0a32461f44` after the reviewed
  Deadline change was published. No native, SDK, oracle or dependency source
  is changed by this candidate; the source-facts workflow gains only its check.
- The original post-cut report is `observed/producer.stdout` in the retained
  `deadline-cut/local-attempt-01.zip`. SHA-256:
  `325f9b447ed5854a78af07f8b9cbe3ea72d20061eb19ec9cc5e6920b4510458a`.
  Its 64 source snapshots match the published source. It contains 46 Rust files,
  42 typed contexts, 97 module observations, 1,640 owned edges, 5,393 external
  references and zero diagnostics. The existing partition is 49 module
  declarations, 593 production edges, 593 exact production/test links and 405
  additional test edges. Six inactive module observations are retained; no whole
  file is inactive in this particular report.
- Reuse `keeper-rust-source-facts-v2`, `syn@3.0.3`, and
  `linux-x86_64-debug-all-targets-v1`. The current public dependency remains
  `@agent-teams/feature-module-standard@0.4.11`; its unchanged v1.1 digest is
  `sha256:cfa088ef7396139554fe5e3bcc839271b23299c6b60c569a3a7f1cd7c9f0bc6c`.
- Governing boundaries remain `AGENTS.md`, `NATIVE-CONTRACT.md`, the existing
  `docs/architecture/mixed-stack-bootstrap-plan.md`, and the proposed adoption
  packet bound to Central `12898ac4df702a5716c1d0adbc0931db04454745`. That packet
  is a proposal, not an accepted production or repository profile.

## Concrete outcome

Add a Keeper-owned, finite candidate check over the **already observed** two-root
Rust graph. It will first prove complete ownership and boundary accounting, then
call the unchanged public FMS kernel for two truthfully mapped modules. Four
historical owners receive an explicit immutable compatibility result; they do
not receive a fabricated FMS-conformance result.

The existing `checkRustArchitecture(observed)` call without a profile and the
collector's `missing-owned-rust-fms-profile` result stay unchanged. The new output
is separate and always states `repositoryAdmission: false`,
`productionAdmission: false`, and `profileStatus: 'candidate-not-adopted'`.
Candidate success means only that this stated finite check passed. It does not
qualify the third Rust tooling root, TypeScript SDK, other maintained tooling,
Foundation coverage, remote enforcement, native release, or product policies.

## Exact file ownership

Every one of the 46 files must appear exactly once. Ownership is a finite list,
not a directory exclusion or an inference from a Cargo package name.

| Owner | Exact scope | Treatment |
| --- | --- | --- |
| `native-custody` | 20 source and 9 test files in `init-fixture` | Public FMS production pass and additional-test pass |
| `guardian-negotiation` | `fixture-oracle/crates/guardian/src/bin/negotiated-guardian-fixture.rs` and `fixture-oracle/crates/guardian/tests/negotiated_fixture.rs` | Separate checked executable/test capability in the existing Guardian Cargo package |
| `historical-atomic-state-file` | One Rust file in the pinned historical manifest | Immutable compatibility identity, real native coverage remains required |
| `historical-boundary-protocol` | Two pinned Rust files | Same; no invented pure-contract role for its mixed `lib.rs` |
| `historical-guardian` | Seven pinned Rust files, excluding the two additive files above | Same |
| `historical-supervisor` | Five pinned Rust files | Same; existing native13 gate is independent evidence |

For `native-custody`, the candidate feature root is the real `init-fixture`
directory so both source and sibling test paths have a real feature owner.
Exact file roles are `contracts` for `src/deadline.rs` and `src/protocol.rs`,
`composition` for `src/lib.rs`, `src/bin/custody-keeper-fixture.rs` and
`src/bin/custody-daemon-relay-fixture.rs`, and `adapters` for the other 15 source
files. The nine actual test files remain test files. This uses the accepted
semantic review of `keeper/mod.rs` and `keeper/journal.rs` as physical custody
adapters; it does not turn lifecycle mechanics into product policy. Public crate
building-block surfaces are explicit actual paths, not a whole-directory grant.

The additive Guardian source is `adapters`; its integration file is a test.
The feature root is the real `fixture-oracle/crates/guardian`, but only the two
explicit files belong to this module's kernel input. Historical siblings are
accounted for before that projection. No pseudo paths or source relocation are
needed. A source file active in a production context cannot be hidden in tests.

## APIs and implementation boundaries

1. **Reuse the existing validator in `fms.ts`.** Give its current private
   `sourceFacts` result an exported typed view, tentatively
   `ValidatedRustSourceFacts`, and export `validateRustSourceFacts(unknown)`.
   Retain the current validation and add typed retention of already validated
   raw edges, module observations, snapshots and external references. This is
   one validator, not another Rust parser or a parallel validator. Keep each
   original edge index and semantic identity.
2. Extract the existing production/test kernel invocation into one shared
   helper, tentatively `checkMappedRustModule(facts, mapping)`. Its selection
   checks require exact local files, active production ownership, and the
   existing exact typed-peer partition. Existing `checkRustArchitecture`
   behavior remains unchanged. The secondary test view still removes **only**
   `compositionSurface`; raw production mapping and both required outcomes
   remain intact. No diagnostics are filtered.
3. Add `module-join.ts` with a pure
   `checkRustModuleCandidate(observed, candidate): ModuleCandidateResult`.
   It calls the shared validator itself. The small local candidate type has
   exact module file sets, truthful FMS mappings, and finite cross-owner rules;
   it has no plugin, discovery, wildcard exclusion or syntax-extension API.
   Tests may supply parsed fixture modules. The concrete Keeper entrypoint never
   lets callers replace the historical identity anchor.
4. Add `keeper-module-profile.ts` for the reviewed concrete six-owner map and
   literal public-boundary rules. Add `keeper-module-candidate.ts` for bounded
   evidence loading, fixed historical verification, package/context identity
   joins and the command entrypoint. Reuse `regularBytes`/`sha256` from
   `collect.ts`; launch no process and do not repeat Cargo metadata or Rust
   observation. No new dependency, lockfile or Rust source change is needed.

The added local types are deliberately closed:

| Type | Fields and invariant |
| --- | --- |
| `ValidatedRustSourceFacts` | Existing files/imports/coverage plus typed `rawEdges`, `modules`, `snapshots`, `externalReferences`; constructed only by the existing validator |
| `ModuleSpec` | `id`, exact `files`, and either `mode: 'kernel'` with an explicit `RustFmsProfile`, or `mode: 'historical-compatibility'`; no inferred mode |
| `BoundaryRule` | Exact `fromOwner`, single `from` caller, `toOwner`, `to`, `definition`, literal `{kind, mode, reference}` forms; current cross-owner rules require empty `via`, `reexport: false`, `externalPackage: null` |
| `EdgeDisposition` | Original `index`, context/phase, owner identity and one closed route; the production-link route additionally requires its original `productionEdge` index |
| `ModuleCandidateResult` | Refusal with detail, or checked candidate with all ownership/disposition rows, compatibility result and both kernel reports for each checked module; always the three non-admission fields above |

The concrete Keeper entrypoint verifies historical bytes before invoking the
pure join and exposes no configurable historical identity or exemption input.
Fixture controls of the pure join use checked modules, not invented historical
proof. A historical module result is emitted only together with the concrete
33-entry proof in the Keeper result.

### Immutable historical and package proof

The concrete entrypoint must read and hash `provenance/oracle-source.json`
against the fixed SHA-256
`5f946e9ef56f007e195e77b653b0912d060e5d905a67adf8ba4c0d042824e2d0`.
Require its original source commit
`1490d08913e9be09e9fd161e033d705c8fd0652c`, exact schema and 33 unique entries,
including exactly 15 Rust files. Reuse that existing finite manifest rather than
copying another 33-file allowlist. For every entry verify contained regular bytes,
length, SHA-256 and Git blob hash. This includes the license, lock, toolchain,
four package manifests, protocol fixtures and historical README, not just Rust.
Extra newly claimed historical paths, symlinks, missing files or any changed
bytes refuse the candidate. New siblings never inherit historical status.

Read the original collector's bounded `observations.json`, `launch.json` and
`source-result.json` together with `producer.stdout`; bind their original digest
fields and source/compiler observations. Rehash **all 64** current source
snapshots. Join the original, hashed Cargo JSON to every typed context using its
manifest path, target source, target name and kind. Relocate recorded absolute
Cargo paths through the original launch root only for identity comparison;
never follow them as filesystem inputs. Require exact package identities:
`atomic-state-file`, `boundary-protocol`, `execution-guardian`, and
`boundary-supervisor` at `0.0.0-spike`, and `custody-init-fixture@0.0.0-fixture`.
Pin the current native Cargo manifest/lock alongside the historical lock and
toolchain identity for this finite candidate. Rust identity remains 1.97.1 on
the declared Linux host. No fresh metadata subprocess or TOML/regex parser is
introduced. The original observation receipts remain the provenance of those
Cargo facts; hashing alone is not a fresh Cargo execution.

Current exact SHA-256 pins for the candidate are:

- `init-fixture/Cargo.toml`: `7a476c63d0349857343e116a13f0d08893c4184bb9759e10aed590823126e93e`.
- `init-fixture/Cargo.lock`: `ed38d42cf6a2f7c270c2bdd15c9930613cd2b3ae225848dd938fde3e64adf3f9`.
- `fixture-oracle/Cargo.lock`: `4454d8a95dc70aa37b8d9567b58aa2ab388e47efeea9397aeed734022fee9af7`.
- `fixture-oracle/rust-toolchain.toml`: `8e390d6a0838315f972690f46ef8bae8b7ecc9ee6c1ed70140ef852869c2482e`.

### Complete join before kernel projection

- Require exact, disjoint union of all six owner file sets with the validated
  source census. Every source snapshot and inactive observation remains visible.
- Join each typed target context to its exact manifest and source owner. Every
  active or inactive module observation must belong to that context's owner;
  an unexpected cross-owner `#[path]` inclusion refuses. Shared Cargo package
  identity must not merge the additive Guardian owner with historical Guardian.
- Require ownership of every edge's `from`, surface `to`, terminal `definition`
  and every `via.path`. Module declarations remain topology and must not cross
  owners. They are never fabricated as value imports.
- Preserve the original production/additional-test/exact-peer link partition.
  Each raw index gets exactly one accounting row: topology, checked-module
  internal edge, approved cross-owner boundary, historical internal compatibility
  edge, or an exact test-to-production link. Links retain their production row;
  a linked production failure cannot become a test success. Keep raw context,
  logical origin and all reference/surface/definition evidence.
- Cross-owner edges are checked **before** they are omitted from a per-module
  kernel input. No unowned or unreviewed target can disappear through the public
  kernel's out-of-module behavior. Only internal imports reach each module's
  unchanged public kernel; external references stay separately enumerated.
- A historical internal row records immutable identity and compatibility only.
  It is not a kernel PASS or permission to omit its ordinary native gates.

### Finite cross-owner directions

The post-cut graph retains these seven observed directions. The counts below
are review aids, not hardcoded substitutes for full edge validation.

| From | To | Original raw edges | Public boundary |
| --- | --- | ---: | --- |
| Native custody | Historical atomic-state-file | 4 | `replace_file_atomically`, only the journal caller |
| Native custody | Historical boundary-protocol | 10 | Five actual fully qualified protocol references in main/protocol |
| Additive Guardian | Historical Guardian | 24 | Actual Guardian/DispatchOutcome/GuardianResult/GuardianErrorCode API |
| Additive Guardian | Historical boundary-protocol | 66 | Actual negotiation, framing and DTO API |
| Historical Guardian | Historical atomic-state-file | 4 | Original atomic replacement API |
| Historical Guardian | Historical boundary-protocol | 82 | Original protocol API |
| Historical Supervisor | Historical atomic-state-file | 8 | Original atomic replacement API |

Thus 198 cross-owner edges include the 24 same-Cargo-package edges that a mere
package dependency join would miss. The two additive Guardian files account for
90 incoming-to-history edges in total. An unused declared Supervisor dependency
on boundary-protocol stays a declared dependency, not a fabricated source edge.

Rules will be literal reviewed caller paths, owner pairs, target/definition
paths, reference spellings, kind and mode. The present corpus has no cross-owner
`via` chain, re-export, or non-null `externalPackage`; those unsupported boundary
forms refuse. No prefix or wildcard symbol matching is needed. The current
corpus has 90 distinct caller-bound tuples in 12 caller/target groups across
these seven directions. The initial 76 count had omitted the caller dimension;
source review rejected that Cartesian grouping. Each rule now has exactly one
caller: `protocol.rs` receives only `MAX_FRAME_BYTES`, while `main.rs` receives
its four codec/negotiation references. Shared literal atomic API forms may be
reused only with separately fixed callers. Verify
the named public definitions against the pinned historical source during source
review. Never generate an allowlist from the candidate report at check time.
New/private symbols, reversed directions, new callers or changed surfaces need
an explicit reviewed source/profile change. This is finite source-bound
compatibility, not general Rust export visibility or type checking.

## Meaningful controls and actual execution

All positive graph controls use the existing real parsed Rust bundles from
`KEEPER_RUST_FACTS_TEST_EXPORT_DIR`; no handwritten positive edge graph, new AST
fixture framework or new Rust regression case is required.

| Control | Required distinction |
| --- | --- |
| Parsed public baseline versus parsed deep import | Explicit public boundary passes; a private target refuses before kernel filtering |
| Omitted/duplicate file or wrong same-package owner | Exact census or typed context join refuses; additive Guardian cannot inherit historical scope |
| Changed rule direction, caller, symbol, mode or surface | Actual parsed edge is not silently permitted by a package-level allow rule |
| Existing inline-own/foreign/changed-alias bundles | Production links remain exact; additional test edges retain their independent boundary/kernel outcome |
| Existing wired/unwired/illegal-test-wiring bundles | Public production wiring and additional-test rules both remain required |
| Malformed context/unknown endpoint or via owner | Shared closed validation or ownership join refuses; no unchecked target reaches projection |
| Real 33-entry historical proof, then one-byte/missing/symlink/extra-claim mutations | All inputs and exact anchor matter; metadata/license/lock/toolchain changes cannot hide behind unchanged Rust |
| Original post-cut source report and current bytes | Actual 46-file candidate result plus every raw-index accounting row; never substitute fixture success |

Added test surface: eight parsed-source TypeScript groups and two historical
input groups, plus one actual-source integration invocation. The extra parsed
control proves that a second active caller in the same owner cannot borrow a
first caller's permission. Mutations of
profile/input bytes are refusal tests, not invented positive source facts.

After plan and source review, use the existing strict TypeScript check and
retained parsed bundles. First evaluate the actual post-cut observation against
the unchanged current source, without recompiling Rust. Retain any real kernel
diagnostic; do not relabel a file to make it disappear. Source changes require
new source review. A single normal hosted successor then performs the already
existing Rust/source collection and appends the candidate check to that same
job. Do not repeat local native/SDK/Docker campaigns or dispatch an unchanged run.

Proposed command:

```sh
node tools/rust-source-facts/keeper-module-candidate.ts \
  --root /absolute/checkout \
  --observed /absolute/evidence/observed \
  --output /absolute/evidence/module-candidate.json
```

All inputs are bounded regular files; output must be a fresh file outside the
checkout. Return nonzero for a refusal or failed candidate. The output contains
the source/report/profile hashes, 33-file proof, package/context join, six-owner
census, complete raw-index disposition, unchanged coverage links, actual public
kernel reports, and the explicit admission limitations. Keep the collector's
original no-profile result alongside it.

## Files, size and stop conditions

| File | Estimated added/changed nonblank source or test lines |
| --- | ---: |
| `tools/rust-source-facts/fms.ts` shared typed view/helper | 45–70 |
| New `tools/rust-source-facts/module-join.ts` | 140–190 |
| New `tools/rust-source-facts/keeper-module-profile.ts` | 100–140, mostly finite data |
| New `tools/rust-source-facts/keeper-module-candidate.ts` | 150–200 |
| New `tools/rust-source-facts/tests/module-join.test.ts` | 140–180 |
| New `tools/rust-source-facts/tests/historical-inputs.test.ts` | 60–90 |
| Existing source-facts workflow, one candidate command | 6–10 |
| Owning README/implementation documentation, excluding this plan | 45–65 |

Original estimated total: 686–945 source/test/data/documentation lines, excluding
this planning document. Complexity **6/10**; expected reliability **8/10** with the
closed refusals and parsed controls; confidence **8/10** that no new parser,
kernel, package or native behavior is needed. These were pre-implementation
engineering estimates; the actual scoped kernel result is recorded above.

Reassess before exceeding 950 added lines materially, introducing Rust syntax
support, changing a public standard/schema/dependency, or discovering a genuine
semantic role conflict. Do not solve a refusal with a blanket historical
exclusion, fake role, empty graph or ignored diagnostic. Any later whole-repo
bootstrap must still account for the third Rust root, real SDK source, scripts,
native quality routes and governance/production decisions in their owning
increments. H1/H2, native custody budgets and the unresolved original Create
debts are unchanged by this plan.
