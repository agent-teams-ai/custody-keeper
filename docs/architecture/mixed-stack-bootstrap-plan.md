# Keeper: minimal remaining mixed-stack bootstrap

Current engineering continuation: the bounded root source configuration is
recorded in [ADR 0001](../decisions/0001-mixed-stack-bootstrap.md) and the
[source ownership map](mixed-stack-source-ownership.md). That continuation uses
the published 4.3.1 / 0.4.14 / 0.6.0 cohort and preserves the product/remote
admission boundaries below. Its actual checks must qualify on the published
source; no earlier review or run is relabeled as that result.

Historical plan status: **PROPOSED; NOT ADOPTED**. This records a staged engineering plan,
not authorization to implement every row or a production-policy decision.
The original read-only review below is bound to source `93c57ec` and has SHA256
`3d1ea355f3b6a77e8580f3c9fe0b215d2c2b45d1bb2158e3472606b8d3dcd0e3`.
Its descriptions of the v1 projection and then-unqualified Supervisor are
historical baseline findings, not claims about later qualification.

The current bounded continuation addresses only typed production/test context
facts and the exact two-pass projection described below. Its source and gates
must qualify separately; it does not adopt the proposed repository profile.
Production authority, freshness, capacity, Linux product selection and H1/H2
remain outside this plan's implementation authority.

### Subsequent local Supervisor baseline

After the original review, the unchanged Supervisor at source
`93c57ec5048100cc8ccf24214f71771d14e214db`, tree
`bcd202986d7946d01b3e6421e9d313ac7dd03518`, passed one isolated Linux qualification:
formatting, locked offline Clippy with warnings denied, and the original
all-targets tests. The two integration suites executed 5 + 4 = 9 tests; three
unit targets had zero cases. No test was ignored or filtered, source and lock
hashes stayed unchanged, and original process groups were empty at completion.
The original test-log SHA256 is
`5fddb3c0c6ddbe1ccaa23cf98fddc66a467486042147f96222f5a5d17fe4b183`.
The independent receipt SHA256 is
`f5b92b04f7aed925a6459978cdeb21649a38e4765dc1b97d3cbb7fcce42b5f5d`.
This establishes a local synthetic Linux baseline. The actual hosted/full native
route still needs explicit wiring and execution; no exemption, production
qualification or whole-repository admission follows from the local result.

Read-only engineering review. No source, repository settings, tests, or workflows were changed or run for this review.

## Bound inputs and conclusion

- Keeper published source: `93c57ec5048100cc8ccf24214f71771d14e214db`, tree `bcd202986d7946d01b3e6421e9d313ac7dd03518`. The read-only checkout used local sibling `b623a31e4f975bf9c22e5402323459ea30d6af58` with that identical tree.
- Central admission implementation: `12898ac4df702a5716c1d0adbc0931db04454745`.
- Immutable FMS v1.1: `docs/architecture/feature-module-standard/v1.1.md`, SHA256 `cfa088ef7396139554fe5e3bcc839271b23299c6b60c569a3a7f1cd7c9f0bc6c`.
- Existing Rust source proof remains the closed Linux/debug/test observation of two Cargo roots. Its complete source graph is not a full Keeper FMS mapping or repository admission.

The next useful increment is genuine root quality tooling, an explicit mixed source census, and the owned FMS mapping/projection. A wholesale directory migration, new dependency-injection framework, or self-analysis of the Rust tool is unnecessary. A config-only full-green claim is also unjustified: the current projection loses inline-test origin, native wire data shares a file with OS access, and frozen historical code has no accepted production FMS role map.

The implementation must settle the historical compatibility scope explicitly before declaring the profile adopted. This is an architecture/adoption decision. It does not select production native authority, image/profile, capacity policy, or H1/H2.

## Minimal real ownership

The standard permits file-level role roots and smaller technical/SDK/testing features. It does not require literal `features/` directories when there are no sub-features. A module role of `testing` does not make its implementation files test cases: a reusable fixture implementation still needs real source ownership and quality checks.

