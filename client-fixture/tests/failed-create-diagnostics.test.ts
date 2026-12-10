import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdir, mkdtemp, readFile, rename, rm, symlink, writeFile } from 'node:fs/promises';
import { realpathSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test, type TestContext } from 'node:test';
import { ProcessRuntimeError, type ProcessExecutor, type ProcessRunResult, type Request } from 'node-or-bun';
import { coldCreateEligibility, observeFailedCreateEvents } from '../tools/failed-create-diagnostics.ts';

// Literal reports and controlled executor replies test this observation boundary.
// These tests execute no Docker command and claim no native or daemon progress.
const facts: ProcessRunResult['facts'] = { initiatingCause: 'exit', completionRequestedBeforeExitObservation: false,
  observedExit: { exitCode: 0, signal: null }, lateFailureCodes: [], outputBounded: true, incompleteCustody: false };
const result = (stdout: string): ProcessRunResult => ({ stdout, stderr: '', exitCode: 0, signal: null, facts });

async function fixture(t: TestContext, elapsed = 8000) {
  const evidenceRoot = await mkdtemp(join(tmpdir(), 'custody-create-diagnostic-'));
  t.after(async () => { await rm(evidenceRoot, { recursive: true, force: true }); });
  const root = join(evidenceRoot, 'ts-node-positive');
  await mkdir(join(root, 'docker-config'), { recursive: true, mode: 0o700 });
  const input = { evidenceRoot, nativeStartedAt: Date.now() - 10000, docker: realpathSync(process.execPath),
    endpoint: 'unix:///var/run/docker.sock', imageId: `sha256:${'a'.repeat(64)}` };
  const nonce = 'b'.repeat(32), fingerprint = 'c'.repeat(64), name = `custody-test-${nonce}`;
  const daemon = { endpoint: 'unix:///run/docker.sock', engine_id: 'controlled-observation', peer: { boot_id: 'controlled-boot' } };
  const report = { kind: 'host_keeper_test_observation', scope: 'journal-test', attempt: 'ts-node-positive',
    create_outcome: 'unknown', cleanup_debt: true, error_kind: 'TimedOut', daemon,
    error: `docker_command ["create", "controlled"]: ${JSON.stringify({ reason: 'original_cli_deadline', elapsed_ms: elapsed,
      original_child_joined: true, original_handle: 'child_self_pidfd_before_exec' })}`,
    create_intent: { target: daemon, relay: null, fingerprint,
      spec: { schema: 'keeper-test-create-v1', attempt: 'ts-node-positive', nonce, name, image_id: input.imageId } } };
  const path = join(root, 'report.json');
  await writeFile(path, JSON.stringify(report), { mode: 0o600 });
  await writeFile(join(root, 'config.json'), JSON.stringify({ attempt: 'ts-node-positive', mode: 'node_document',
    docker: input.docker, endpoint: input.endpoint, image: input.imageId, evidence: root }), { mode: 0o600 });
  const time = Date.now() - 1000;
  const event = { type: 'container', action: 'create', id: 'd'.repeat(64), name, image: input.imageId,
    attempt: 'ts-node-positive', nonce, fingerprint, time: Math.floor(time / 1000), timeNano: String(BigInt(time) * 1000000n) };
  return { root, path, input, event };
}

