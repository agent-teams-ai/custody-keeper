# Responsive Create wait — closed TEST successor

Status: the corrected native fixture and fresh relocation have executed as
recorded below. Every Runtime caller successor still requires its own complete
joint qualification; the current PR and original run artifacts own that result.
The implementation base is
`8f2ca73dcc39e970f3098b34d76d2ada889c79c5`, tree
`f419d31b7a7f77e7a6cd8cbfd7c07ab78f3796a0`. This deliberately changes the
normal Create capture window within the selected disposable Linux TEST lane.
Production admission, repository bootstrap and H1/H2 remain unselected.

## Evidence and decision

The [original 8f2 campaign](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48517394590)
failed its first direct relocated Create after 3001 ms. Original exit and ID were
not observed before cleanup; the joined CLI does not settle the daemon outcome.
The separate cold sample forwarded one Create and received its real HTTP 201
after 10 ms, without entering passive late reading. Its worker and daemon differ.
Neither sample establishes the cause of the failed direct command. Earlier
unknown outcomes and cleanup debts remain open.

The old three-second Create cap was deliberate. This successor selects a new
finite TEST acceptance window; eight seconds is an engineering budget to qualify,
not a measured worst case or a production latency guarantee. It also closes the
observed source gap where pending Create capture did not read Stop or observe
controller loss until the blocking command returned. The existing SDK already
allows Stop after connection and retains its 35-second readiness observation.
No SDK API or retry option is added.

## Contract and implementation

1. Fix the normal Create capture deadline once before the original command:
   the lesser of Create start plus 8000 ms and the original preparation expiry.
   The first controller/authority check and fixed deadline precede ChildIo spawn.
   Progress never renews either deadline. The existing short preparation fault
   profile remains short. Other command captures retain their three-second caps.
2. Reuse the existing original Child/pidfd and bounded capture loop. Add one
   Create-only callback that checks original lock/clock/expiry/cutoff and reads
   bounded controller input each tick and immediately before accepting success.
   It performs no Docker probe, journal ACK wait, reconnect or new command.
3. Parse Stop with the existing strict versioned request contract. Observe real
   EOF/loss, set cutoff in memory before original-handle cleanup, and refuse
   further initialization. Carry partial input and bounded non-Stop pending
   frames into the existing Session; do not discard, reorder or execute them
   during preparation. Preserve command/frame limits and fail closed on overflow.
4. At capture success and directly before init start, drain currently readable
   complete frames within the same finite frame-count and byte bounds so that a
   queued Query cannot hide a following complete Stop. Preserve any partial frame
   and non-Stop request; do not wait for absent bytes or renew the deadline.
   Recheck the same authority and pending Stop directly before init start.
   A late response, CLI cleanup or later discovery never creates a Prepared
   receipt after cutoff and never repairs independent unknown release facts.
5. Preserve one original Create, no ambiguous replay, original absolute 30-second
   preparation authority, two-second hello, at-most-five-second workload and all
   existing cleanup limits. Adjust only TEST observation waits that must encompass
   the new Create cap plus the existing original-handle join; retain global gates.

## Required qualification

| Case | Required original observation |
| --- | --- |
| Delayed success | Hold a real original HTTP 201 longer than three seconds but less than eight; one Create, then actual Prepared and its own exact cleanup. No workload Start/Write. |
| Stop while pending | Consume real Stop before releasing the held reply; original CLI join under its existing bound, no subsequent init start, no replay or repaired debt. |
| Controller loss | Close the real original controller channel while Create is pending; observe cutoff and original process settlement before the long Create cap. |
| Earlier authority expiry | The existing short preparation profile stops the pending operation before eight seconds; original deadline/identity remain unchanged. |
| Full timeout and late outcome | Hold the original reply past eight seconds; retain timeout, original pidfd/join and unknown outcome. Existing lost-reply/recovery assertions still hold. |
| Complete current chain | Exact Rust formatting/Clippy/compilation, finite Source Facts, all original native cases, fresh packed relocation and Runtime PostgreSQL join on the new source and its own bound artifacts. |