| Actual source | Real capability and proposed owner | File roles/surface and remaining obligation |
| --- | --- | --- |
| `client-fixture/packages/contract/src/index.ts` | Existing private contract package; one native-control vocabulary capability | `contracts`; exact package `.` export. It contains bounded data/constants/interfaces, not I/O. No business domain or empty application layer is needed. |
| `client-fixture/packages/client/src/{index,channel,correlation,decode,selection}.ts` | Existing private SDK package; one original native-client capability | Native transport/config/identity adapters; contract dependency remains the existing contract package. `index.ts` exposes only the selected factory/types. Existing files can be feature-owned without moving implementation to a new directory. |
| `client-fixture/packages/client/src/development-support.ts` | Same SDK capability, separately exported closed development support | Exact `./development-support` surface; fixture preparation and read-only original observation remain adapters. It must not become a production selection or recovery API. No package split is needed. |
| `init-fixture/src/{main,owner,protocol,clock,control,unix,synthetic}.rs`, `src/keeper/*`, and existing bins/relay | Existing closed native fixture capability, owned by the real Cargo package and selected executable targets | Governed implementation, not a blanket testFiles list. OS/process/Docker/journal implementations are native adapters; wire data needs contracts ownership; existing tiny keeper/relay bin mains are composition. Source/target boundaries and explicit public library surfaces must be retained. |
| `fixture-oracle/crates/atomic-state-file/src/lib.rs` | Frozen historical state-replacement primitive actually used by the journal | Retain provenance and actual dependency edge. It performs filesystem replacement and cannot be called pure domain/contracts code. Its existing Linux qualification is real, but not production durability admission. |
| `fixture-oracle/crates/boundary-protocol/src/lib.rs` | Frozen historical compatibility codec actually used by init | It combines stable wire types, aliases, conversion/validation, framed I/O, and inline tests. A single contracts/composition label is false. Preserve aliases/reexports and exact public symbols; see the scope boundary below. |
| `fixture-oracle/crates/guardian/**` | Historical process-custody evidence capability | Retain exact bytes, original native gates, and Linux-only qualification. Active Linux facts do not qualify inactive Windows branches. |
| `fixture-oracle/crates/supervisor/**` | Explicitly retained, unqualified historical experiment | The current workflow does not run its Clippy/test selection. Source completeness must not be described as runtime qualification. Any exclusion must be exact, provenance-bound, and described as retained/unqualified; do not claim all oracle targets passed. |
| `tools/rust-source-facts/**` | Real third Cargo/TS tooling root | Keep tooling ownership, its own locked fmt/Clippy/test/build and strict TS/kernel tests. Its Rust files still require native quality ownership. It need not join production FMS adoption or analyze itself merely to produce green. |
| `client-fixture/tools/**`, consumer tests, node payload, `scripts/*.py`, `scripts/run-init-container.sh` | Owned qualification, packaging, and fixture tooling | Preserve actual typed projects and native/package gate ownership. Python packaging is not new product behavior. Retained EF tooling fixtures need an exact provenance classification, not a broad exclusion of the SDK or client tree. |

An aggregate view must retain Cargo crate identities. Do not merge all crates into one feature merely because the current `RustFmsProfile` accepts one kernel input, and do not invent a module per file. Per-module kernel inputs plus explicit public cross-module edge checks are the relevant boundary. Those checks must consume the original observed symbol/reexport facts; they must not replace the FMS layer table.

## Small necessary native cut and the larger cuts not yet justified

### Concrete conflict: wire deadline versus OS clock

`init-fixture/src/protocol.rs` defines `Command::StartBefore` using `crate::clock::Deadline`. `clock.rs` contains the serialized four-field `Deadline` together with `clock_gettime`, `/proc` reads, and `Deadline::remaining` calling the clock and namespace reader.

Mapping protocol to contracts and clock to adapters creates a real contracts-to-adapters dependency. Calling all of clock contracts would conceal I/O. The minimal faithful cut is:

1. Put only the unchanged deadline data/serde representation in a small contracts-owned file, for example `init-fixture/src/deadline.rs`.
2. Keep clock observation and remaining-time validation in `clock.rs` as adapter functions; update the few call sites and explicit library reexports.
3. Preserve serialized bytes, accepted ranges, clock domains, deadline ordering, and native custody. Add only rejecting/round-trip coverage needed for this moved boundary.

