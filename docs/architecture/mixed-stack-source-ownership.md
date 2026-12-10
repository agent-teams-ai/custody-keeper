# Keeper mixed-stack source ownership

This is the source layout selected by
[ADR 0001](../decisions/0001-mixed-stack-bootstrap.md) for the private native
TEST lane. It describes source configuration. Qualification and admission must
be established by the current exact-source checks and remote owner controls.

## Authorities

| Authority | Responsibility |
| --- | --- |
| `architecture/feature-module-profile.json` | Immutable FMS v1.1 adoption, two SDK modules, two finite native owners, exact historical compatibility deviation |
| `architecture/foundation/source-census.json` | Every maintained source path, its one quality owner, actual gates and frozen closure inputs |
| `architecture/foundation/source-dependencies.yaml` | Ten real dependency boundaries and their public package/builtin permissions |
| `architecture/foundation/source-coverage.yaml` | Coverage v5, full/fast/scope/typed routes and all three native boundary mappings |
| `architecture/foundation/source-topology.json` | Checked public FMS projection plus the broader source-quality census |
| `provenance/oracle-source.json` | Immutable historical oracle authority, all 33 original entries |

The topology's public projection remains a subset of the final topology. No
historical or maintained source is excluded. Role facts remain in the profile
and existing native mapping; the census does not invent another role system.

## Real source and real checks

| Quality owner | Source and tests | Execution |
| --- | --- | --- |
| `native-contract-sdk` | Existing contract SDK source | Original Node24 build/tests, root strict project, typed lint, public FMS kernel |
| `native-client-sdk` | Existing client SDK source and development support export | Same original build/tests, root strict project, typed lint, public FMS kernel |
| `client-qualification` | Ordinary consumer, payload, tests, tools and executable retained EF inputs | Original Node24 strict check, root strict coverage, original signed payload and container qualification |
| `native-client-tests` | The original Channel white-box case in its actual SDK package | Original strict compilation and actual emitted-private-module test, with unchanged assertions and limits |
| `contract-negative-probes` | The exact contract-only negative-import test | Original packed-consumer execution, strict compilation, explicitly declared dynamic negative probes |
| `node-payload-loader` | The original payload bootstrap and its emitted counterpart | Original immutable-image digest guard and native qualification, strict compilation, explicitly declared dynamic loading |
| `native-oracle` | Four original Cargo owners plus additive negotiation source/tests | Locked formatting/Clippy/lib/bin and original Guardian, Supervisor, containment and negotiation suites |
| `native-custody` | Init, host Keeper and all current integration tests | Locked formatting/Clippy, original complete init/container shell and host Keeper cases |
| `rust-facts-tooling` | The third Rust root and its TypeScript projection/tests | Locked formatting/Clippy/build/17 regression tests, strict TypeScript and 18 groups using fresh parser output |
| `repository-quality` | Root TypeScript checks and original Python/shell helpers | Strict project, refusal tests, actual helper syntax/native execution |

The two native FMS owners reuse the complete source/context join for the first
two Cargo roots. The third Cargo root receives source quality and native checks;
it is not passed off as an additional native product owner. Historical
compatibility is evaluated against exact bytes and the finite public-boundary
contract, while its original tests remain mandatory.

## Running the source route

Use a disposable Linux x86-64 environment with the existing Docker fixture
prerequisites. Retain the absolute Node 24.22.3 and executable pnpm 11.25.0 paths
as `KEEPER_CLIENT_NODE` and `KEEPER_CLIENT_PNPM`. The pnpm path must have a real
`pnpm` executable in its directory because the original shell resolves that
command through PATH. Root commands use Node 26.12.1 and pnpm 11.28.10.

Install root and source-facts from the root workspace's exact frozen lock with
scripts disabled, then restore the client from its original frozen lock under
the retained client executables. Do not override its package-manager policy.
The source-facts nested lock is a retained standalone snapshot; the current
workspace closure also binds the root's optional EF peer and must qualify as
that actual closure. No child frozen-install result is inferred from it.
The complete setup is executable in
[Repository Quality](../../.github/workflows/repository-quality.yml).

Set `KEEPER_BOOTSTRAP_EVIDENCE` to a fresh absolute directory outside the checkout
and provision Rust 1.97.1, rustfmt and Clippy. Then run from repository root:

```sh
pnpm run check
```

`check:fast` first runs the real original client strict build/tests, then census,
topology, Foundation scope and standalone Stack typecheck. The full route adds
protected runtime-SDK typed lint, refusal tests, original native checks, current FMS join and
Foundation dependency/installation assertions. `quality:native` alone requires
the current client build receipt; `quality:fms` requires current original native
evidence. Reading either receipt cannot manufacture a full-check result.

After an intentional reviewed source/configuration change, regenerate only the
derived topology and review its exact diff:

```sh
node scripts/check-source-topology.ts --write
```

The census is deliberately edited through review, not automatically expanded.
A new source path therefore fails before it can silently escape its owner.

## Evidence and remaining boundaries

Source reports retain the exact profile, census, configuration, locks and source
hashes used by the commands. The CI artifact retains both successful streams and
original failure facts. Native cleanup results and unresolved debt remain
separate from compilation, FMS classification and repository admission.

The ordinary native workflow also keeps fresh development relocation and the
three real Runtime PostgreSQL fault scenarios. Its Runtime caller is pinned to
merged `ad1e12530f1985b9b0be51bb0b3c063ba16b955b`. That selection changes no
runtime protocol, production native profile or authority contract.

Owner registration, required-check enforcement, exact resulting-main results,
production Linux selection, hostile containment, release compatibility,
capacity/release policy and H1/H2 decisions remain distinct from this source
configuration. Earlier qualification receipts remain immutable historical
evidence and cannot qualify changed source.