The existing relay controls retain their three-second I/O limit, 60-second
aggregate ceiling and passive-observer meaning. They are not a command timeout
override. Original failed campaigns remain failed. Local AF_UNIX policy refusal
is retained; no socket execution or native PASS is claimed from compilation.

## Scope, review and delivery

Estimate: 100–180 Rust owner LOC, 180–280 meaningful fixture LOC and 30–60
contract/documentation/census LOC, approximately 310–520 changed lines. Actual
diff is recorded before publication. Complexity 5/10, expected reliability within
this TEST scope 8/10, confidence 7/10 before execution; these are engineering
estimates. The chief risks are a lost partial frame, duplicate pending request,
renewed deadline, missed Stop at the success boundary and an overstated cleanup.

Two independent technical reviewers approved these conceptual bounds before
implementation. Root reviews the complete actual source and both reviewers check
the changed timing/control boundaries before the ordinary existing PR is pushed.
One new source campaign must qualify the changed owner and fresh consumer chain.
No previous green archive is transferred to it. Retain a failed campaign and fix
its actual defect; do not rerun unchanged until a favorable sample appears.

## Local source checkpoint

The implementation tree `e26c4312fe0d9faf48e610823cd191372714ce18` changes
12 paths: 518 insertions and 43 deletions. Its six owner/test/census paths account
for 348 insertions and 27 deletions. This exceeds the original total estimate;
the additional cases preserve partial frames, request counts and early cutoff
as separate observations. The final documentation checkpoint changes no executed
Rust, TypeScript, lockfile, workflow or collector input.

The exact Rust 1.97.1 formatting, offline locked all-target Clippy with warnings
denied, and compilation of all tests passed. Compilation executed no native test.
The strict TypeScript checks for all four client projects and 15 actual client
tests passed with no failure, cancellation or skip. Those tests reject historical
3000/3001 ms and sub-cap 7999 ms reports as current full-cap diagnostic evidence.

A fresh collector ran on this implementation and produced a complete source
graph. Its stdout SHA-256 is
`420e7dcb3ed39d4b0b1a60198c545c5df8426e76ea4614720e9ef99dbc7ed57d`.
The unchanged parser executable was reused only after verifying its build source
and original executable hash; no previous graph or test result was reused.
Both finite owner checks passed for production and test classifications. The
result remains `candidate-not-adopted`, with repository and production admission
false. Parser and root-tool test suites were not re-executed locally; the existing
hosted Source Facts gate must execute them on the new commit.

Root and an independent reviewer approved the complete source. The reviewer
verified all 154 tree leaves, the 12 changed paths and the frozen owner patch;
the prior cutoff-before-cleanup finding was closed. Socket/Docker executions in
this local checkpoint are zero. Fresh native cases, packed relocation and the
Runtime PostgreSQL join remain required and cannot inherit an earlier PASS.

## First hosted campaign and relay selection correction

Commit `b46ddb9fecc04455da06942b84aecb68c5b84b6e` retained this implementation.
Its [Source Facts run](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48525273900)
passed the actual 17 Rust and 18 TypeScript tests, complete collector and finite
checks. The hosted producer stdout matched the local SHA above, and all 64 source
snapshots matched the published tree.

The [original native run](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48525274491)
failed: eight host Keeper test functions passed and c02 failed. Its four original
subcases reached their required evidence, then the new delayed-success case
selected `hold_create_response`. That existing negative mode deliberately drops
the retained response after its barrier is released. The original relay recorded
one Create, a complete real HTTP 201 of 294 bytes, 3204 ms from the recorded hold
to relay completion, no early client EOF and zero delivered bytes. It discarded
the response; the original Docker CLI
returned an HTTP EOF error. This is an observed fixture-mode mismatch. The four
new Stop/partial-Stop/EOF/short-expiry cases and producer export, packed relocation
and Runtime PostgreSQL join were not executed. Original failure and cleanup debt
remain retained; test rescue is not a Keeper release receipt.