Estimate: 25–70 new handwritten lines and 20–50 moved/updated lines, plus 40–80 focused test lines. These are planning estimates, not measured deltas. This is TEST implementation work, not a new production port.

### `keeper/mod.rs` and `journal.rs`

Neither file can honestly be mapped wholesale to composition. `Session::request` persists workload intent before queuing original Start; `run` acquires resources, enforces identity and handles cleanup; `Journal` combines persisted record mechanics, file locks, original deadlines, connection cutoff and retained-intent decisions. Mapping them wholesale to application while importing Docker/OS implementations and transport DTOs would also violate the layer rule.

A narrower technical-adapter capability is plausible for this closed disposable fixture: the policy is physical original-attempt custody and technology-specific recovery, not a product business process. The standard permits such technical behavior and does not force a domain/application layer into every fixture. This semantic mapping needs explicit review against the owning native contract; a successful role-table check alone is insufficient.

Therefore a mandatory 1,800-line native rewrite is **not established by this review**. First review the one-capability adapter mapping with exact entry surfaces. If the adoption decision instead classifies a particular retained-intent rule as transport-independent application coordination, extract that rule/model and its narrow dependencies; do not relabel its existing direct I/O. A likely local cut would move 200–400 lines and add 50–120 lines of explicit wiring, but no such cut is authorized by this report. Existing small bin entrypoints already provide an appropriate assembly location. `main.rs` can later become thinner without changing the native contract; that is not a reason to move immutable oracle files.

## Historical compatibility: allowed scope and actual policy boundary

The accepted Keeper instructions explicitly say the files in `provenance/oracle-source.json` are unchanged historical oracle, not the production baseline. FMS adoption explicitly declares production and excluded roots; it also requires declared deviations with scope, rationale, owner and review path. It does **not** require importing a frozen historical fixture into a new product architecture.

The truthful minimum is an explicit historical-compatibility category in the repository adoption decision, bound to the exact provenance manifest entries and hashes. It remains outside the new production FMS module set, while these obligations remain enforced:

- used `atomic-state-file` and `boundary-protocol` source stays in the mixed source census and original Rust graph;
- native quality boundaries and real selected tests still cover those implementations;
- imports retain actual Cargo package, public surface, alias/reexport and final-definition identities;
- a new deep/private import, a new consumer, a changed historical byte, or a file absent from the retained manifest refuses this compatibility treatment;
- new code placed under the old directory is not automatically historical;
- runtime production selection remains refused; no product baseline or cross-platform qualification is inferred;
- retained Supervisor remains explicitly unqualified rather than borrowing Guardian's test results.

This must not be implemented by copying the FMS exclusion list into quality-v5 `excludedRoots`, dropping all oracle edges, calling the implementation contracts, or marking all oracle files `testFiles`. The source-quality and production-FMS scopes are different authorities and need an explicit checked join.

Supervisor has a separate unresolved quality boundary: the mere existence of the quality-v5 `excludedRoots` field does not authorize a provenance-only native exemption. It cannot be assigned Guardian's native gate. Unless the owning policy explicitly supports its exact retained category, full native coverage needs the original Supervisor gates after safe synthetic-process review, or must retain a failing/unqualified result. This report does not select an exemption or authorize native execution.

The historical status itself is already accepted by AGENTS/provenance, rather than inferred from an absent JavaScript manifest; preserving it needs no new product-owner decision. There is **no already accepted Keeper FMS adoption decision implementing the exact source-quality/FMS join**. The next packet must make that scope and its refusal cases concrete for the ordinary owner architecture review required by Central. If the intended requirement is instead strict file-level FMS role conformance for every historical source file with no scoped compatibility treatment, the current immutable `boundary-protocol/lib.rs` cannot satisfy it: physical splitting changes frozen provenance, and symbol/line-level virtual ownership would be a new projection contract. Neither is an implicit part of the current source-facts increment. That is the actual policy boundary; do not silently report full conformance across it.

## Inline tests: preserve real source, add origin to the projection