test('failed-create observation sends one bounded read-only query and keeps generation/progress unknown', async t => {
  const f = await fixture(t, 8001), requests: Request[] = [], saved: Readonly<Record<string, unknown>>[] = [];
  const executor: ProcessExecutor = { run: async request => { requests.push(request); return result(`${JSON.stringify(f.event)}\n`); } };
  await observeFailedCreateEvents(f.input, executor, value => saved.push(value));
  assert.equal(requests.length, 1); const request = requests[0]; assert.ok(request);
  assert.equal(request.command, f.input.docker); assert.equal(request.timeoutMs, 3000);
  assert.equal(request.maxCaptureBytesTotal, 65536); assert.equal(request.strictUtf8, true);
  assert.deepEqual(request.environment, { PATH: '/usr/bin:/bin' });
  assert.deepEqual(request.args.slice(0, 5), ['--host', f.input.endpoint, '--config', join(f.root, 'docker-config'), 'events']);
  for (const filter of ['type=container', 'event=create', `container=${f.event.name}`, `label=custody.test.attempt=${f.event.attempt}`,
    `label=custody.test.nonce=${f.event.nonce}`, `label=custody.test.create=${f.event.fingerprint}`]) assert.ok(request.args.includes(filter));
  const record = saved[0]; assert.ok(record);
  assert.equal(record.originalObservedCliElapsedMs, 8001);
  assert.deepEqual(record.matchingObservedEvents, [f.event]); assert.equal(record.rejectedEventCount, 0);
  assert.equal(record.generationQualified, false); assert.equal(record.originalDaemonProgress, 'unknown');
  assert.equal(record.originalRelease, 'unknown'); assert.equal(record.originalCleanupDebt, true); assert.equal(record.rawOutputRetained, false);
  const source = { repository: 'fixture-only', run: '1', attempt: '1' }, zipSha = 'e'.repeat(64);
  await writeFile(join(f.input.evidenceRoot, 'failed-create-events.json'), JSON.stringify(record), { mode: 0o600 });
  await writeFile(join(f.input.evidenceRoot, 'failure.json'), JSON.stringify({ status: 'failed', packageOnly: false,
    error: 'native-execute: not ok 1 - t08 actual confined Node' }), { mode: 0o600 });
  await writeFile(join(f.input.evidenceRoot, 'export-input.json'), JSON.stringify({ artifactId: '1', externalZipSha256: zipSha,
    manifest: { schema: 'closed-native-development-export-v1', productionArtifact: false, source,
      tuple: { imageId: f.input.imageId } } }), { mode: 0o600 });
  assert.equal(coldCreateEligibility(f.input.evidenceRoot, '1', zipSha, source).eligible, true);
  assert.equal(coldCreateEligibility(f.input.evidenceRoot, '2', zipSha, source).status, 'NOT_EXECUTED');
  assert.equal(coldCreateEligibility(f.input.evidenceRoot, '1', zipSha, { ...source, attempt: '2' }).status, 'NOT_EXECUTED');
  const originalReport = await readFile(f.path, 'utf8');
  // Keep both digests and elapsed fields consistent: refusal must come from
  // the current cap, not from an unrelated report/diagnostic mismatch.
  for (const elapsed of [3000, 3001, 7999]) {
    const report = JSON.parse(originalReport) as Record<string, unknown>;
    report.error = `docker_command ["create", "controlled"]: ${JSON.stringify({ reason: 'original_cli_deadline', elapsed_ms: elapsed,
      original_child_joined: true, original_handle: 'child_self_pidfd_before_exec' })}`;
    const changed = JSON.stringify(report);
    await writeFile(f.path, changed);
    await writeFile(join(f.input.evidenceRoot, 'failed-create-events.json'), JSON.stringify({ ...record,
      originalReportSha256: createHash('sha256').update(changed).digest('hex'), originalObservedCliElapsedMs: elapsed }));
    assert.equal(coldCreateEligibility(f.input.evidenceRoot, '1', zipSha, source).status, 'NOT_EXECUTED', String(elapsed));
    let calls = 0;
    const rejected: Readonly<Record<string, unknown>>[] = [];
    await observeFailedCreateEvents(f.input, { run: async () => { calls += 1; return result(''); } }, value => rejected.push(value));
    assert.equal(calls, 0); assert.equal(rejected[0]?.selectorStage, 'original_failure');
    assert.equal(rejected[0]?.status, 'candidate_unavailable');
  }
  await writeFile(join(f.input.evidenceRoot, 'failed-create-events.json'), JSON.stringify(record));
  await writeFile(f.path, originalReport + '\n');
  assert.equal(coldCreateEligibility(f.input.evidenceRoot, '1', zipSha, source).status, 'NOT_EXECUTED');
  await rm(f.path);
  assert.equal(coldCreateEligibility(f.input.evidenceRoot, '1', zipSha, source).status, 'NOT_EXECUTED');
});

