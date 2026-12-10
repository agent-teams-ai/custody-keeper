# Native TEST qualification history

This is a retained snapshot of [Keeper PR #1](https://github.com/agent-teams-ai/custody-keeper/pull/1) at source `d5e920755b363bc772ac87b1106296a0523d6fbf`, captured before shortening its description. Each result belongs only to its recorded source, run and attempt. Older statements of remaining work are historical, not current admission decisions. The current PR description and original run artifacts own the latest status.

The snapshot below preserves the previous description without edits, including failure records, exact source/run/artifact identities and automated summaries. It is neither a production qualification nor an instruction to repeat an old workflow.

## Latest failure clarification at this snapshot

Native run `48465896039/1` failed relocation t08. The original Docker Create hit its unchanged 3,000 ms command bound without an original exit or output before cleanup. The CLI was joined during cleanup; the journal retained unknown create, no full ID, no init/workload start and cleanup debt. A later matching Docker create event is generation-unqualified and proves neither removal nor release. Its original nonce is `70fb07342fde5c78bbca74cc42ff9161`; the observed event ID is `84658b18a77264f45826565f016c928603f1a5af493be790b6e3ac28603db73f`. This fourth original unknown-create debt remains open alongside the three earlier records below. The delay's underlying cause is unproven. TEST rescue and a future successful run must not rewrite those original outcomes.

The original relocation archive is artifact `16363731451`, 1,197,238 bytes, 94 CRC-valid members, SHA-256 `084597f99ce465d189394ea6729c0b40f603b86af624e1650cd49cbed12979c5`. Its original report, journal, rescue and failed-create diagnostic were inspected independently.

---

## Current checkpoint — typed Rust contexts, Draft/unmerged

Head `d5e920755b363bc772ac87b1106296a0523d6fbf`; tree `61e45266b829501b6de30a70f375b86e0f651a8a`; parent93c57. Independent source/integration review APPROVED;10files +758/-54. Native/SDK/oracle and dependency locks unchanged.

Typed Cargo target contexts and logical origins preserve the complete production graph and separately check additional test edges. Exact test duplicates link only to the same target's fully equal production observation; tests cannot supply missing production composition wiring. Local fmt/Clippy/build,17 Rust+8 TS tests PASS.
[Source Facts48465895138/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48465895138):15 actual steps PASS. Original checkout`5871f1cc90af892e1b86b84195d75a8761f626af`, parents2fed+d5, exact reviewed tree. Artifact16362268779:101,172B/29 CRC-valid members, SHA256`5b607886dbc6c3c8384092101d6dec1b414858036927e58dfe167f28575821ec`. Hosted/local producer identical:2,434,577B/SHA256`50b8040711ff2d859f56a4541ceb0d191c38f729481bd7735f0d526bcfb4411a`;45 files/63 source hashes/42 typed contexts/95 modules/1626 edges/5393 external refs/0 diagnostics. Complete edge partition47 topology+587 production+587 exact test links+405 additional test edges. Root verified original ZIP, all63 source hashes,4 locks,9 parsed bundles and4 bounded process receipts.

Only native-workflow delta adopts qualified Runtime resulting-main `f231c4df4950e46bcd716cc65f9e8bf8b65a9fe3` (same complete tree as old a2a4). [Native48465896039/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48465896039) resolved that immutable workflow but FAILED: Guardian/selector/init succeeded; relocation job148880323073 failed at step6, aggregate failed, Runtime join SKIPPED. Original failure diagnosis is ongoing; no retry or full native PASS. This does not establish the cause of the retained zero-job failure.

Architecture still refuses `missing-owned-rust-fms-profile`; repository/production admission=false. Published mixed-stack bootstrap plan is PROPOSED/NOT ADOPTED. Supervisor has a separate original local Linux9-test PASS baseline, not hosted gate qualification. Existing no-merge and production/human boundaries remain.

## Retained v1 Rust checkpoint — 93c57ec5

Head`93c57ec5048100cc8ccf24214f71771d14e214db`,tree`bcd202986d7946d01b3e6421e9d313ac7dd03518`; independent APPROVED,local15Rust+5TS PASS. SourceFacts48461103129/1:15steps PASS,checkout0960ef8a;artifact77,078B/22CRC SHA256`40c7356c6160ced5dce394c0d158d770b5a1be4beb06de420c99fb14cfbbe7fe`;45files/95module contexts/1626edges/5393external/63hashes/0diagnostics. Native48461103139/1 FAILED before jobs, no exposed annotation; cause unknown, no retry. Earlier native PASS remains historical below.

## Retained native checkpoint — be596fc9, Draft/unmerged

Keeper `be596fc9d39ad992b05fadf18f412efc78e55a52`; Runtime #293 MERGED, pin `a2a4fbeee7c8f995a9cf0469308402738df76537`. [48427318076/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48427318076/attempts/1) PASS:104 native+4 repeated+3PG;6 jobs/73 steps. Selector3001ms/stages; event query unexecuted. P0; native/SDK/3s bounds unchanged.

Prior `9a73ce37217e67de8f9db7aea0a4e873e31ffe52`,48422459322/1 FAILED t08/create3001ms:104 native PASS, repeated3/4, PG3 NOT RUN; events unexecuted because selector required3000. `f3f521228f5614f3c345f4ab0aa41c784096da63`,48410782950/1,2 FAILED t08/create3000ms:100 native union36/attempt1+64/attempt2;PG3 NOT RUN. Three unknown-create debts OPEN; no release/absence proof, cause unknown; no unchanged retry.

## Qualified TEST history

Two-case joins, each100+4 repeated+2PG,6 jobs/73 steps: `7c590cb9ad42a887d0e430494ed7924c2739d37e` / `df9be89b2d8c300035257e5a9c7f57f12fff6bfb`,48398297254/1; `35693a94d85a32e4a65629107ebd28d4a3d0b58a`,tree`cfcadcd8584b751ee221445b8a65b78d3909e514` / `6e25450e2d2114518f3bce90849af20173597c2f`,48393535095/1. B1 governance failed;B2 CI/Docs/Node PASS; reconcile_required, no product closure.

Support100,48389802938/1: `dd0850a07c7d9c295b418f455049c63676c65258`,tree`a346b33138809f4c703399d4d7ae8ada20309e4c`;9files+488/−48 patch`0d820a0ce0851b4362513e3e4564628c0377d93b5b18c1b8fb14968da0edd582`. Export16329005883 ZIP`5bc31f26e0a8c06b10a3c99fc78eb07813380c2809b1977a00656dd7392a0b85`; source118/client37,11 observations/7 controls.

Runner96,48385023076/1: `a06656066d27bded685a72c86262ca2d4d1f5d77`,tree`5301770407a0f3be5aa4e4a8ac40c01ccff9900a`,checkout`bec7091c770983ac9ea0d1e7efb0c434a4fc3f15`;source116/client35;+72/−7 patch`b59bde55b89efd8f920e52953b0341a76b8938ac95382fb1f662e4f57db1a255`. Export16326607133 ZIP`4ced64df148a849347c2e3903427e03725f46248ce81f76bcad1e47a18997ba4`;fresh16324298378 ZIP`41d14365fca51a0f8c602fe99004dcaf76303713f3f7729e25fcc856caa52a66`. Support/runner hashes/CRC/outer9 PASS;fresh3 original/0 recovery, release/staging PASS.

Root-dev node-or-bun0.3.0,OIDC48381545995,original/registry`f1334d82529d90985860b35b863e5ec15c5484fca101744eb613ca9378c96bfb`;7 strictUTF8 controls(4×64KiB/3×4MiB),exits/deadlines/custody intact. SDK contract-only/native/payload stable; image`ee5b158447264807f15cf5b75181d74e21102b237f711dbbb5d5159c6ff948da` differs,current image required;output incomplete/writes unknown.

## Retained exact-asset relocation TEST — 2026-12-09

[Original 48352506921/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48352506921/attempts/1) passed all five jobs/50 steps at head `5a4ca56f0dd2c546288313ab50933ad81f6e1488`, tree `bdb0ef17714d18c22d80be82ca5266e85d4c18cb`, parent `ff2ddf194cb0bfe2cf5186d3bdf1f6611f0738a9`. Merge checkout `6d402c41fab8b50a2863826382e70d2c0baca082` had that tree; both 116-file source/35-file client censuses matched. Root and `lmu_ui_acceptance` approved local `7b5dcd794ea0b169b945419f0b411a94057e92a4` / that tree; correction patch `a40d62743b98572f93e81a5349b0d5e8c1be4cbcb343b770bd88e17d956dc48d`.

**96 passed = 36 Guardian +37 Rust +7 TS boundary +1 contract +11 producer +4 fresh consumers**, zero applicable failure/ignored/filtered/cancelled/skipped/todo. Two bootstrap refusals are separate controls.

| Original artifact | ID | Verified ZIP SHA-256 |
| --- | --- | --- |
| Exact native development export | 16309686560 | `5d59cdb97a35e9d24292f97f91d8e63bd59b8511d1e380ec3d4a70a0f50d8a13` |
| Native producer | 16308882277 | `43a73093769d1ee80a545ad9e5702cd5d35ea2e3abf900d5aef06e23910574dc` |
| Guardian | 16307548945 | `3abe543fc9facd781c21b445a2fd318caa0b02e81c8fd7a91053a9e8a96fb9d0` |
| Fresh relocation | 16309326143 | `f1aeadd1f99d19ce23e06a93e934060f657a78f2c7069ab9d7cad57863dcbd52` |
| Trusted selection | 16309540954 | `b4eff4996eea6f6d08a8e756bd904c7fa9282388181f6860eb057f74becc22ad` |

All ZIP hashes/CRCs, nine members/eight payload hashes matched; 241,443,840-byte image tar inspected without extraction. Fresh image `sha256:58d6664947e9e0770a8be8e0ecf5498fa5f0a1976ddee14a11e3ad0b8dd78f51` and original package/binary bytes yielded three original attempts, zero recovery, staging removal and registry settlement. Wrong ZIP/changed binary/altered signature refused before effects. Original close exit0/EOF, root/group/attach/init settlement, exact-ID removal and debt false were observed; terminal `output_delivery_incomplete=true` and write `effect_outcome=unknown` remain.

Exact Ubuntu24.04/x64 image version and canonical three-library ELF closure/loader refusals remained enforced. Cache hashes happened to match and are diagnostics. [48348060588/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48348060588/attempts/1) remains an ABI failure before extraction/load/acquisition, without an invented missing cache witness. Export +483/−25 and ABI correction +71/−29 preserved 512/650 MiB bounds and image retention until worker disposal. Production/FMS admission, Runtime/G adoption and no-merge remain open.
---

## Retained signed executable-byte native TEST checkpoint — 2026-12-09

**PASS for this bounded signed executable-byte native TEST. Keep Draft and unmerged.** Published source [`06e617c4b65c7a7adf17a0b94685737750db1969`](https://github.com/agent-teams-ai/custody-keeper/commit/06e617c4b65c7a7adf17a0b94685737750db1969) has the exact approved tree `f377329174e1707f0c79eed0ee3716421ba33b41` and single parent `7e40fa50e67c6037fd6aba7d44b0680b51173291`. [Original Native Guardian Fixture run 48341227690, attempt 1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48341227690/attempts/1) passed on this exact head: **4/4 jobs, 38/38 steps, 92 tests**. Its final gate completed at 2026-12-09 15:52:39 UTC. The preceding 91-test result below remains a separate checkpoint.

### Why and resulting behavior

The preceding fixed Node native campaign proved bounded bytes and a useful mediated document read. This increment closes the missing signed executable-byte transfer using the same qualified private EF public package already pinned by LMU G. The installed package's actual `verify()` then `copyContent()` supplies the module bytes before any Keeper acquisition. These copied bytes enter the unchanged closed Node bootstrap and must match the image's independently pinned expected digest.

- The exact producer is `d1a711d8772c2c7498c1710d7837552ef3fc0975`; the 21,698-byte EF 0.0.0 archive SHA-256 is `4731b6cdff8c33b2d133c9ffdb1b1f25d2ecb690a7daf11eecbc90416cb4e537`, matching its original qualified artifact and the current G fixture. Its public package still resolves `es-module-lexer@3.0.5` through the exact retained lock integrity.
- The original producer's registry/tool fixtures are borrowed byte-for-byte, together with their Apache 2.0 license and source/hash/LOC census. No second verifier or registry owner is implemented. Pinned ORAS 1.4.0, Cosign 3.1.6 and Distribution 3.1.2 are acquired by that unchanged installer in the existing native job; their binaries are checked against the producer's digests.
- The three original Node cases now consume the verified copied executable: useful read; alteration of the copied bytes refused before guest evaluation/effect with original cleanup; and wrong-scope/stale-incarnation/current-revoked read refusals in the same original live Node before Stop.
- A fourth case changes the real signature and requires `artifact.signature` from the public verifier before allocation. An independent before/after native evidence namespace comparison and absent attempt root observe zero Keeper acquisition. Eleven packed-consumer cases still use ten original Keeper attempts.
- Successful host TAP must contain no raw `payload_evaluated` marker; the unchanged guest marker stays in private captured guest output. The original registry close must complete before a passed summary is written. An uncertain close retains its original root and explicit cleanup debt without retrying that close.

The native Rust owner, packed client/contract packages, closed payload/bootstrap, image construction, protocol, no-network placement, <=5-second original lifetime and release ownership are unchanged. Verification/signing setup occurs before that native lifetime. This transfers only the signed executable entry; the borrowed fixture's inert labels asset is not transferred or activated. It does not establish a general capture/dispatcher, replace the G carrier, export a portable native runtime, or adopt Runtime PA/RS in production.

### Exact reviews and local preparation

The implementation agent prepared local `8e1ef858d0e67156722c24b08e1a707c5e113114`. The coordinating root reviewer and independent reviewer `orchestrator_continuation` both **APPROVED exact tree `f377329174e1707f0c79eed0ee3716421ba33b41`**, including the borrowed source/public capture boundary, real-signature refusal before native acquisition, and final +6/−1 receipt delta. The independent reviewer separately checked the four original borrowed source blobs/tree, archive bytes and the original EF artifact binding. These are source reviews, not a merge or production admission.

Local strict TypeScript 7.0.2, all seven existing real client boundary controls, retained EF archive/source census, isolated packed install and contract-only execution, eleven-case native-consumer compilation and `git diff --check` passed. The native owner/bootstrap/payload/client-package diff against the preceding qualified checkpoint is empty. Local ORAS/Cosign/registry/Docker execution was unavailable and is not claimed. The original hosted workflow subsequently exercised those actual tools and all signed/native cases successfully.

The increment changes 16 files, +732/−18 lines and the 21,698-byte retained binary archive. New TEST TypeScript glue: 109 lines; existing harness edits: +56/−16; build/config: +26/−2; input provenance: 53; documentation: 37. Separately counted unchanged borrowed sources: 250 TypeScript lines and 201 license lines. Native Rust and production implementation changes: zero.

### Original hosted qualification and evidence

Actual PR merge checkout `098d45863ef6176eb2489ef596f23086a1f800f9` has ordered parents `2fedc63a13c89b7d0d6d59c994278fd674e2c401` and `06e617c4b65c7a7adf17a0b94685737750db1969`, and the exact reviewed tree. Both original job source manifests match all **114 tracked files**; the installed-consumer manifest matches all **34 source inputs**, with clean recorded source. The implementing agent checked ZIP digests, complete inventories and CRCs; root independently checked all three ZIP digests/CRCs, source tree, copied-byte/signature evidence and native receipts.

| Executed boundary | Original result |
| --- | --- |
| Guardian library/protocol/process cases | 36 passed |
| Native Rust units, negotiation, child IO, relay, six Docker/Tini init cases and nine keeper functions | 37 passed |
| Strict TS client boundary controls | 7 passed |
| Installed contract-only consumer | 1 passed |
| Installed packed TS client → actual keeper/init/Docker, including signed Node transfer and signature refusal | 11 passed |
| **Complete census** | **92 passed; zero failed, ignored, filtered, cancelled, skipped or todo** |

| Signed Node case | Actual discriminator |
| --- | --- |
| t08 useful read | Public verified/copyContent module: 718 bytes, SHA-256 `44dadecfe7e9cacb6b48d19a63a85e99c2642372b4bdbf9097aa78ec6d384a3e`; same image expectation; one independently observed document read and useful result; original Node exit 0 |
| t09 changed copy | Source copy first verifies; altered transferred bytes SHA-256 `71d35e90b1bbc8e63d21fe9b5dd3d5577d76f11530013997cecacecbf33fa9cd`; only `payload_digest_mismatch`, no evaluation/request, zero accepted reads; original Node exit 2 |
| t10 current refusals | One useful read, then wrong-scope/stale-incarnation/revoked refusals on the original live Node and unchanged deadline; original Stop and Node exit 0 |
| t11 changed signature | Actual `artifact.signature` refusal; the native evidence namespace is unchanged and its attempt root is absent; no Keeper acquisition |

All three allocated Node cases retain child PID 8 in distinct original containers and the same accepted <=5-second deadline. Original root/group settlement, init settlement, attach-CLI join, exact-ID removal, independent absence and terminal journal acknowledgement all pass; native and keeper cleanup debt are false, Node stderr is zero, and no packed TEST rescue occurs. The existing real inherited-FD case also refuses the closed Node mode before child acquisition.

**Independent facts stay independent:** in the positive and revocation cases, the final native observation still records `output_delivery_incomplete: true` after controller/peer closure, and all original input writes keep `effect_outcome: "unknown"`. The consumer independently received its useful result and the selected guest frames; those observations and successful cleanup do not upgrade the native transport fields to complete delivery or settled semantic effects. The changed-byte case retains `output_delivery_incomplete: false`.

The three accepted copies share signed manifest digest `sha256:2392dae6135cdce912d0491b151fc5bd22154af25d76a027fa72564ecb472255` and TEST publisher SPKI digest `sha256:2b6c82794a6f10bf6947a304c1037574705a939b2dc8c5138e570b723e9ac1b5`. EF captures `entry.mjs` and the 22-byte inert labels asset; only `entry.mjs` is transferred. All three receipts explicitly retain `fullEfAdmission: false`, `inertAssetsTransferred: false` and `productionRuntimeAdoption: false`.

The successful packed TAP contains no raw host evaluation marker. Its eleven cases complete in about 6.22 seconds, and the passed summary follows the original registry close. The unchanged registry helper uses error-only logging and retains a 4,096-character diagnostic tail; successful registry-output byte counts are not exported. Low normal logging volume for these four bounded verifications is an inference, not a measured pipe bound or general backpressure guarantee.

| Original artifact | Verified ZIP SHA-256 |
| --- | --- |
| [Native/signed packed consumer 16302758196](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48341227690/artifacts/16302758196), 1,091 entries / 19,709,507 bytes | `8749bed9b5f9dc8a6cc4167970b5a27923b75c9386403585e60722fba9cc3e35` |
| [Guardian 16304690141](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48341227690/artifacts/16304690141), 10 entries | `719600ffac8c5277be3623255e5852c4f643ccbfe9f4ee73a116be81812ce741` |
| [Selection 16303376915](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48341227690/artifacts/16303376915), 1 entry | `91955bb363842663dc654d3e68277e1b156f2a2a387704d49648ebdceefa58ee` |

This run's **new built Node image** is `sha256:69bd4ae9fe60dd9f3734746a3b46b54b41ef4e81f634d757d1698ea1492528b0`; it is distinct from the prior 91-test image. The observed base remains `node@sha256:4d00acb4bcc42c454c4eb801526f7ad7f772ea3bd4fd168c5cc2e384abcbb9d4`. Keeper SHA-256 `ad33dfeb00771a5ed3cb783e23b6c19f70b19cfc8c1b19686808da64f14a33a6`, init `da77ae24097ca3b98308acfb71442074e7dd68731ad3318f7d4eb747d1cc969a`, bootstrap `7c84f560d14d014e42889c8c536d70e6b9e48161649ff301763bfd0f22e0c5a4`, payload and image expectation remain byte-identical to the prior checkpoint. The private client/contract archives are also unchanged.

### Remaining owner gate

This is the already selected dedicated disposable Linux/no-network TEST. Draft status and the explicit no-merge gate remain. A reviewed native Foundation/FMS bootstrap/admission adapter and check enforcement, native-owner development export/bootstrap for an independently owned Runtime/LMU consumer, and separately accepted production profile/tuple and PA/RS adoption are not provided by this signed-byte join. Rust admission remains `unsupported_stack_pending`.

---

## Retained closed Node document TEST checkpoint — 2026-12-09

**PASS for this bounded native TEST candidate. Keep Draft and unmerged.** Published source [`7e40fa50e67c6037fd6aba7d44b0680b51173291`](https://github.com/agent-teams-ai/custody-keeper/commit/7e40fa50e67c6037fd6aba7d44b0680b51173291) has the exact reviewed tree `7a3c468fc7b0a7f7f676533caa82a980c178c8f4` and parent `a30ffe2be1d56c056269019bcef6699974cff9f2`. [Original Native Guardian Fixture run 48333771441, attempt 1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48333771441/attempts/1) completed successfully on this exact head: **4/4 jobs and 37/37 steps passed**.

### Why and resulting behavior

The preceding carrier exercised closed Rust children. This bounded continuation adds a real, fixed Node 24.22.3 payload and one useful read-only host-mediated TEST document operation through the same packed client, keeper, journal, init Owner and original child/group. The selected dedicated disposable Linux/no-network experiment remains the scope.

- `node_document` selects only fixed Node flags and a fixed image bootstrap path. No caller-selected command, environment or mounts are introduced. The actual inherited-FD native acceptance case refuses this mode before any child acquisition; only the existing Docker `StartBefore` carrier accepts it.
- The separate TEST image is built from the observed immutable digest of `node:24.22.3-trixie-slim`. It carries the expected payload digest; strict TypeScript 7.0.2 compiles the harmless self-contained payload, whose actual bytes cross the existing bounded stdin channel. The bootstrap compares the copied bytes before guest evaluation. The trusted host never imports that source.
- Three installed-consumer cases require a useful document read; changed-byte refusal before evaluation/effect with original cleanup; and wrong-scope, stale-incarnation and current-revoked refusals after one accepted read while the same Node is still alive, followed by original native stop and separate init/wait/full-ID removal facts.
- Existing UID 65532, network none, read-only root, dropped capabilities, no-new-privileges, 128 MiB / 64 PID / one CPU / bounded tmpfs, original <=5-second deadline, cleanup budgets and owner identity remain unchanged. This contains no sandbox-escape probe or product credential.

The image/base/native/bootstrap/payload identities are retained separately. `officialVersionSource` identifies the upstream source of the selected Node version; it is not a build attestation for the pulled image. Payload integrity transfer here does not replace EF signature admission or its public `copyContent()` boundary.

### Exact review and local preparation

The implementation agent prepared local commit `7f85757fe0235fa5bd33477503ff083a1f112169`. The coordinating root reviewer and the independent native ownership reviewer (`orchestrator_continuation`) each read and **APPROVED its exact tree `7a3c468fc7b0a7f7f676533caa82a980c178c8f4`**, including the final real inherited-FD refusal and version-source provenance correction, with no blocking findings. These are source reviews, not production/merge admission. The canonical published author and committer are Илия <iliyazelenkog@gmail.com>; the branch moved with expected-head lease `a30ffe2be` and no force.

Local preparation passed strict TypeScript 7.0.2, the seven existing client boundary controls, isolated packed client/contract installation and contract-only execution, native-consumer compilation, and retained Rust 1.97.1 formatting, Clippy with warnings denied, two binary tests and the changed native-init integration target build. The local isolated installation needed its explicit existing pnpm store path; its first missing-offline-store failure is not a native result. No local Docker/Tini qualification is claimed. The original hosted run subsequently executed the full campaign, the added real inherited-FD carrier refusal, and all three Node cases successfully.

Increment from `a30ffe2be`: 17 files, +423/−19 lines. Native Rust candidate implementation is +26/−6; executable Node bootstrap/payload +94; consumer/qualifier and Rust acceptance harness +194/−11; build/config +54/−1; documentation +55/−1. Zero lines are promoted as production-qualified implementation.

### Original hosted qualification and evidence

Actual PR merge checkout `44a397a32d262d2044aba9c8622616eef0ef8bf9` has ordered parents `2fedc63a13c89b7d0d6d59c994278fd674e2c401` and `7e40fa50e67c6037fd6aba7d44b0680b51173291`, with the exact reviewed tree. Both original job source manifests independently match all **106 tracked files**; all **26 client source inputs** also match, with clean recorded source.

| Executed boundary | Original result |
| --- | --- |
| Guardian library/protocol/process cases | 36 passed |
| Native Rust units, negotiation, child IO, relay, six Docker/Tini init cases and nine keeper functions | 37 passed |
| Strict TS client boundary controls | 7 passed |
| Installed contract-only consumer | 1 passed |
| Installed packed TS client → actual keeper → init → Docker, including the three Node cases | 10 passed |
| **Complete census** | **91 passed; zero failed, ignored, filtered, cancelled, skipped or todo** |

The existing a01 real native case executed the new inherited-FD refusal before acquisition: zero launches, null child PID, `not_requested` start outcome, original exit success and no cleanup debt. This is additional evidence inside the existing six-function init campaign, not an extra test counted twice.

| New Node case | Observed result |
| --- | --- |
| t08 useful document | Exact 718 payload bytes; one host-mediated read; independently expected document returned; original Node exit 0 |
| t09 changed bytes | Only `payload_digest_mismatch` refusal; no evaluation marker/request, zero accepted reads; original Node exit 2 |
| t10 current refusals/stop | One accepted read, then `wrong_scope`, `stale_incarnation`, `revoked`; same live Node and deadline before original Stop; exit 0 |

All three preserve original child identity and deadline, root reaping, process-group absence, init settlement, attach-CLI join, exact-ID removal and independent absence. Cleanup debt is false, stderr is empty, and no TEST rescue repairs these cases. The packed campaign records ten original keeper attempts and three cleanup-only recovery/refusal processes separately from its test census.

| Artifact | Verified ZIP SHA-256 |
| --- | --- |
| [Native/packed consumer 16300518591](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48333771441/artifacts/16300518591), 1,086 entries / 19,698,617 bytes | `6f977550ea4bf384103ba98fcfa2ff6c435b4efdbef1de02d3f3fb55fdce5418` |
| [Guardian 16299018745](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48333771441/artifacts/16299018745), 10 entries | `d835079939d7127cc738861f5f9d572a73c1ca21d0a0d01721879f93b3de3316` |
| [Selection 16299662483](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48333771441/artifacts/16299662483), 1 entry | `eef44b97aa94c25b15d3ce0e0720e174a3a338113cc80a15e1ca38bb46a7890f` |

ZIP digests, complete inventories and CRCs were checked. Observed Node base: `node@sha256:4d00acb4bcc42c454c4eb801526f7ad7f772ea3bd4fd168c5cc2e384abcbb9d4`; built Node image: `sha256:3102ed2c04c7676bc1d51d28dce161a73525cf66e3cc63abc67ccf9f514a5266`. Keeper SHA-256 `ad33dfeb00771a5ed3cb783e23b6c19f70b19cfc8c1b19686808da64f14a33a6`; init `da77ae24097ca3b98308acfb71442074e7dd68731ad3318f7d4eb747d1cc969a`; bootstrap `7c84f560d14d014e42889c8c536d70e6b9e48161649ff301763bfd0f22e0c5a4`; payload and independent image expectation `44dadecfe7e9cacb6b48d19a63a85e99c2642372b4bdbf9097aa78ec6d384a3e`. The private client/contract archives remain byte-identical to the preceding qualified checkpoint.

### Retained preceding qualification

The navigation-only reconciliation at [`a30ffe2be`](https://github.com/agent-teams-ai/custody-keeper/commit/a30ffe2be1d56c056269019bcef6699974cff9f2) passed [original run 48327485797/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48327485797/attempts/1): four jobs successful and the complete **88-test** census below. Actual merge checkout `5b6ba7fddba85339e391dc0b846e4bc00ff619fe` has tree `c9c63a5a20c6bc8c68addabb4a8709be4d018a8a`; both original source manifests independently matched all 101 tracked files. Native artifact [16295439195](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48327485797/artifacts/16295439195) SHA-256 `b2945ae6925b9a159142752c3c6436826cda49e0b778fb9dbe5b04a12500d47e`; Guardian [16298110442](https://github.com/agent-teams-ai/custody-keeper/actions/runs/48327485797/artifacts/16298110442) SHA-256 `fa68a05b87da761784afc5be2f1db8aee130df2604ca047c33134d4b7dd1df52`. Both ZIP digests/inventories/CRCs were checked. This PASS applies to that preceding source.

### Remaining owner gate

This is bounded native preparation. The TEST receiver introduces no product grant/lifecycle store; EF signed-byte integration, real Runtime PA/RS adoption, a frozen production tuple, reviewed native Foundation/FMS bootstrap and enforcement remain separate owner work. Rust admission remains `unsupported_stack_pending`. The PR stays Draft and must not merge on this TEST result.

---

## Retained packed TypeScript → native TEST checkpoint — 2026-12-02

**PASS for the bounded development fixture.** Source [`24333976f96193b3d89e9b937b997f1f53c08e61`](https://github.com/agent-teams-ai/custody-keeper/commit/24333976f96193b3d89e9b937b997f1f53c08e61) passed [original run 46887509915, attempt 1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46887509915/attempts/1), with all four jobs successful. Actual PR merge checkout `40f337d35d4b1d9429d671f3de47b0770ae7e8dc` has the exact reviewed tree `ce63572dfec7d9ab80ec0d8faf70f6f2b181e292`. Both original job manifests independently match all **100 tracked files**; the packed-consumer manifest matches its **22 inputs**, with clean recorded source.

| Executed boundary | Result |
| --- | --- |
| Retained Guardian library/protocol/process cases | 36 passed |
| Native Rust: 2 units, 4 negotiation, 8 child IO, 8 relay, 6 actual Docker/Tini init cases, 9 host-keeper functions | 37 passed |
| Strict TypeScript client boundary controls | 7 passed |
| Inert contract-only installed consumer | 1 passed |
| Installed packed TS client → actual keeper → init → Docker | 7 passed |
| **Total** | **88 passed, zero failures, ignored, filtered, cancelled or skipped** |

The campaign records **30 original Rust keeper attempts**, then **7 original packed-client keeper attempts and 3 cleanup-only recovery/refusal processes**; these are separate from test counts. All 30 bootstrap traces completed their eight stages. The deliberate first c01 controller-only pause is 2,100 ms before any keeper exists; the native hello budget remains 2,000 ms. No TEST rescue file appears in the successful artifact.

### Corrections and observed behavior

- The independent harness prepares its controller before spawning the keeper, captures original identities before hello, and owns each original Child before fallible checks. Rescue records missing wait/error facts without manufacturing release.
- t04 accepts the first actual positive progress receipt and then reconciles the same original live attempt. This successful run again discarded **512 bytes pending**, subsequently observed **4,096 pipe bytes**, and retained **12,288 unknown suffix bytes**, one Start, one Write, unchanged deadline and no replay. Final init/wait/removal facts passed.
- Failed packed commands retain their full output and expose a bounded 64 KiB tail, including TAP stdout. Eight fixed parent-side stage/PID/timestamp records localize future bootstrap stalls without changing native behavior or timeouts.

The final two-file TEST delta received self-review and independent review with no actionable findings; the earlier bootstrap correction also received two independent source reviews. Local Rust 1.97.1 fmt, Clippy with warnings denied and all-test compilation passed. Strict TS 7.0.2 and isolated packed compilation passed before the original full hosted run.

### Exact original evidence

| Artifact | Independently verified ZIP SHA-256 |
| --- | --- |
| [Native/packed consumer 15608601419](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46887509915/artifacts/15608601419), 1,043 entries | `b3901ce6dc5865bad1a8482f21bb2599da01abacc388ccd5acb45695335f5fc5` |
| [Guardian 15608172413](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46887509915/artifacts/15608172413), 10 entries | `110280088abcfa952a43c671b6775b8721ec1e45efbb675a1cd99a463e05213e` |
| [Trusted-base selection 15606242576](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46887509915/artifacts/15606242576), 1 entry | `c481bf44017e4cd32f191ed6f3313066945cee54792b2c9ef02caf455e717e65` |

Complete ZIP inventories and CRCs were verified. The trusted base lacks a selector, so the full lane ran. The private 0.0.0 package archives are byte-identical to the earlier failed TS campaign: client SHA-256 `33f6222ca72438892e6f20abd5627e660ab54e6360303262647d242af7061822` (8,644 bytes); dependency-free contract `a85aaecc0439764ebd4ff09991302e90249a64024209b7474423bbee0fc323eb` (1,693 bytes). The client's declared edge resolves to this exact same installed contract tarball. Runtime tools were Node 24.22.3, pnpm 11.25.0, TypeScript 7.0.2 and Rust 1.97.1.

Observed TEST tuple: keeper SHA-256 `a4e0a7a203dadc505944bee7322b9d9cbcc4632f4e03190045719d751118ab5b`; init `44d07660c3d05850250ec15e65e1fbe48386ce98af8f721bda35fc7575815c31`; disposable image `sha256:302ce5995e3e7ed95320b73e1e31be1c53f22898b8135b2649ad586824720575`.

### Retained original failures

- `a901e28c`, [46875803440/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46875803440/attempts/1): strict keeper identity observation failed before the controller-first correction.
- `bb768d13`, [46880861017/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46880861017/attempts/1): 73 Rust and 6/7 native TS passed; t04 required 4,096 too early while its real first receipt contained 512. Artifact 15601668295 SHA-256 `dab627166f8e283802288b059580f7ae332bcd3288526534819e33e910736cd7`.
- `0bd10176`, [46881810438/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46881810438/attempts/1): the job ceiling cancelled a pre-ACK c03 partial-input bootstrap. Artifact 15603287815 SHA-256 `a721af85df4c2a48170ad40512afea6beae8c5cd2f6bc8fafbdac79f94b89b30`. Its exact blocking syscall remains unproven. The current eight-stage trace completed in 2 ms; that does not explain or claim to fix the earlier stall.

These original attempts were not replaced by retries.

### Remaining owner boundary

This remains a **private development TEST client and native fixture**, without production release or Runtime/LMU adoption. The PR stays Draft. A reviewed Foundation/Central Rust admission adapter, full FMS 1.1/native Foundation coverage, required native-check enforcement, a frozen production client/keeper/init/artifact tuple and an accepted Linux Runtime PA/RS profile remain separate owner work. Historical oracle bytes, accepted contracts and preparation provenance remain unchanged.

---

## Retained keeper journal/recovery TEST — 2026-12-02

Source [`d39225e22fff4f1acda48bfbe0d342083b408890`](https://github.com/agent-teams-ai/custody-keeper/commit/d39225e22fff4f1acda48bfbe0d342083b408890), tree `674b4bf808488e6f4ed9af11b5e84c4c2f85b161`, passes [original run 46824688924/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46824688924/attempts/1): **4/4 jobs, 32/32 steps and 69 tests, with zero failures, ignores or filtered tests.** This original run qualifies the declared process-crash-only TEST continuation.

| Original lane | Executed result |
| --- | --- |
| [Guardian, job 143266748272](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46824688924/job/143266748272) | 36 retained library/protocol/process cases. |
| [Native init/keeper, job 143266863133](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46824688924/job/143266863133) | 2 units, 8 actual original-child IO controls, 8 actual Unix relay controls, 6 retained Docker/Tini init cases and 9 host keeper test functions. |
| Required campaign census | 30 original keeper fixture attempts: eight carrier attempts plus c01–c06 (9/4/3/4/1/1). Thirteen relay-control reports and four real-Docker relay reports. Recovery/refusal processes and harness witnesses are separate observations, not additional original attempts. |

### Implemented and exercised

The private `keeper-test-journal-v1` records one original spent allocation/nonce, stable lifetime lock inode, complete typed Create specification, preparation deadline, actual full-ID binding, separate init-start intent, accepted workload permit/deadline, bounded input identities and independent outcome facts. Each relevant intent is acknowledged before its effect. Cleanup-only recovery validates the original record under its original lock and cannot Create, init-start, workload-start or write input.

| Lifecycle function | Actual discriminator in this run |
| --- | --- |
| c01 — intent/ACK/cutoff | Failure before replacement, ACK lost after replacement, held ACK across cutoff/expiry, a replaced lock before atomic write, spent pre-first-record allocation, twelve corrupt-record shapes and missing/replaced original lock. Forbidden effects remain zero; original keys and deadlines are not renewed. |
| c02 — lost/late Create | A paired transparent-relay pass precedes actual held/discarded 201 and late-request cases. Original CLI exit → direct real 404 → empty cleanup-only recovery → the same request bytes forwarded once → actual 201/full ID → exact-ID removal. Early absence stays unknown. A same-name/label candidate with a different immutable profile survives recovery refusal. |
| c03 — lost Start/input reply | Query stays on the original live carrier with the same independently observed child birth and deadline. Actual partial input is 4096/16384 bytes; its 12288-byte unknown suffix is not replayed. Same ID/different bytes refuses. |
| c04 — owner crash | Four real SIGKILL windows; two competing recoverers produce one lock winner and a zero-effect loser. One recovery starts after the original 30-second preparation expiry. A real identity-receipt write collision does not prevent admitted exact-ID cleanup. Missing original wait/init receipts remain debt. |
| c05 — Docker access | An exact-byte, independently owned CLI copy loses execute permission and returns actual EACCES 13. Restoring the same path/inode/hash permits removal of the original ID; missing original wait/init facts remain unknown. This is not a daemon-outage claim. |
| c06 — exact release/isolation | A real read-only bind rejects a write although its source mode is 0666. Source bytes, unrelated original process/container and a later same-name foreign container survive owner cleanup/reconciliation. Retained original release requires no new Docker probes. |

The 39 logged recovery/refusal outcomes have zero new lifecycle effects. All 22 independently read Docker-event windows include the actual create/start fence and fewer than 256 unfiltered rows; observed zero effects do not assert daemon quiescence. The sixteen logged live-case reports and 39 recovery reports match their artifact JSON exactly. The legacy inner-init a06 expected peer-loss debt and separately recorded harness rescue remain distinct from release; there are no new keeper rescue records repairing assertions.

### Exact original evidence

The original merge checkout is `3f184af3c87b288f3190205f55c08958cb243aa6`, with ordered parents `16cebfbb40983b2030e9a3ad5d88e135996cc03b` and `d39225e22fff4f1acda48bfbe0d342083b408890`, and the reviewed tree. The trusted-base selector requires the full lane because the base has no selector; no native omission is accepted.

Both original source manifests contain the same **76 files**, independently matched to the frozen source. The [native artifact 15575964867](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46824688924/artifacts/15575964867) is **19,456,146 bytes / 824 files**, SHA256 `b619d7ad8f27482e33cb361a800a160ae32efa9bc7576fef8f9c7a402911e613`. Guardian artifact `15578010580` has SHA256 `fa60615f8ad502c1fc3ccad3938598f9f244c81a14ae325ec5fbe0009c7f5b09`. Original native job log SHA256: `45f832590b64ef8f7511cd988dcd69c01760f1326867dec841dc70373cc17f6f`.

The selected actual Docker client is 28.0.4 / API 1.48, executable SHA256 `6435ff9214bf8e0931078fb0980809728cac0a54a526d4f28a26d3e48132b58d`. The inherited bounded curl identity reader, frozen oracle, original init cases, workflows and toolchain remain intact. Local preparation passed formatting, strict Clippy, all-test build, 2 units and 8 original-child IO cases; local Unix-listener EPERM was retained and was not substituted for the hosted relay result.

### Remaining native delivery boundary

Continue the [implemented native contract](https://github.com/agent-teams-ai/custody-keeper/blob/d39225e22fff4f1acda48bfbe0d342083b408890/NATIVE-CONTRACT.md#keeper-test-continuation--original-journal-and-cleanup-only-recovery). The TEST schema and dispatch permit are not a production protocol or product authorization. Same-boot process-crash recovery is not power-loss durability. Engine.ID/socket peer PID1 do not qualify daemon generation; positive exact removal does not reconstruct original CLI wait, init settlement or an unknown external effect.

**Keep this PR Draft and unmerged.** Main remains `16cebfbb40983b2030e9a3ad5d88e135996cc03b`. Rust bootstrap is still `unsupported_stack_pending`; the native Foundation/FMS adapter, required native-check enforcement, production artifact/client/image tuple, accepted Linux execution profile and actual Runtime/LMU integration remain separate owner delivery. The maintainer review exception does not replace those gates.

Earlier original failures, their fixes, the 48/49-test carrier campaigns and exact artifact identities remain below.

<details>
<summary>Retained earlier checkpoints and original failures</summary>

## Retained host keeper TEST checkpoint — 2026-12-02

Source [`73b790ed08f91a38b2bc0c41ca44e082b804bc23`](https://github.com/agent-teams-ai/custody-keeper/commit/73b790ed08f91a38b2bc0c41ca44e082b804bc23), tree `f639232bb2ea7f5345213698d3dbc7dde1ecfdd8`, passes [original run 46811786174/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46811786174/attempts/1): **4/4 jobs, 32/32 steps, 49 tests = Guardian 36 + focused units 4 + original init 6 + host keeper 3. All eight actual host scenarios complete; zero test failures, ignores, filters or omissions.** The original checkout is `884593bb951147a6cbfcf6230027207478662b58`, with ordered parents `16cebfbb…` / `73b790ed…` and the same reviewed tree.

The six-file correction replaces only Engine ID lookup in initial open and later identity checks. Each read uses owned curl on the original Unix socket, cleared environment, first-argument `-q`, no proxy/redirect/retry, and a fixed `GET /v1.48/info`. Acceptance requires original successful exit, both pipe EOFs, exactly HTTP 200 and complete typed ID JSON. Docker lifecycle/attach stays on the same fixed valid CLI profile. The independent parser control also rejects redirects, incomplete/duplicate data and invalid IDs.

The eight original cases record **`/usr/bin/curl` 8.5.0 / libcurl 8.5.0**, executable SHA256 `1ccbd3dae948374ba8eef1ebda26c64b783ede50b463196e53666e0880bdac60`, with UnixSockets support; each record matches the independent runner's hash and full version output. Actual Docker CLI/server are 28.0.4/API 1.48, matching the reviewed builtin source. The old `docker info` metadata-child path is removed from this selected command profile; help/completion/flag-parse-error paths are outside it. Each subprocess has the existing 3-second capture and 64 KiB per-stream bounds; version/hash/HTTP calls and cleanup/join remain separate budgets. No hermetic dynamic-library or total-startup bound is claimed.

[Original artifact 15571852118](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46811786174/artifacts/15571852118): **111179 bytes, 120 entries**, SHA256 `1a1fdac19ce09589fb6bb819d2ea9863c3ea6da1802b6968f130be0b667eb59d`. Root and independent review checked all 66 exact source hashes, provider ZIP digest/CRC, eight reports against raw job logs, eight curl receipts, full container profiles/identities, original deadlines and separate init/CLI/removal results. The lost-init scenario correctly retains cleanup debt after exact removal; prior startup failures and their unknown cause remain historical facts.

Independent review SHA256: `273844348140713dd707ee50b33743a4a4d40b0365d1b120478e32791b85c4f1`. Root original-artifact review: `2a754f115402b4ccb041ce8d0268972e07a77b89af07c7dbd341ee5eb9981510`. Local exact-source formatting, Clippy, four units and both native-suite builds passed before publication; local compilation did not replace this original Docker result.

**Next is the six remaining journal/recovery lifecycle cases at this owner.** The accepted packet separates initial preparation authority from the later full-ID workload permit; each original absolute deadline survives recovery. It specifies acknowledged intent before Create/init-only Start/workload Start, exclusive recovery, immutable fingerprint/nonce, spent-key tombstone, lost replies and late original creation, actual CLI access denial/restoration, original process handles and unrelated/read-only witnesses. Original CLI error handling/parent-death protection is a separate implementation step. These TEST results do not establish daemon generation, production client/API/image tuple, Foundation/FMS/native bootstrap or Runtime/LMU consumer adoption. Keep Draft.

<details>
<summary>Retained original carrier checkpoint and failures at 60d4cb52</summary>

## Retained carrier checkpoint at 60d4cb52 — 2026-12-02

Source [`60d4cb52f0303b7b18cde90dc6f6e9631f7aebd7`](https://github.com/agent-teams-ai/custody-keeper/commit/60d4cb52f0303b7b18cde90dc6f6e9631f7aebd7), tree `8585e689b9797dde5c76dfe8cea71420d625d08d`, passes [original run 46808704692/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46808704692/attempts/1): **4/4 jobs, 32/32 steps, 48 cases = Guardian 36 + focused units 3 + original init 6 + host keeper 3.** The three host test functions executed all eight real-container scenarios. No failed, ignored, filtered or omitted test cases. Actual checkout `31f863d143dad7a1de22f3a5acb48f7659f487dc` has ordered parents `16cebfbb…` and `60d4cb52…` and the exact source tree.

**This qualifies the bounded live-owner carrier TEST. It does not complete the eight journal/recovery lifecycle rows, daemon-generation proof, native bootstrap or production adoption.** A separately identified Docker-info metadata-child custody gap is being corrected; it does not establish the cause of the earlier startup timeout.

| Actual scenario | Original observation |
| --- | --- |
| Positive carrier / identity | Host keeper → original Docker CLI → Tini/init → synthetic child; literal echo and independent process/image/namespace identity. Wrong binding/clock and duplicate Start refuse. |
| Bad hello / incomplete ACK | Two real containers settle with zero workload launches; the short ACK case observes the discarded actual byte. |
| Late Start | The original Start is actually delivered after the stopped attach resumes; init reports `original_deadline_refused`, launches 0. |
| External controller death | The original child pipe accepts 4096 of 16384 bytes; effect stays unknown. EOF-first cleanup settles original init and CLI. |
| Stalled frontend / attach | Original expiry 75824 is enforced at keeper stop 75825 while attach is stopped. |
| Missing original init receipt | Original expiry 77736, keeper stop 77737. Exact removal and original CLI join occur, but `cleanup_debt: true` remains because init settlement is unobserved. |
| Diagnostic write failure | Actual cleanup completes; the diagnostic failure remains visible. |

[Original artifact 15569966407](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46808704692/artifacts/15569966407): 103542 bytes, SHA256 `2cab3a6a37fabfdc333943eec46f91c6c2ddb2a28d004bf0eb031a639b178df9`. Root and an independent reviewer checked ZIP CRC, all 110 entries, all 65 source hashes, and all eight artifact reports against the original job log. Full container IDs and removal/init/CLI observations remain distinct. Actual socket peer is PID1; daemon generation remains unqualified. Independent review SHA256 `a8e4d5d31f76250b7685092015a60dfc8297cd2332dd72a6ae92fe895edf2213`; root review SHA256 `aedb6a080d58e696794809d435f7bb2637885ce3af42f4014c6c3b36fb641842`.

### Retained failures and source corrections

| Source / original run | Result and correction |
| --- | --- |
| `e771e770` / [46804630634/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46804630634/attempts/1) | **FAILED**: Guardian 36 + original unit 1 + init 6 pass; host 0/3 functions time out before preparation. [Artifact 15568325937](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46804630634/artifacts/15568325937), SHA256 `6768089d8ec9bc7fdf5372f6147b279667621fcafaaa948499992ea013537edb`, remains retained. Missing report files never prove absence. |
| `329e3588` / [46806175901/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46806175901/attempts/1) | **FAILED**: host 2/3 functions, four of eight scenarios complete; first Engine ID read times out. It fixes the independently reproduced parent-held `Command` pipe ends: unchanged production capture is RED, consumed/dropped command GREEN, same real-child 500 ms bound. [Artifact 15569086139](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46806175901/artifacts/15569086139), 67216 bytes, SHA256 `c6c52c0bf55eb5040637e1562548580326ae834f593af6a7da561362ae66addd`, 74 entries and 65 source hashes verified. |
| Current `60d4cb52` / original run above | Adds pre-cleanup original child status, actual EOF/byte counts, bounded diagnostics, exact Docker operation and pre-create bootstrap stage, plus a real timeout/join regression. No retry, three-second Docker bound, native case or owner deadline changed. The earlier first-info timeout did not recur; **its cause remains unproven**, not reclassified as transient or plugin-related. |

Exact-source local formatting, Clippy all targets/warnings denied, units 3/3, native-suite compilation, shell syntax and source preservation pass. Local receipt SHA256 `dc738363faed70597971e08a11647e2baaa9a0fdca98c7db9d4458f706d57a24`; source manifest SHA256 `6b0b3b89945a9b623bcbbab572d36e816aace480e492ed772f2e205825210136`. Docker qualification is the original hosted result, not local compilation.

Next: replace only read-only Engine ID lookup with an explicitly owned bounded Unix-socket helper; then continue immutable preparation/workload intent, exclusive process-crash recovery, lost create/Start/input replies, original CLI death, Docker access denial/restoration and exact release/isolation. Preserve both phase deadlines, the spent-attempt tombstone and each independent unknown/debt. Production client/API/image tuple, native bootstrap and consumer adoption remain pending; keep Draft.


</details>

---

## Retained native init qualification at 3a904876 — 2026-12-02

**Retained original campaign PASS at 3a904876: 4/4 jobs, 32/32 steps, 43 test cases. Keep Draft for the explicit bootstrap and production prerequisites.**

Source [`3a904876bdf3ca330d2c3d5ce6444b5ec4631000`](https://github.com/agent-teams-ai/custody-keeper/commit/3a904876bdf3ca330d2c3d5ce6444b5ec4631000), tree `6bd2ca1ce16451eeb5fb63c7f14833cf2598746d`, passed [original run 46794489528, attempt 1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46794489528/attempts/1). Actual checkout `a5aa11dc749d7b5710e5ed42bab69e3a28095acb` has ordered parents `16cebfbb…` and `3a904876…`, with the exact same tree.

| Original job | Verified result |
| --- | --- |
| [Trusted-base selection](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46794489528/job/143165073050) | FULL; exact base/head/event/checkout/tree/parents retained |
| [Guardian/workspace](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46794489528/job/143165072322) | 36 cases; formatting and Clippy pass |
| [Docker/Tini init](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46794489528/job/143165152633) | 1 short-write unit + all 6 real container cases; formatting, Clippy, retention and owned cleanup pass |
| [Final native gate](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46794489528/job/143166051380) | All selected jobs SUCCESS |

There are no failed, ignored, filtered or omitted test cases. All required original steps succeed. Rust/Cargo 1.97.1, locked dependencies and Clippy warnings-denied are recorded. Tini 0.19.0 uses source `de40ad007797e0dcd8b7126f27bb87401d224240`; runner image `20261129.29.1`, Docker 28.0.4/API 1.48.

### Corrected bounds and exact native evidence

AF_UNIX `SO_RCVBUF` does not constrain reception. The source now configures only the effective `SO_SNDBUF` setting and documents the separate frame/input/control-queue bounds, without a peer receive or total socket-memory claim. The native owner contract now records the next real host keeper → container init experiment and eight concrete journal, deadline, lost-ACK, recovery and release cases.

The original native observations retain **4096/16384 partial pipe bytes with unknown effect**, queue peak 12951 within 16384, selected output at 8192, the original deadline, EOF-first stop/wait and deliberately visible cleanup debt. TEST rescue remains explicitly `not_native_release=true`.

[Init artifact 15563895400](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46794489528/artifacts/15563895400) is 16244 bytes, 18 entries; SHA256 **`4fe6b81946f7b10f372d04d639bfa7aad68f6c11d38f16108e233dc1b9bbd93b`**. Independent review verified the downloaded ZIP hash/CRC, **all 56 tracked source-file hashes**, original binary/image/container/profile identities and raw logs. Root independently checked that review, the ZIP, all source hashes and four original log hashes.

Actual image: `sha256:fd30e1399bef79433fa5fd69ebeb2140dc96cb60ef6a9456ad3235364b437355`. Actual container: `54be23dc98bc25d0f20f83af57f4ad9fa73efbcefff6b90a248e554dcfa8d400`. Original inspection confirms uid/gid 65532, network none, no mounts, read-only root, all capabilities dropped, no-new-privileges, 128 MiB memory, 64 pids, one CPU and bounded noexec tmpfs. Original exit is 0 with no OOM; the successful removal command returns that exact original ID. No separate post-removal inspect is claimed.

Independent review SHA256: `c33a28b5b9cfc56cbfd1f140c45353fd233a0b426f321bbb695c833baa52f2d5`.

### Retained failure and remaining owner work

The preceding source `448caa1e`, [run 46793673950/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46793673950), **remains FAILED**: Rust's formatter required a multiline error constructor. Its six Docker cases passed, but the typed-source step and final gate correctly failed. Source `3a904876` applies exactly that formatter output and has its own new original run; no failure was relabeled or rerun substituted.

This qualifies the bounded **in-container TEST**. The controller currently runs inside the container; it is not a host keeper transport proof. Continue the [native owner's next keeper TEST slice](https://github.com/agent-teams-ai/custody-keeper/blob/3a904876bdf3ca330d2c3d5ce6444b5ec4631000/NATIVE-CONTRACT.md#next-keeper-test-slice--planned-not-qualified). Production client/keeper/init/image tuple, full Rust/Foundation/FMS bootstrap, required-check enforcement and Runtime/LMU consumer adoption remain open. The verified maintainer exception removes only separate review, not these requirements.

<details>
<summary>Earlier actual campaigns and retained initial source description</summary>

## Retained native TEST qualification at e696ac43 — 2026-12-02

**Original hosted campaign PASS. Keep Draft for the remaining bootstrap and production work.**

Published source: **[`e696ac43fdb99ae42e99d2c5a08148ffd1a150dc`](https://github.com/agent-teams-ai/custody-keeper/commit/e696ac43fdb99ae42e99d2c5a08148ffd1a150dc)**; tree **`0a77e10b328d5097068a58dba6c1596ca3af4c49`**. Original [run 46787294872, attempt 1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46787294872) completed SUCCESS at 01:29:22 UTC. All four original jobs and every original step succeeded, including evidence retention and the final gate.

| Original job / scope | Actual result |
| --- | --- |
| [Trusted-base selection](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46787294872/job/143140446352) | FULL: the exact base has no selector; actual checkout identity and both parents recorded |
| [Guardian](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46787294872/job/143140446871) | 18 library/binary + 11 process regression + 7 negotiated cases |
| [Native init under Docker/Tini](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46787294872/job/143140517487) | 1 short-write unit + all 6 real container cases; formatting and Clippy also pass |
| [Always-evaluated final gate](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46787294872/job/143141461454) | Original Guardian, selection and selected init job all SUCCESS |

Total: **43 test cases; zero failed, ignored or filtered cases.** The six container cases took 1.91 seconds; this is test execution time, not a product performance benchmark.

### Source and native observations

Actual PR test merge `0a478cbca7af6340be754218ac8b15d92fa459fd` has ordered parents `16cebfbb…` and `e696ac43…`, and the exact reviewed tree above. Both original native logs report that checkout/tree. The canonical source author/committer were verified before the ordinary leased fast-forward. No main/protection settings changed.

Actual toolchain: Rust 1.97.1, Cargo 1.97.1, upstream Tini 0.19.0 at `de40ad007797e0dcd8b7126f27bb87401d224240`, Ubuntu runner image `20261122.23.1`. Docker resolved base `ubuntu@sha256:562111b88caa79c71391c0c4d3c2114a7d5c35915c20561fd893cb1e07929e6b` and built image `sha256:a5ed08269b6d0ebee57ffa191b5fdc7f7e8f5c300bc2b456c51cfd6d0a3690b4`.

Original logs independently show 4096 of 16384 input bytes accepted by the kernel pipe with effect outcome still unknown; a control-queue peak of 12951 within 16384 bytes; exactly 8192 selected stdout bytes under the bound; retained original lifetime; EOF-first root exit and original wait; and the deliberately insufficient controller-loss cleanup budget preserving `cleanup_debt:true`, `root_reaped:false`, `group_gone:false`. TEST rescue remains separate from owner cleanup. The successful container step includes its owned cleanup trap; exit or an old terminal bit is not substituted for release.

### Retained evidence and review

- [Init artifact 15559902250](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46787294872/artifacts/15559902250), 16248 bytes; uploader/metadata SHA256 `fa6a3c2ce978625a94191deddb440c0ab914c0fe62ca40361d893fe5d0eaabaf`.
- [Guardian artifact 15560018476](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46787294872/artifacts/15560018476), 10834 bytes; uploader/metadata SHA256 `d7e35bc56e731c17a69cdf98d03f60a5bf7c9b4b84019d2cd945f82e91b1da97`.
- Selection artifact `15559377578` binds the exact base/head, checkout/tree/parents, event and FULL reason. Its uploader/metadata SHA256 is `ba1ed5f9cfd753b972c1fec081a3d9cd64c4b4edf3c94a7fbd555a0da312feab`.
- Independent final source/workflow review SHA256 `04d7fa28f03109e9e72f8f0e57fbdcd9086a00c1051dabe4a9595b83a11f4c4a`. Its checkout-subject finding was fixed before publication. Local six-event/subject checks, seven selector discriminators and 48 final-gate combinations remain separately scoped evidence.
- The original Guardian job, all 33 historical oracle files, Cargo lock and toolchain were preserved. Original raw hosted logs and job/step/source metadata were read and checked. The original init ZIP was independently downloaded, rehashed and CRC-checked. All **56 source-file hashes** match the exact published source. Original before/final inspection and removal records bind the same container `8692f6bc940fb20bbcd1da3f15086865cc19e88d750619cdec4552e9e2b21580`: uid/gid 65532, network none, read-only root, all capabilities dropped, no-new-privileges, 128 MiB memory, 64 pids, one CPU and bounded tmpfs; original exit 0, no OOM, and owned removal confirmed. Independent artifact-review SHA256: `b883b876fb86441d0dfbad8f76a994b623ed7e63b8d35f1cce8106e6d8156c09`.

This closes the declared bounded init **TEST E2E**. Next native owner work is the [keeper Docker/journal/deadline/recovery slice and exact client/artifact tuple](https://github.com/agent-teams-ai/custody-keeper/blob/e696ac43fdb99ae42e99d2c5a08148ffd1a150dc/NATIVE-CONTRACT.md#init-development-acceptance-and-next-production-slice). Native Rust/Foundation/FMS bootstrap, required-check enforcement, production release and Runtime/LMU consumer adoption are still unfinished. The maintainer exception removes only the separate review requirement.

---

## Original native purpose and changes

Flush negotiated hello before Guardian custody opens; immutable version; reject missing/unsupported/oversized/repeated/drifting messages before dispatch. Preserve physical ownership/existing ports on lost-ack recovery. Seven real-process cases+ack-failure unit check observe Linux PID/start/image and parent/descendant settlement. Rust1.97.1 native/offline-export gates, canonical first-install caller, runner-context/rustfmt corrections retained;33 historical oracle files/attribution/Cargo lock unchanged.

## Retained Guardian qualification at bf34ef0e

[Run46306072426/1](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46306072426), [job141481567697](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46306072426/job/141481567697), completed2026-11-29T20:24:56Z: fmt/Clippy,18 library/binary+11 Guardian+7 negotiated process tests PASS;0 failed/ignored/filtered; source-clean/no unresolved journal PASS.
Source `bf34ef0e470283983db1c8ed9b4eb07a507b634e`; tree `806e9eadb75c1638c27113a24cf59c9718e48b18`; checkout `a3ae55cc5646095d1b524c8eabcd1a1e63a7d8ea`, same tree.
44 source hashes, ZIP CRC/SHA, log/job binding independently verified. [Artifact15327654635](https://github.com/agent-teams-ai/custody-keeper/actions/runs/46306072426/artifacts/15327654635) SHA256 `e4cfb0fd8085bb15cfd78495cba6b934a94d98fec4217d6335b58c2c894873d3`.
Independent native-source/hosted-binding review: development fixture PASS at exact bf34; review SHA256 `fd9812fe5d298cc27e17a6ba3ae684a0c0867fd6443e25cbbd89771f554050e1`. Earlier failures retained.

## Required bootstrap and remaining scope

Draft: FMS1.1/quality coverage/Rust admission unfinished; `unsupported_stack_pending`.
2026-12-02 observation: public; [ruleset28503301](https://github.com/agent-teams-ai/custody-keeper/rules/28503301) active main, maintainer review/resolved threads, team20957627 always. Only separate-review exception; source/CI/bootstrap/admission required. No required-status-check rule; native enforcement pending.
Historical2026-11-29: private Rulesets API refused; authenticated [settings](https://github.com/agent-teams-ai/custody-keeper/settings/rules) showed no rulesets, enforcement needs Team. No visibility/protection change; first identity installation cannot protect itself.
Owner scope: init/keeper lifecycle/deadlines/recovery, client/artifact/image bindings, Docker/Tini, Runtime/LMU adoption. Original36 tests cover Linux fixture only; immutable provenance/original-run facts retained.

## Retained automated summary of the initial source

The block below was generated for `648934bd`; the current qualification is recorded above.

<!-- This is an auto-generated description by cubic. -->
---
## Summary by cubic
Establishes the negotiated native custody recovery fixture: a versioned handshake with flushed acknowledgement must complete before the existing Guardian opens custody state. Seven real-process negotiation scenarios plus acknowledgement write/flush failures reject missing, unsupported, oversized, late, or drifting messages before dispatch.

**Scope**
- Adds the packed TypeScript client qualification, closed Node document custody fixture, and extension-foundation signed content, and exports the exact native Node development assets for relocation.
- Pins the Runtime PostgreSQL/native development join to immutable Runtime B2 and adds a Keeper-owned Rust source facts observer connecting bounded source facts to the unchanged public FMS kernel.

Development fixture; Rust admission remains `unsupported_stack_pending`; production keeper/init and Runtime adoption are follow-on work.

<sup>Written for commit d5e920755b363bc772ac87b1106296a0523d6fbf. Summary will update on new commits.</sup>

<a href="https://cubic.dev/pr/agent-teams-ai/custody-keeper/pull/1?utm_source=github" target="_blank" rel="noopener noreferrer" data-no-image-dialog="true"><picture><source media="(prefers-color-scheme: dark)" srcset="https://www.cubic.dev/buttons/review-in-cubic-dark.svg"><source media="(prefers-color-scheme: light)" srcset="https://www.cubic.dev/buttons/review-in-cubic-light.svg"><img alt="View guided diff" src="https://www.cubic.dev/buttons/review-in-cubic-light.svg"></picture></a> <a href="https://www.cubic.dev/action/auto-fix/pr/agent-teams-ai/custody-keeper/1?returnTo=https%3A%2F%2Fgithub.com%2Fagent-teams-ai%2Fcustody-keeper%2Fpull%2F1&source=description" target="_blank" rel="noopener noreferrer" data-no-image-dialog="true"><picture><source media="(prefers-color-scheme: dark)" srcset="https://www.cubic.dev/buttons/turn-on-auto-fix-dark.svg"><source media="(prefers-color-scheme: light)" srcset="https://www.cubic.dev/buttons/turn-on-auto-fix-light.svg"><img alt="Turn on auto-fix" src="https://www.cubic.dev/buttons/turn-on-auto-fix-light.svg"></picture></a>

<!-- End of auto-generated description by cubic. -->

</details>


</details>