Current facts retain `test=false`/`test=true` target contexts. Module facts retain `logicalPath`, but edge facts do not retain the inline module's origin. `fms.ts` unions active contexts and projects physical file paths. A file such as `boundary-protocol/src/lib.rs` consequently cannot be both production source and a distinct testFiles entry in the current closed partition.

Do not move frozen inline tests, drop their edges, or call the entire file a test globally. The existing producer already emits false/true test contexts for lib/bin targets and only true for integration-test targets. The minimal next contract separates those actual target contexts, retaining a typed context discriminator and logical source origin. The production pass uses non-test-context edges and the ordinary file/role mapping. A separate test-context pass marks its original physical source paths as test origins and applies the existing FMS own-feature/private and cross-feature test-surface rules. Production code in a shared lib file remains independently checked in the production pass; the second pass grants no exemption to it. Both views remain bound to the same physical source hashes and full census. No new general per-item test classifier, fabricated source file, or handwritten graph is necessary.

This route is supported by the current public kernel: `analyzeFeatureTree` derives ownership from `featureRoots` independently of source/test file membership, while `testEdge` permits own-feature internals and requires a visible public/internal/testing surface across features. The adapter must account for every active context and prevent a production-context edge from appearing only in the test pass. Structural/profile checks from the production pass are never replaced by the secondary test pass.

The selected implementation refines the join for real composition edges. Ordinary production wiring is also observed in a test build; reclassifying that exact duplicate as a test call would falsely reject a composition-only target. Therefore the test kernel receives only additional/changed test-context edges. Every exact duplicate retains a link to the validated production edge from the same manifest/target/source peer. Its fingerprint includes physical and logical origin, line, kind, mode, reference, endpoint, external package and the entire public-surface chain; only the production/test context identity differs. The raw facts remain complete. A changed test alias or a new inline call at another origin cannot be deduplicated this way.

Only the secondary test view omits the `compositionSurface` marker: test edges do not satisfy assembly obligations, and that marker supplies no permission to the kernel's test rule. The raw profile and mandatory production pass keep all wiring obligations. Public/internal/testing surfaces, composition contracts, republications and diagnostics remain intact. Final success requires both production and additional-test passes. Parsed wired/unwired/illegal-inline-call controls qualify this exact distinction.

Required rejecting controls: production-to-test-only item; inline test to another feature's private implementation; unowned inline module; missing test context; a changed alias/reexport boundary; context mismatch. Existing public/deep parsed fixtures remain useful. Exact projection implementation still requires source review; this report is not approval of a new virtual-source schema.

## Root quality and Central delivery sequence

1. **Freeze the adoption packet and census first.** One owned FMS v1.1 profile, architecture document and decision record; explicit SDK/native module identities, exact historical compatibility entries, genuine tooling/test classifications. Bind topology and coverage input bytes. Keep unaccepted mapping status honest.
2. **Create genuine root tooling.** A private root package runs real Foundation/FMS/scope/typed/native gates over maintained source; it is not an empty JS package. Root toolchain and exact published dependencies must match the eventually reviewed Central cohort. Preserve the existing client Node24.22.3/pnpm11.25.0 lock and SDK closure; preserve the tool's Node26.12.1/pnpm11.28.10 lock. Do not flatten these two installers casually. The root runner must delegate under their actual tools and retain original outcomes. Strict source inventory must resolve actual nested manifests/exports; no fabricated package manifests for Cargo roots.
3. **Connect coverage-v5 ownership.** Real TS source/project coverage for contract/client/harness/tool; explicit native boundaries and nativeChecks for the maintained Rust sources in both old roots and the third tool root. Native `.rs` is not automatically exempt because dependencyMode is development. Existing original Cargo/native gates must remain reachable from the full root check/CI route; missing preconditions fail honestly. Existing Python/shell helpers receive their real tooling checks. Do not create a no-op native receipt reader.
4. **Complete the native projection and the small clock cut.** Review inline-test provenance and module/public-surface handling before executing the mapped real graph. Keep unchanged public FMS kernel semantics. A missing or semantically false mapping remains a failure.
5. **Review the actual published mixed-stack binding in Central.** Current `12898ac4` recognizes exact coverage5/root-schema3 cohorts; the relevant EF4.2.2 cohorts pair FMS0.4.3 with Stack0.3.1 or0.5.0. It does not recognize EF4.2.2/FMS0.4.11 as a new repository bootstrap. Bind actual published Rust-capable Foundation/FMS/Stack bytes/versions when available; do not predeclare a release. Any nested-toolchain/native gate adapter must be explicit and tested, not a broad acceptance of arbitrary shell wrappers.
6. **Qualify and install the ordinary admission route.** Exact immutable central caller, identity workflow, real unconditional full-quality/native dependency closure and remote enforcement; original source/run/attempt/tool/lock/coverage/profile identities retained. Then verify resulting-main gates. No source-only/parsed-fixture result substitutes for this.

