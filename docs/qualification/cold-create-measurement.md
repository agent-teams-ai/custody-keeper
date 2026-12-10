# Cold Create phase measurement — native TEST candidate

This document retains the measurement increments through `8f2ca73`. Their
unchanged three-second command bound describes those historical increments.
The later [responsive Create successor](create-wait-successor.md) explicitly
changes only normal Create capture; the relay's three-second response-I/O bound
and eight-second passive observer remain unchanged and grant no command authority.

Status at source preparation: candidate; no native qualification is claimed.
Executed checks are retained separately on the owning pull request.
The initial measurement increment was prepared from published `b201bdb5d493ed25263f7fbc899be276810bdc96`
(tree `af54ab36f9e53746e5b0c3b5fa948da9875607d3`). It does not reconstruct or
inherit approval from an unavailable local candidate.
The passive-response successor below is prepared from published
`9d3fba7390fc390d158372e57a8d15d47faa5946`
(tree `cd70bce257a8b9becd0f22f656d0519fa4f61e97`).

## Purpose and scope

Six retained direct cold Create failures exhausted the existing 3000 ms capture
budget without establishing the daemon phase. Their unknown outcomes and cleanup
debts remain open. A separate fresh worker may measure one existing paired-pass
through the private relay after a current original direct `t08`
`original_cli_deadline` failure is authenticated and its report digest recomputed.
This changes TEST/harness code only: P=0. The preceding measurement T/CI delta was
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

The original eight relay controls and thirteen reports cover phase order,
partial/missing phases and original-error precedence. The passive successor
preserves them and requires nine functions and fifteen reports, with zero skips.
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

## Cold-only passive response successor

The [original 9d run](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48508626176)
failed its first direct relocated t08 after an observed 3001 ms Create capture.
The separate cold sample forwarded one complete request at monotonic 107818 ms,
then stopped reading at 110819 ms without any response bytes. Its original
`relay_io_deadline` and Prepared panic remain failures. Neither observation
establishes why the daemon had not replied. The six earlier Create debts and
these two additional unknown attempts remain open.

Only cold paired-pass selects the private closed `cold_pass_8s` profile. After
one complete original forward, an actual `relay_io_deadline` from the normal
three-second response read permits continued passive reading of the same socket
and partial buffer. The deadline is fixed before forwarding as the lesser of
that forward epoch plus eight seconds and the existing 30-second relay lifetime;
it is never eight extra seconds after the timeout. No reconnect, second request,
Create, init/workload Start or input Write is introduced by the observer.

Ready records the formula, eight-second bound and lifetime deadline. The
forward-dependent absolute deadline is initially null and appears in the final
report at the existing monotonic millisecond precision; a missing phase clock
keeps it null. Enforcement uses the original finite Instant deadline regardless
of that diagnostic clock. Only in-memory fields change on the forward path.
Response capture and the final report use the existing bounded facilities.

A timely response follows the unchanged delivery path. Once late observation
starts, its complete response may be retained but is discarded for delivery:
both delivery marks remain null and client delivery bytes remain zero. The
discard flag requires an observed complete retained response; no response remains
unknown and does not assert a discard. The
original timeout always wins over a later read, parse or evidence-write error;
the secondary observation error is separate. The existing cold Prepared-panic
handler still attempts bounded relay finish and resumes the original panic.
No native report, journal, cleanup receipt or admission result is repaired.

The local Unix controls reuse the original paired-pass body for timely delivery
with the profile enabled, and add one late partial-response case. That case
keeps the client open and checks EOF with zero delivered bytes, exact accumulated
response, one forward, the fixed deadline, missing delivery marks and the original
failure. The existing strict runner census increases to nine functions/fifteen
reports; its 60-second ceiling and all zero-skip requirements remain unchanged.

Scope: four TEST/CI files, +283/−59 lines after exact Rust formatting, including
the relocation of existing response validation/capture; Markdown is separate.
Complexity is one closed optional profile and one conditional continuation of
the existing reader. Reliability boundaries are the same socket, buffer/message
caps, original lifetime and error precedence. Confidence is limited to source
review and the separately recorded local compile/format/Clippy checks until
the real socket controls and hosted same-run chain execute. The known local
AF_UNIX policy refusal is not rerun or called a pass.

The existing workflow cannot apply new observer source to the older 9d failure:
its source/run/attempt/export/report bindings require the original selector,
producer, relocation and eligible cold sample on the new source. Reusing an old
failure with a new checkout would violate those guards. No alternate reuse route
or relaxed gate is added. A measured late reply would remain TEST observation,
not a fix for the direct t08 failure or a new preparation/production policy.
