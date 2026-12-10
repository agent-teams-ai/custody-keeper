# Mixed-stack source adoption for the closed TEST lane

Date: 2026-12-10. Status: **accepted bounded engineering configuration; qualification pending**.
This decision records an engineering scope. Passing the complete checks on the
published source and installing the ordinary remote admission controls remain
separate requirements. It does not admit a production native tuple.

## Context

Keeper has real TypeScript SDKs, a TypeScript qualification client, three Rust
Cargo roots, and Python/shell helpers. The original native workflow and the
finite Rust module candidate establish useful bounded evidence but do not
provide a repository-wide quality route. The
[mixed-stack plan](../architecture/mixed-stack-bootstrap-plan.md) requires a
real root toolchain, complete source ownership, native execution, an explicit
historical compatibility decision, and ordinary Central admission.

The retained historical oracle cannot be rewritten to acquire a new directory
layout. Its authority is `provenance/oracle-source.json`, SHA-256
`5f946e9ef56f007e195e77b653b0912d060e5d905a67adf8ba4c0d042824e2d0`.
All 33 entries retain their original bytes, Git blobs, sizes and identities.

## Decision

Use the exact published Engineering Foundation 4.3.1, Feature Module Standard
0.4.14 and Stack Toolchain 0.6.0 cohort. The root is a private development
package with actual source/dependency checks, strict compilation, protected
typed lint of runtime SDK source, finite FMS checks and the complete existing
native test route.

The [adoption profile](../../architecture/feature-module-profile.json) binds
immutable FMS v1.1 and selects four real source owners:

| Owner | Selected source | Meaning |
| --- | --- | --- |
| `native-contract-sdk` | `client-fixture/packages/contract/src` | Private TEST contract SDK, contracts role, its existing public export |
| `native-client-sdk` | `client-fixture/packages/client/src` | Private TEST client SDK, adapters role, its two existing public exports |
| `native-custody` | `init-fixture/src` | Existing finite native role/public-surface mapping, checked in production-context and additional-test views |
| `guardian-negotiation` | The additive negotiated Guardian binary | Existing finite additive owner, separate from retained Guardian source |

The profile's `productionRoots` field classifies non-test source for FMS. It is
not production execution authority. No application module, new public package,
process owner, protocol version or Runtime consuming port is introduced.

SDK features use their actual package directory as the feature container and
`src` as the feature root. The finite Rust input instead supplies literal
`featureRoots` and omits the public kernel's optional `featuresRoots` container
field. Native custody is already a top-level `init-fixture` feature; the public
kernel deliberately rejects `.` as a portable container path. The root native
profile therefore also omits `featuresRoot`, and the adapter asserts that exact
shape together with the existing roots, roles and surfaces. This preserves the
complete native production/test projection without inventing a directory or
moving source.

The Guardian module's `sourceRoot` is the actual `guardian/src` directory used
by the source-quality inventory. It contains both the additive binary and
retained historical implementation. The FMS selection remains the two exact
additive source/test files from the finite mapping; original Guardian files
retain their distinct historical compatibility owner. The profile's production
selection stays the exact additive binary path. Source-policy governed roots
partition real `src`/`tests` and tooling directories without overlap; this avoids
treating a source file or overlapping container as a workspace directory.

### Exact historical compatibility

The four historical owners are `historical-atomic-state-file`,
`historical-boundary-protocol`, `historical-guardian` and
`historical-supervisor`. Their explicit profile deviation retains the original
Cargo package identities and all 33 manifest entries. Existing finite
caller/symbol/mode/public-surface rules still check their cross-owner edges.
This is compatibility with an exact behavioral oracle, not a claim that each
historical file conforms to a newly assigned FMS layer.

The deviation is owned by Keeper maintainers. Any changed manifest entry,
historical byte, public symbol, caller, reference mode or production selection
requires review. Historical source remains in the full quality census and
original Cargo formatting, Clippy and test gates, including all nine original
Supervisor integration cases. No source is placed in `excludedRoots`.

### Complete quality ownership

The [source census](../../architecture/foundation/source-census.json) is the
single adjunct for maintained source not described as one of the four FMS
modules. It includes all three Rust roots, SDKs, consumers, payload, test tools,
retained executable EF fixtures and repository scripts. A new, removed or
renamed maintained path refuses until its real owner and checks are reviewed.
JavaScript extensions and extensionless executable/shebang files participate
in this refusal; they cannot bypass the TypeScript-only development policy.

The quality topology starts with the public FMS topology projector. The local
join preserves every projected member and adds the census's actual package,
source, test and tooling roots. The result binds the exact profile, census,
source policy and coverage bytes. It does not duplicate the FMS role table.
The third Rust root is development tooling with actual Cargo gates, not a
fabricated production FMS module.

### Two actual executable closures

Root and Rust source tooling use Node 26.12.1 and pnpm 11.28.10. The original
client retains Node 24.22.3, pnpm 11.25.0, its workspace, package exports and
locked closure. CI installs the root first, then restores the original nested
client closure. The first full-check leaf runs the original client build and
tests under its retained executables, emitting the real SDK declarations before
root scope/typecheck/lint. Direct and PATH-resolved client commands are checked
in the same directory context used by the existing native shell.

The root compiler checks six actual standalone projects, covering all maintained
TypeScript, including executable retained inputs, consumers, payload and tooling.
Foundation's published typed-lint applicability covers the two runtime SDK
boundaries. Development/test/tooling source retains strict compiler, census and
its actual execution gates; it is not claimed as typed-lint-qualified. No source
root is excluded, and no aliases or synthetic SDK types are introduced.