Orchestrator's EF4.2.2/FMS0.4.11 PASS does not prove this Central route: its root config is schema2 and it has no repository-admission workflow. Its existing ordinary qualification remains valid; it supplies no reason to broaden Central implicitly.

Any native or SDK source refactor can change qualified archive/binary hashes. The already successful Runtime join must then receive a new real creation export and reviewed pin/caller successor before it can qualify the new bytes. Do not relabel the prior native/Runtime receipts as execution of the refactored source. Root tooling/profile-only changes may avoid that binary churn, but their original own gates are still mandatory.

## Bounded estimates and recommendation

| Increment | New handwritten estimate | Validation |
| --- | ---: | --- |
| Root quality/source/adoption configuration and real finite runner wiring | 250–450 | 120–220 rejecting/config-route test lines; real existing strict/native commands |
| Native context/module/public-surface projection | 250–400 | 200–350 parsed Rust/public-kernel control lines |
| Deadline contract cut | 25–70, plus 20–50 moved/updated | 40–80 focused lines and original native/consumer qualification |
| Central exact mixed-stack/native-route binding | 80–160 | 120–220 refusing cohort/route/census tests |
| Owning architecture/decision documentation | 150–250 | Independent scope and exact source review |

Total preliminary estimate: approximately 1,200–2,100 new lines including tests/configuration/docs, plus the small source movement. Product production code remains P=0 for this DEV/TEST bootstrap. A larger application-layer native extraction, new platform support, or an attempt to turn the oracle into production architecture is outside this estimate and needs a separate concrete review.

Recommendation: implement the packet/root census and native context projection first, while the published cohort is being delivered. Resolve the finite historical compatibility decision explicitly, then do only the proved native contract cut. Preserve all old native limits, original tests, SDK outer archive count and private selection. Stop qualification on any missing source, wrong role, unresolved context, invalid public boundary, unmatched native gate, or unreviewed cohort. None of these engineering steps requires choosing production authority, image/profile, capacity, or H1/H2.

## Primary source pointers

- [FMS v1.1 at Central12898](https://github.com/agent-teams-ai/.github/blob/12898ac4df702a5716c1d0adbc0931db04454745/docs/architecture/feature-module-standard/v1.1.md): Adoption contract; universal feature ownership; smaller role-appropriate layouts; layer responsibilities; colocated tests.
- [Central checker at12898](https://github.com/agent-teams-ai/.github/blob/12898ac4df702a5716c1d0adbc0931db04454745/scripts/check-repository-admission.ts): exact modern cohort, adopted profile, topology/compiler/native/full route checks.
- [Keeper owning instructions at93c57ec](https://github.com/agent-teams-ai/custody-keeper/blob/93c57ec5048100cc8ccf24214f71771d14e214db/AGENTS.md) and [oracle provenance](https://github.com/agent-teams-ai/custody-keeper/blob/93c57ec5048100cc8ccf24214f71771d14e214db/provenance/oracle-source.json).
- Keeper current `tools/rust-source-facts/fms.ts`, `src/model.rs`, `init-fixture/src/{clock,protocol}.rs`, `init-fixture/src/keeper/{mod,journal}.rs`, client/contract source, and `.github/workflows/native-fixture.yml` were read directly at the bound tree. No gate was executed during this review.
