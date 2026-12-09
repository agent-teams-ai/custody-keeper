# Native client development qualification

This is a private TEST consumer of the existing native keeper, init and Docker
fixture. It does not activate a Runtime profile, freeze a production protocol,
publish a package, or complete Rust repository admission.

The native owner keeps one implementation of Docker, journal and process custody.
The client owns only the original keeper bootstrap handle and bounded control
transport. It imports no Runtime, provider, GM, PostgreSQL or product models.
The contract-only package has no dependencies; both packages expose compiled ESM
and declarations. Their installed public roots, not workspace aliases, are used
by the native consumer campaign.

## Selected increment and reviews

The preceding source is `d39225e22fff4f1acda48bfbe0d342083b408890`.
The accepted native ownership and seven-part consumer seam remain in
[NATIVE-CONTRACT](../NATIVE-CONTRACT.md). This development increment adds:

1. A bounded version/attempt/purpose/profile handshake before any attempt journal,
   Docker probe, Create or recovery effect. Every subsequent frame retains the
   selected connection version. The native owner compares the configuration
   digest with the same bounded bytes it actually parsed before acknowledging.
   The only supported selection is development.
2. One original native clock observation and immutable workload deadline. The JS
   wall/monotonic clock is never substituted for native CLOCK_MONOTONIC. A late
   dispatch is refused rather than granted a refreshed budget.
3. Bounded client frames, pending events, writes and diagnostics, with explicit
   uncertainty on lost acknowledgements and incomplete delivery. No automatic
   retry, new attempt, replay of an unknown suffix or synthetic release receipt.
4. Real packed TS → keeper → init → Docker qualification with actual original
   native observations, cleanup facts and exact artifact/source identities.

Root critical review required pre-acquisition refusal, immutable clock/identity,
finite transport queues, separate native release axes and rejection of fixture
selection for production. Independent Runtime review identified the lost-ACK
case: a fully written native ACK can be lost before the client reads it. The
client must retain unknown custody under the same attempt, even before `ready`.
Native refusal before acquisition and a client-side timeout are distinct facts.
Both reviews preceded implementation; neither accepts a production contract.

The implementation review also required immutable snapshots of caller-supplied
artifact paths, bounded nonblocking reads of regular files, current-attempt
deadline/observation correlation and a finite local write wait. A write timeout
closes only the original controller channel and retains unknown native outcome.
These controls do not turn a preflight binary digest into authenticated release
provenance or protect a job-owned executable path from a hostile filesystem
administrator. Production artifact/authentication and executable acquisition
remain outside this cooperative, disposable Linux profile.

Estimated incremental code is 0 production, 700–1,200 TS TEST and 250–450 Rust
TEST lines, excluding configuration and generated output. Reliability 8/10,
fitness confidence 9/10 and complexity 5/10 apply only to this closed TEST scope;
the 1.5–3 engineer-day estimate is a planning judgment, not a measured result.

## Commands and evidence

Use Node 24.22.3, pnpm 11.25.0 and strict TypeScript 7.0.2.

```sh
pnpm --dir client-fixture install --frozen-lockfile --ignore-scripts --engine-strict --strict-peer-dependencies
pnpm --dir client-fixture check
```

`scripts/run-init-container.sh` supplies the actual built keeper/init, selected
Docker/curl/endpoint/image and owned evidence root, then runs
`pnpm --dir client-fixture qualify`. The original Rust campaign remains required.
The client campaign records separate local-process close facts and native
report/recovery facts. An exit code, EOF or exact container removal alone never
erases original wait/init/effect uncertainty.

The closed Node document continuation in [NATIVE-CONTRACT](../NATIVE-CONTRACT.md#closed-node-document-test-continuation)
adds three packed-consumer cases to the existing seven. A separate immutable
Node image carries only the expected payload digest; actual strict-TS-compiled
bytes arrive through the original native input channel. The existing owner
starts fixed Node/bootstrap paths after applying the same no-network and resource
profile. The cases require a useful host-mediated read, changed-byte refusal
before evaluation, current receiver refusals and original native cleanup. The
recorded Node/base/bootstrap/payload tuple and native reports are required;
package-only preparation does not execute or qualify these cases.

## Shared development support

The private `@custody-fixture/client/development-support` subpath supplies
`prepareDevelopmentFixture`, `awaitOriginalDevelopmentClose` and
`observeOriginalDevelopmentFixture`. Call preparation with explicit
`selection: 'development-fixture'`, the selected artifact and an existing private
evidence parent; pass its `options` to the existing `openFixtureClient`. Preserve
that original controller, Prepared and dispatch permit. The consumer decides
when to stop its original controller, then observes the original close/report.
If Prepared failed, the close-only helper still joins the retained local handle
without inventing a native resource receipt.

The observer uses a fixed 15-second wait and a no-follow, strict UTF-8 report read
bounded to 64 KiB. Its `keeper-development-observation-v1` result correlates the
original identities and deadline, separates `finalInit` from `latestInit`, and
preserves false/null and unknown effects. It never stops, dispatches, recovers or
cleans a resource. Runtime uses the typed fields and retains `report` as opaque
owner evidence. Recovery, rescue, environment and the native consumer's private
Docker oracle stay with that consumer. This subpath adds no runtime dependency,
production profile, protocol version or outer export member.

The signed-byte continuation installs the exact qualified EF archive and uses
only its public `verify()`/`copyContent()` API before keeper acquisition. Its
unchanged producer signing fixtures, license, archive and source census are
retained under `fixtures/ef/d1a711d8772c2c7498c1710d7837552ef3fc0975`.
The same three Node cases receive the captured executable copy; an additional
altered-signature case independently checks that no native attempt namespace
was allocated. The producer's inert labels asset is not transferred to Node.
Eleven consumer tests therefore retain ten original keeper attempts. The borrowed
registry's original owner closes before qualification temporary files are removed.

The production consumer contract, authenticated transport and reconnect,
released artifact tuple, native FMS/bootstrap, accepted Linux limits/receipts,
Runtime mapping and LMU verified-worker/receiver integration remain separate
work at their existing owners. This private fixture cannot be selected as a
production fallback.