The root full check places original init evidence under its fresh external
evidence directory through the shell's explicit `KEEPER_INIT_EVIDENCE` input.
The shell validates and creates this canonical destination outside the checkout
before allocating native resources. The original Native workflow keeps its
default `evidence/init` location and existing export bindings. Retained native
evidence includes an original 43 MB Docker executable, which exceeds the
Foundation quality witness's 16 MiB per-input bound. Keeping these outputs in
the owning external evidence directory preserves both that bound and the full
source census. Original streams, source/configuration hashes, cleanup facts and
all native cases remain required and retained.

The original private Channel white-box test now lives in the actual client SDK
package under `packages/client/tests`. Its unchanged stream, timeout and cleanup
assertions still execute against that package's emitted private `dist/channel.js`.
The original client command retains its four compiler invocations and all 15
test cases; only its test glob and strict inclusion gain the package-local test.
The source census records the exact previous and successor hashes of these two
owned test-route metadata files. Installed dependencies, both SDK manifests and
public exports, all locks and executable toolchain pins remain unchanged. The
public FMS SDK graph reports seven production-source files. Strict compilation,
the actual unit test and Foundation's same-package generated-output rule check
the white-box edge; no fabricated dist-to-source edge is fed to the FMS kernel.

The existing Rust source-facts tool is also a real private workspace dependency
of the root. Its three explicit source subpath exports expose the existing
collector, finite candidate check and literal profile. Root scripts consume
those exports without crossing a package through a relative private import.
The current Node26 installer belongs to the root workspace and consumes the
root frozen lock for both root and source-facts packages. The nested tool lock
and policy remain a retained standalone snapshot, not the executed install
authority. The current FMS instance also binds the root's optional EF 4.3.1
peer; it is not described as byte-identical to that standalone closure. Both
root and Source Facts CI record the actual root lock and execute the current
tool tests and collector. The original Node24 client remains a separate frozen
installer restored after the root installation.

Two exact development boundaries declare the public policy's `dynamic` reference
kind: the existing contract-only negative probes and the original Node payload
loader (including its actual emitted bootstrap). The former proves private
exports and an absent implementation remain unavailable. The latter evaluates
only bytes matched to the immutable image payload digest, inside the original
confined child and existing limits. Other client tooling receives no dynamic
loading permission. The original loading code and guards remain unchanged.

### Original native execution and evidence

`quality:native` is a finite owned command. It executes the original oracle
Cargo route, all init/tooling Cargo checks, the 17 Rust source-facts regression
tests and their freshly exported inputs for the existing 18 TypeScript groups,
fresh native source collection, Python/shell checks, signed payload preparation,
borrowed native tooling and the original complete init/container shell. That
shell retains the current nine host Keeper cases and Create/wait paths.

The runner preserves each original command's streams, exit/signal observations,
failure facts and cleanup result. A failed or incompletely owned child refuses
the root check. It does not modify native deadlines, capture bounds, leases,
recovery rules or cleanup. The separately privileged delegated-cgroup case
remains visibly ignored and unqualified. Existing debt records are not closed
by a new successful attempt.

Fresh evidence lives outside the source tree. Completion binds all maintained
source bytes plus root, client, native build and quality configuration inputs.
The final FMS join compares those current inputs, checks SDK graphs through the
public kernel, and reuses the original finite native module join. Its status is
`source-adoption-configured_TEST`; both admission fields remain false. The
underlying `candidate-not-adopted` result remains a scoped regression contract.

## Admission boundary and consequences

The canonical identity caller retains commit
`77a0f46cbfc7688cbabbe12ee819e50ba6f64234`. Repository admission uses the reviewed
Central caller at `376a007d96bef1edb899539eb45955e65513f1c4`. The unconditional
Ubuntu quality job invokes the real root `pnpm run check` directly. Its success
must be observed on the actual published source, together with the retained
native/relocation/Runtime PostgreSQL qualification routes.

Central registration and repository rules require their ordinary owner process.
A source profile, plan, local result or hosted test does not install those rules.
Remote enforcement must be verified without weakening existing owner approval
or branch protection. This decision cannot grant product authority, ordinary
Linux Runtime selection, hostile containment, artifact release, credentials,
capacity/release policy, H1/H2 semantics, or production adoption.

## Refusal cases

The checked route refuses a missing source/owner/gate, changed frozen input,
unresolved SDK import, private cross-owner edge, unmatched native profile,
stale topology, changed configuration during execution, missing original client
build, failed native child, stale native receipt, and unsupported tooling or
cohort. Lint or compilation debt remains a failure until it is actually fixed
or resolved through the applicable owner policy; it is not an excluded root.

### Open qualification refusals at the first bootstrap checkpoint

The complete Foundation check on this configuration reports two source-policy
refusals: `consumer/node-document.test.ts` and `consumer/signed-node.ts` consume
the existing exact `file:` EF archive, while Foundation 4.3.1's workspace
resolver does not admit that external archive transport. The declaration,
archive bytes and literal imports remain intact. This requires the owning
Foundation route; the repository does not hide those edges, add a suppression
or turn the failed full check into a pass.

The SDK lint changes also require a real successor development archive. The
retained Runtime caller still compares the archive with its earlier exact TEST
inputs, so its guard must refuse changed bytes until the Runtime owner binds
the newly produced export. Both successors and fresh joint qualification are
required before this candidate can be described as fully qualified. Earlier
native/relocation/PostgreSQL receipts remain historical and are not reassigned
to this changed source.
