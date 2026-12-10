# Native custody preparation

Read [README.md](README.md), [NATIVE-CONTRACT.md](NATIVE-CONTRACT.md), the linked
accepted Agent Runtime native coordination contract, and the
[organization Engineering Quality Standard](https://github.com/agent-teams-ai/.github/blob/main/docs/engineering-quality-standard.md)
before changing this candidate, including the
[live-update-first rule and maintained executable examples](https://github.com/agent-teams-ai/.github/blob/main/docs/engineering-quality-standard.md#live-update-first-start-here).
Check current source, contracts and qualification before using an example.
Preserve the native ownership, preparation and qualification boundaries; do not
infer source publication or product adoption.

The retained policy read during preparation is
identified in `provenance/preparation.json`; current guidance does not silently
change an accepted Runtime contract or make a fixture production-qualified.

Follow the exact [new repository bootstrap](https://github.com/agent-teams-ai/.github/blob/main/docs/repository-admission.md#new-repository-bootstrap)
route for this intended owned production repository. The current
[mixed-stack source decision](docs/decisions/0001-mixed-stack-bootstrap.md) and
[ownership map](docs/architecture/mixed-stack-source-ownership.md) configure the
real root Foundation 4.3.1 / FMS 0.4.14 / Stack 0.6.0 route. They cover two SDK
modules, two finite native TEST owners, all three Cargo roots and the exact
historical compatibility scope. Run the unconditional full `pnpm run check`
under the declared dual toolchains; native preconditions and failed checks must
remain failures. Source configuration is not published-source qualification,
installed remote enforcement or production admission. Complete Central
registration and owner remote controls through the ordinary admission process.

This candidate belongs to the separate native lane. Do not implement native
custody, Docker wrappers, native journals or client transport in Runtime or LMU.
Keep one physical owner and preserve the consumer's existing seven ports.

`fixture-oracle/` is historical source, not a production baseline. Files listed in
`provenance/oracle-source.json` are retained unchanged. New fixture code is clearly
identified separately. Keep license, original attribution, exact Cargo lock and
toolchain. A deliberate oracle change requires updating its provenance and
reviewing the changed behavior; never relabel old source as unchanged.

Use disposable process roots and synthetic children. No live provider command,
credential, user workspace, privileged host-wide process operation or production
Docker action belongs in these fixture tests. The focused commands and current
hosted gate are in README. Test output, compilation, negotiated protocol, native
containment, qualified release and consumer adoption are distinct claims.

The current slice contains Rust and private TypeScript SDK/consumer/tooling
source. Every maintained source belongs to the explicit quality census; a new,
removed or renamed path requires review. JavaScript-runtime source must be
TypeScript with an effective strict check using TypeScript 7.0.2 or newer,
including embedded compiler/parser implementations. Preserve the original
client Node 24.22.3 / pnpm 11.25.0 closure and root/source-facts Node 26.12.1 /
pnpm 11.28.10 closure. No source exclusion or no-op gate supplies qualification.

`scripts/export-offline-tooling.py` is a Python standard-library CI packaging
helper. It exports the actual selected Rust compiler closure and locked crate
sources to a bounded job-owned archive; it implements no product behavior. Never
copy a home directory, registry authentication, rustup state or cache into that
archive. Original source gates run against the unchanged checkout, and archive
creation never supplies a native test or qualification result.