The narrow correction gives the positive case its own closed TEST
`hold_create_response_then_deliver` selection. It uses the same original reply,
socket and hold barrier, then the existing bounded delivery operation. The
negative hold-and-discard mode stays unchanged. The existing three-second I/O,
30-second relay lifetime and 60-second Unix-control aggregate limits remain.
There is no second request, deadline renewal or owner-contract change. The
positive case must prove real full delivery and its own Prepared/cleanup; the
complete native chain must execute again on this corrected source.

## Corrected native export and Runtime input successor

Corrected Keeper `c8d167f27af90b073507cba8636b525f48b14029` has tree
`dfe421c651f0888ca7aba524d3761d175bd57f39`.
[Source Facts 48528015128/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48528015128/attempts/1)
passed its 17 Rust and 18 TypeScript tests and complete source/finite checks.
In [Native 48528015726/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48528015726/attempts/1),
the original native gate, all nine Keeper test functions and all four fresh
relocation cases passed. The delayed real reply and all new cutoff cases
executed. The whole workflow nevertheless failed in the Runtime consumer's
stable-payload check before its image load or native acquisition; its three
PostgreSQL/native cases did not execute. Preserve that original failure.

The independently inspected creation export is artifact `16397507931`, ZIP
SHA-256 `60536d5e539b035fe20205b6b6958f4ca6d30f730ca9617deb14e5eaaf5ed8eb`.
Its original 5122-byte manifest has SHA-256
`e94e06cea8f925b7b227ba161f53172e142ea58f54d09ed552c72a13bcebbe66`.
The native keeper/init bytes changed under the reviewed Create successor;
the two SDK archives, payload and bootstrap bytes stayed unchanged.

The caller now pins independently reviewed Runtime
`a79fd2ad7a700f8dec3fcc91ed09aef779e69189`. That narrow TEST successor records
this exact creation export and its original manifest. It preserves the stable
six-member payload check, current-run image binding, original owner load,
same-run producer/consumer source guards and all three PostgreSQL/native cases.
This Keeper checkpoint changes only that immutable caller pin and this record.

Qualification requires a fresh original native campaign and relocation on the
new caller, then exactly three PostgreSQL/native passes without skips, together
with the ordinary Runtime gates. Runtime may retain this qualified candidate
pin across an independently verified identical-tree merge, as its existing
delivery contract permits; the resulting-main checks remain separate evidence.
No previous run qualifies the new caller. Earlier unknown outcomes and cleanup
debts, Draft/no-merge, bootstrap and production boundaries remain unchanged.

## Original expiry reason observation

Caller `d66f459745e0777c054550beac4fc849c0a1f971` kept the reviewed native
implementation and pinned Runtime `a79fd2ad7a700f8dec3fcc91ed09aef779e69189`.
Its [original Native run 48548933291/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48548933291/attempts/1)
failed the short-preparation-expiry case's reason equality: eight Keeper test
functions passed and c02 failed. Source Facts and Guardian passed separately.
Export, fresh relocation and Runtime PostgreSQL cases did not execute.

The retained report and original journal record `Other` / `original_deadline_expired`, the original
one-second preparation deadline, joined original CLI, cutoff and terminal state,
and no init-start intent. Create outcome remains unknown and cleanup debt true.
The later relay-release, recovery and event assertions in this failed expiry case
did not execute; harness rescue is not a Keeper release receipt.

The unchanged clock returns `original_deadline_expired` when its checked
subtraction observes time past the original expiry. At the exact expiry
millisecond it returns zero, and the journal returns
`original_preparation_deadline_expired`. Both paths retain that original error
before cleanup. The TEST expectation now admits exactly these two literals only
for preparation expiry. Stop, partial Stop, controller loss and full Create
timeout retain their single expected reasons. Error kind, original deadline and
identity, cutoff, no-init-start, unknown/debt, cleanup, recovery and event
assertions remain mandatory. No native owner, SDK, payload or limit changes.

This assertion correction requires a fresh original native campaign and the
complete current relocation/Runtime chain. It does not repair the failed run or
qualify the caller in advance; ordinary Runtime gates remain separate.
