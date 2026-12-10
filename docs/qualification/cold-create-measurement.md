# Cold Create phase measurement — native TEST candidate

Status at source preparation: candidate; no native qualification is claimed.
Executed checks are retained separately on the owning pull request.
This is a new increment from published `b201bdb5d493ed25263f7fbc899be276810bdc96`
(tree `af54ab36f9e53746e5b0c3b5fa948da9875607d3`). It does not reconstruct or
inherit approval from an unavailable local candidate.

## Purpose and scope

Six retained direct cold Create failures exhausted the existing 3000 ms capture
budget without establishing the daemon phase. Their unknown outcomes and cleanup
debts remain open. A separate fresh worker may measure one existing paired-pass
through the private relay after a current original direct `t08`
`original_cli_deadline` failure is authenticated and its report digest recomputed.
This changes TEST/harness code only: P=0. The frozen T/CI delta is
+512/−17 across eight source/workflow paths, with Markdown counted separately.
The initial 230–380-line estimate was exceeded mainly by the private 182-line
artifact/source/ZIP and census orchestration, which reuses the unchanged bundle
reader and bounded command owner rather than introducing another runner.

The current source/run/attempt and both provider artifact identities are checked
before native effects. The unchanged nine-member exporter/extractor verifies all
eight payloads, source tree, fixed host ABI and exact image. The image is loaded
once; the exported keeper is hashed against that manifest before acquisition.
Newly built relay/controller/test executables do not replace the exported keeper.

## Concrete changes and interpretation

The private relay adds exactly seven nullable CLOCK_MONOTONIC observations:
connection accepted, request complete, forward started/returned, response complete,
and delivery started/returned. An accept time is attached only to the connection
that supplied the selected Create; an empty preconnect or ping is not a Create.
Marks stay in memory and enter the existing bounded report after cleanup. Clock
failure or an absent mark is unknown. Existing operation/cleanup errors precede
diagnostic-write errors; otherwise a failed diagnostic write still fails work.

The closed `cold-node-pass-v1` selector invokes exactly the existing
`create_ack::c02_lost_and_late_original_create_ack_reconcile_without_replay`
test with its paired-pass only. Ordinary INIT create/start/attach remains allowed;
workload Start/Write and launches remain zero and accepted deadline remains null.
The ordinary nine-function campaign and all four default c02 subcases are unchanged.

The ordinary `Events::open` creates a positive fence container. The cold selector
therefore passes no event oracle to paired-pass: no warming Create is allowed.
Its record has `actual_docker_events: null` and `eventHistoryQualified: false`.
The default Some-oracle path retains the original fence and every event assertion.
All process, wire, artifact, original release and zero-workload assertions remain.
The original identity-reader comparisons receive actual curl executable SHA and
bounded `curl -q --version` observations; no new Docker Create precedes the sample.

Only after a cold Prepared panic, attempt the existing relay finish and then
unconditionally resume the original panic. Its sequential waits are at most
8 seconds for the child, 1 second for pidfd exit and 1 second for the report.
Nested diagnostic failure cannot replace the operation error. No success-only
settlement receipt is synthesized; missing observations remain unknown. The
default path and Drop/cleanup limits remain unchanged.

This is a different relay topology and a new worker. Clock calls and the existing
request/response captures have an observer effect. Phase intervals cannot be
reported as pure daemon time or as the cause of any earlier direct failure.
Diagnostic success never makes the original Native gate successful.

## Qualification and stop conditions

Extend the existing eight relay controls and thirteen original reports for phase
order, partial/missing phases and original-error precedence. Preserve their census.
The normal strict TypeScript 7.0.2 project covers the private eligibility reader;
its existing rejection fixture covers changed report identity and missing inputs.
Use the existing Rust formatting, Clippy, binary tests and full native workflow.
The separate sample must report one actually executed exact c02 test, paired-pass
only. Ineligible evidence records NOT EXECUTED and issues no native effect.

No Create/hello/cleanup deadline, SDK option, protocol, fixed export member,
Runtime port, production authority, bootstrap profile or required gate changes.
The original direct t08 remains first and its result is retained independently.
Preparation used the published source while the previous executor was unavailable.
The initial source check found formatting changes, applied with the exact retained
Rust formatter. This plan records source scope, not an executed qualification.