test('retained source caps, symlinks, binding mismatch and missing post-cleanup config refuse before a query', async t => {
  for (const mutation of ['oversized', 'utf8', 'symlink', 'parent-symlink', 'evidence-symlink', 'config-binding', 'image', 'missing-config'] as const) {
    const f = await fixture(t), saved: Readonly<Record<string, unknown>>[] = []; let calls = 0;
    if (mutation === 'oversized') await writeFile(f.path, Buffer.alloc(65537, 0x20));
    if (mutation === 'utf8') await writeFile(f.path, Buffer.from([0xff]));
    if (mutation === 'symlink') {
      const target = join(f.root, 'retained-report.json'); await writeFile(target, await readFile(f.path));
      await rm(f.path); await symlink(target, f.path);
    }
    if (mutation === 'parent-symlink') {
      const retained = `${f.root}-retained`; await rename(f.root, retained); await symlink(retained, f.root);
    }
    if (mutation === 'evidence-symlink') {
      const retained = f.input.evidenceRoot; f.input.evidenceRoot = join(retained, 'alias'); await symlink(retained, f.input.evidenceRoot);
    }
    if (mutation === 'config-binding') {
      const path = join(f.root, 'config.json'), config = JSON.parse(await readFile(path, 'utf8')) as Record<string, unknown>;
      await writeFile(path, JSON.stringify({ ...config, evidence: `${f.root}-different` }));
    }
    if (mutation === 'image') f.input.imageId = `sha256:${'e'.repeat(64)}`;
    if (mutation === 'missing-config') await rm(join(f.root, 'docker-config'), { recursive: true });
    await observeFailedCreateEvents(f.input, { run: async () => { calls += 1; return result(''); } }, value => saved.push(value));
    assert.equal(calls, 0, mutation); assert.equal(saved[0]?.commandRequested, false, mutation);
    assert.equal(saved[0]?.status, 'candidate_unavailable', mutation);
    if (mutation === 'parent-symlink') assert.equal(saved[0]?.selectorStage, 'directories');
    if (mutation === 'oversized') assert.equal(saved[0]?.selectorStage, 'report');
  }
});

test('event scope is checked locally and unmatched attributes or incomplete output never become progress', async t => {
  const f = await fixture(t), saved: Readonly<Record<string, unknown>>[] = [];
  const unmatched = [{ ...f.event, nonce: 'foreign-nonce' }, { ...f.event, name: 'foreign-name' },
    { ...f.event, fingerprint: 'foreign-fingerprint' }, { ...f.event, image: 'foreign-image' },
    { ...f.event, time: 1, timeNano: '1000000000' }, { ...f.event, time: f.event.time + 1 },
    { ...f.event, privateAttribute: 'must-not-be-retained' }];
  const replies = [result([f.event, ...unmatched].map(value => JSON.stringify(value)).join('\n')), result(''),
    result(Buffer.alloc(65537, 0x20).toString()), result(Array.from({ length: 17 }, () => JSON.stringify(f.event)).join('\n'))];
  for (const reply of replies) await observeFailedCreateEvents(f.input, { run: async () => reply }, value => saved.push(value));
  assert.equal(saved[0]?.rejectedEventCount, unmatched.length); assert.deepEqual(saved[0]?.matchingObservedEvents, [f.event]);
  assert.ok(!JSON.stringify(saved).includes('foreign-')); assert.ok(!JSON.stringify(saved).includes('must-not-be-retained'));
  assert.equal(saved[1]?.emptyEventStream, true); assert.deepEqual(saved[1]?.matchingObservedEvents, []);
  assert.equal(saved[2]?.status, 'event_stream_refused'); assert.equal(saved[3]?.status, 'event_stream_refused');
  for (const record of saved) { assert.equal(record.originalDaemonProgress, 'unknown'); assert.equal(record.originalRelease, 'unknown'); }
});

test('command and evidence failures preserve the original qualification exception', async t => {
  const f = await fixture(t), original = new Error('original qualification failure'), saved: Readonly<Record<string, unknown>>[] = [];
  const failure = new ProcessRuntimeError('timeout', 'private-error-not-retained',
    { output: { stdout: 'private-output-not-retained', stderr: 'private-stderr-not-retained' }, facts: { incompleteCustody: true } });
  await assert.rejects(async () => {
    try { throw original; }
    finally {
      await observeFailedCreateEvents(f.input, { run: async () => { throw failure; } }, value => {
        saved.push(value); throw new Error('evidence write failed');
      });
    }
  }, error => error === original);
  assert.equal(saved[0]?.commandErrorCode, 'timeout'); assert.equal(saved[0]?.originalDaemonProgress, 'unknown');
  assert.ok(!JSON.stringify(saved).includes('private-'));
});
