import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { chmod, mkdtemp, readFile, readdir, rm, symlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test, type TestContext } from 'node:test';
import { awaitOriginalDevelopmentClose, observeOriginalDevelopmentFixture, prepareDevelopmentFixture } from '@custody-fixture/client/development-support';
import type { DevelopmentFixture, PrepareDevelopmentFixtureOptions } from '@custody-fixture/client/development-support';
import { FIXTURE_PROFILE } from '@custody-fixture/contract';
import type { BootstrapClose, DispatchPermit, FixtureArtifact, FixtureController, JsonObject, Prepared } from '@custody-fixture/contract';

// Controlled handles and literal reports test this filesystem/observation boundary.
// They do not claim native execution; packed consumers retain that hosted gate.
const imageId = `sha256:${'a'.repeat(64)}`;
const artifact: FixtureArtifact = { kind: 'native-development-fixture', protocolVersion: 1,
  profile: FIXTURE_PROFILE, imageId, keeper: { path: '/unused/keeper', sha256: 'b'.repeat(64) },
  init: { path: '/unused/init', sha256: 'c'.repeat(64) } };
const close: BootstrapClose = { exitCode: 1, signal: null, spawnError: null,
  stdoutEof: false, stderrEof: true, controlEof: true, controlFault: null,
  stdoutBytes: 0, stderrBytes: 0, diagnostics: 'controlled original close' };
const forbidden = (): never => { throw new Error('observation_must_not_perform_client_actions'); };
function controller(fixture: DevelopmentFixture, closed = Promise.resolve(close)): FixtureController {
  return { reference: { attempt: fixture.name, purpose: 'synthetic-workload', evidenceRoot: fixture.root,
    configurationPath: fixture.configurationPath, configurationSha256: fixture.configurationSha256, mode: 'create_new' },
    get connected() { return forbidden(); }, get prepared() { return forbidden(); }, closed,
    nextEvent: forbidden, dispatch: forbidden, write: forbidden, query: forbidden, stop: forbidden,
    disconnect: forbidden, crashBootstrapForTest: forbidden };
}
async function parent(t: TestContext): Promise<string> {
  const path = await mkdtemp(join(tmpdir(), 'custody-development-boundary-'));
  await chmod(path, 0o700);
  t.after(async () => { await rm(path, { recursive: true, force: true }); });
  return path;
}
function options(evidenceRoot: string): PrepareDevelopmentFixtureOptions {
  return { selection: 'development-fixture', evidenceRoot, name: 'original-test', artifact,
    docker: '/unused/docker', curl: '/unused/curl', endpoint: 'unix:///unused/test.sock', mode: 'echo' };
}
async function observed(t: TestContext) {
  const fixture = await prepareDevelopmentFixture(options(await parent(t)));
  const clock = { clock: 'CLOCK_MONOTONIC' as const, boot_id: '11111111-2222-3333-4444-555555555555', time_namespace: 'time:[424242]' };
  const prepared: Prepared = { kind: 'prepared', protocol_version: 1, clock: clock.clock, time_namespace: clock.time_namespace,
    clock_observation: { ...clock, observed_ms: 1000 }, init_pid: 7, keeper_pid: 101, attach_cli_pid: 102,
    binding: { daemon: { endpoint: 'unix:///unused/test.sock', engine_id: 'controlled-native-observer',
      peer: { boot_id: clock.boot_id, socket_device: 1, socket_inode: 2, pid: 103, uid: 1000, process_birth: '42' } },
      container_id: 'd'.repeat(64), image_id: imageId, init_program: ['/unused/init'], profile: FIXTURE_PROFILE,
      nonce: 'e'.repeat(32), create_fingerprint: 'f'.repeat(64) } };
  const permit: DispatchPermit = { attempt: fixture.name, purpose: 'synthetic-workload', binding: prepared.binding,
    deadline: { ...clock, expires_ms: 2000 } };
  const init: JsonObject = { kind: 'native_init_observation', attempt: fixture.name, purpose: 'synthetic-workload',
    init_pid: 7, child_pid: 8, launches: 1, absolute_deadline: permit.deadline as unknown as JsonObject,
    root_reaped: false, group_gone: false, stdin_closed: true, root_exit_code: null, root_exit_signal: null,
    cleanup_debt: true, output_delivery_incomplete: true,
    writes: [{ request_id: 'original-write', requested_bytes: 8, pipe_written_bytes: 3, outcome: 'partial', effect_outcome: 'unknown' }] };
  const report = (overrides: JsonObject = {}): JsonObject => ({ kind: 'host_keeper_test_observation', scope: 'live-owner-journal-test',
    purpose: 'synthetic-workload', attempt: fixture.name, binding: prepared.binding as unknown as JsonObject,
    keeper_pid: 101, init_pid: 7, container_id: prepared.binding.container_id, image_id: imageId, time_namespace: clock.time_namespace,
    accepted_deadline: null, start_frames_queued: 1, write_frames_queued: 1, init_observation: init,
    latest_observation: { ...init, cleanup_debt: false, output_delivery_incomplete: false },
    release: { cleanup_debt: true, exact_removal_acknowledged: false, original_absent_from_exact_id_listing: false,
      attach_cli_joined: false, attach_cli_pid: 102, attach_cli_exit_code: null, init_settled: false },
    terminal_journal_acknowledged: false, ...overrides });
  const path = join(fixture.root, 'report.json');
  const write = async (value: JsonObject) => { await writeFile(path, `${JSON.stringify(value)}\n`, { mode: 0o600 }); };
  await write(report());
  return { fixture, prepared, permit, client: controller(fixture), init, report, path, write };
}

test('development preparation refuses before acquisition and snapshots exact configuration inputs', async t => {
  const root = await parent(t), input = options(root);
  await assert.rejects(prepareDevelopmentFixture({ ...input, selection: 'production' }), /production_fixture_selection_refused/u);
  await assert.rejects(prepareDevelopmentFixture({ ...input, name: '../escape' }), /attempt_key_required/u);
  await assert.rejects(prepareDevelopmentFixture({ ...input, mode: 'unselected' } as unknown as PrepareDevelopmentFixtureOptions), /closed_development_mode_required/u);
  assert.deepEqual(await readdir(root), []);
  const mutable = { ...input, artifact: { ...artifact } };
  const creating = prepareDevelopmentFixture(mutable);
  mutable.artifact = { ...artifact, imageId: `sha256:${'0'.repeat(64)}` };
  const fixture = await creating, bytes = await readFile(fixture.configurationPath);
  assert.equal(fixture.artifact.imageId, imageId);
  assert.equal(fixture.configurationSha256, createHash('sha256').update(bytes).digest('hex'));
  assert.deepEqual(JSON.parse(bytes.toString('utf8')), fixture.config);
  assert.equal(fixture.options.mode, 'create_new');
  assert.equal(Object.isFrozen(fixture.options), true);
});

test('original observation retains failure, unknown effects and separate final/latest facts without client actions', async t => {
  const f = await observed(t);
  assert.strictEqual(await awaitOriginalDevelopmentClose(f.client), close);
  const result = await observeOriginalDevelopmentFixture(f);
  assert.equal(result.schema, 'keeper-development-observation-v1');
  assert.strictEqual(result.close, close);
  assert.equal(result.acceptedDeadline, null, 'a supplied permit does not prove native acceptance');
  assert.equal(result.finalInit?.rootReaped, false);
  assert.equal(result.finalInit?.cleanupDebt, true);
  assert.equal(result.finalInit?.outputDeliveryIncomplete, true);
  assert.deepEqual(result.finalInit?.writes, [{ requestId: 'original-write', requestedBytes: 8,
    pipeWrittenBytes: 3, outcome: 'partial', effectOutcome: 'unknown' }]);
  assert.equal(result.latestInit?.cleanupDebt, false);
  assert.equal(result.release.exactRemovalAcknowledged, false);
  assert.equal(result.release.attachCliExitCode, null);
  assert.equal(result.terminalJournalAcknowledged, false);
  await f.write(f.report({ init_observation: null }));
  const noFinal = await observeOriginalDevelopmentFixture(f);
  assert.equal(noFinal.finalInit, null);
  assert.equal(noFinal.latestInit?.launches, 1, 'latest cannot substitute for absent final evidence');
});

test('observation correlates the original reference, permit and report even without an accepted deadline', async t => {
  const f = await observed(t);
  await assert.rejects(observeOriginalDevelopmentFixture({ ...f,
    client: controller({ ...f.fixture, name: 'other-attempt' }) }), /original_client_reference_mismatch/u);
  await assert.rejects(observeOriginalDevelopmentFixture({ ...f, permit: { ...f.permit,
    binding: { ...f.permit.binding, container_id: '0'.repeat(64) } } }), /original_permit_binding_mismatch/u);
  await assert.rejects(observeOriginalDevelopmentFixture({ ...f, permit: { ...f.permit, attempt: 'other-attempt' } }), /original_permit_attempt_mismatch/u);
  await f.write(f.report({ binding: { ...f.prepared.binding, container_id: '0'.repeat(64) } as unknown as JsonObject }));
  await assert.rejects(observeOriginalDevelopmentFixture(f), /original_report_binding_mismatch/u);
  await f.write(f.report({ accepted_deadline: { ...f.permit.deadline, expires_ms: 2001 } }));
  await assert.rejects(observeOriginalDevelopmentFixture(f), /original_report_deadline_mismatch/u);
  await f.write(f.report({ init_observation: { ...f.init, writes: [{ request_id: 'original-write', requested_bytes: 8,
    pipe_written_bytes: 3, outcome: 'partial', effect_outcome: 'completed' }] } }));
  await assert.rejects(observeOriginalDevelopmentFixture(f), /native_write_effect_must_remain_unknown/u);
});

test('original report reads refuse oversized bytes, invalid UTF-8 and symlinks', async t => {
  const f = await observed(t);
  await writeFile(f.path, Buffer.alloc(65537, 32));
  await assert.rejects(observeOriginalDevelopmentFixture(f), /bounded_original_report_required/u);
  await writeFile(f.path, Buffer.from([0xc3, 0x28]));
  await assert.rejects(observeOriginalDevelopmentFixture(f), { code: 'ERR_ENCODING_INVALID_ENCODED_DATA' });
  const target = join(f.fixture.root, 'other-report.json');
  await writeFile(target, JSON.stringify(f.report()));
  await rm(f.path);
  await symlink(target, f.path);
  await assert.rejects(observeOriginalDevelopmentFixture(f), { code: 'ELOOP' });
  assert.equal(await readFile(target, 'utf8'), JSON.stringify(f.report()));
});
