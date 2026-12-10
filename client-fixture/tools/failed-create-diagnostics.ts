import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { closeSync, constants, fstatSync, lstatSync, openSync, readSync, realpathSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isProcessRuntimeError, type ProcessExecutor } from 'node-or-bun';

const LIMIT = 65536;
const CURRENT_NORMAL_CREATE_CAPTURE_MS = 8000;
const ATTEMPT = 'ts-node-positive';
const FORMAT = '{"type":{{json .Type}},"action":{{json .Action}},"id":{{json .Actor.ID}},' +
  '"name":{{json (index .Actor.Attributes "name")}},"image":{{json (index .Actor.Attributes "image")}},' +
  '"attempt":{{json (index .Actor.Attributes "custody.test.attempt")}},' +
  '"nonce":{{json (index .Actor.Attributes "custody.test.nonce")}},' +
  '"fingerprint":{{json (index .Actor.Attributes "custody.test.create")}},"time":{{.Time}},"timeNano":"{{.TimeNano}}"}';

function object(value: unknown): Record<string, unknown> {
  assert.ok(value !== null && typeof value === 'object' && !Array.isArray(value));
  return value as Record<string, unknown>;
}

function privateDirectory(path: string): void {
  const directory = lstatSync(path);
  assert.equal(realpathSync(path), path);
  assert.ok(directory.isDirectory() && directory.uid === process.getuid?.() && (directory.mode & 0o077) === 0);
}

/** Read only the retained regular report/config; a FIFO or changed file refuses. */
function document(path: string) {
  const descriptor = openSync(path, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK);
  try {
    const before = fstatSync(descriptor, { bigint: true }), uid = process.getuid?.();
    assert.ok(before.isFile() && before.size > 0n && before.size <= BigInt(LIMIT) && before.nlink === 1n);
    assert.ok(uid !== undefined && before.uid === BigInt(uid));
    const bytes = Buffer.alloc(Number(before.size) + 1);
    const count = readSync(descriptor, bytes, 0, bytes.length, 0);
    const after = fstatSync(descriptor, { bigint: true });
    assert.equal(count, Number(before.size));
    for (const key of ['dev', 'ino', 'size', 'mtimeNs', 'ctimeNs'] as const) assert.equal(after[key], before[key]);
    const original = bytes.subarray(0, count);
    return { value: object(JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(original))),
      sha256: createHash('sha256').update(original).digest('hex') };
  } finally { closeSync(descriptor); }
}

interface Input {
  readonly evidenceRoot: string;
  readonly nativeStartedAt: number;
  readonly docker: string;
  readonly endpoint: string;
  readonly imageId: string;
}

/** Failure-only observations after existing cleanup; never an original-effect receipt. */
export async function observeFailedCreateEvents(input: Input, executor: ProcessExecutor,
  save: (record: Readonly<Record<string, unknown>>) => void): Promise<void> {
  const { evidenceRoot, nativeStartedAt, docker, endpoint, imageId } = input;
  const record: Record<string, unknown> = { schema: 'keeper-failed-create-diagnostic-v1', diagnosticOnly: true,
    generationQualified: false, originalDaemonProgress: 'unknown', originalRelease: 'unknown',
    rawOutputRetained: false, commandRequested: false, status: 'candidate_unavailable', selectorStage: 'directories' };
  try {
    const root = join(evidenceRoot, ATTEMPT);
    privateDirectory(evidenceRoot); privateDirectory(root);
    record.selectorStage = 'report';
    const report = document(join(root, 'report.json')), configuration = document(join(root, 'config.json'));
    const value = report.value, config = configuration.value;
    record.selectorStage = 'original_failure';
    assert.equal(value.kind, 'host_keeper_test_observation'); assert.equal(value.scope, 'journal-test');
    assert.equal(value.attempt, ATTEMPT); assert.equal(value.create_outcome, 'unknown');
    assert.equal(value.cleanup_debt, true); assert.equal(value.error_kind, 'TimedOut');
    assert.ok(typeof value.error === 'string' && value.error.startsWith('docker_command ["create", '));
    const separator = value.error.indexOf(']: '); assert.ok(separator > 0);
    const failure = object(JSON.parse(value.error.slice(separator + 3)));
    assert.equal(failure.reason, 'original_cli_deadline');
    // Qualify only this source's full normal Create window. Polling can overshoot
    // the cap; a shorter preparation expiry or control loss is not this sample.
    const elapsed = failure.elapsed_ms;
    assert.ok(typeof elapsed === 'number' && Number.isSafeInteger(elapsed) && elapsed >= CURRENT_NORMAL_CREATE_CAPTURE_MS);
    assert.equal(failure.original_child_joined, true);
    assert.equal(failure.original_handle, 'child_self_pidfd_before_exec');
    record.selectorStage = 'intent';
    const intent = object(value.create_intent), spec = object(intent.spec), daemon = object(value.daemon);
    assert.equal(JSON.stringify(intent.target), JSON.stringify(daemon)); assert.equal(intent.relay, null);
    assert.equal(spec.schema, 'keeper-test-create-v1'); assert.equal(spec.attempt, ATTEMPT);
    assert.ok(typeof spec.nonce === 'string' && /^[a-f0-9]{32}$/u.test(spec.nonce));
    assert.equal(spec.name, `custody-test-${spec.nonce}`);
    assert.ok(typeof intent.fingerprint === 'string' && /^[a-f0-9]{64}$/u.test(intent.fingerprint));
    assert.match(imageId, /^sha256:[a-f0-9]{64}$/u); assert.equal(spec.image_id, imageId);
    record.selectorStage = 'config';
    assert.equal(config.evidence, root); assert.equal(config.attempt, ATTEMPT);
    assert.equal(config.mode, 'node_document'); assert.equal(config.image, imageId);
    assert.equal(config.docker, docker); assert.equal(realpathSync(docker), docker);
    assert.equal(config.endpoint, endpoint); assert.equal(endpoint, 'unix:///var/run/docker.sock');
    assert.equal(daemon.endpoint, 'unix:///run/docker.sock');
    const configDirectory = join(root, 'docker-config'); privateDirectory(configDirectory);
    record.selectorStage = 'window';
    const until = Date.now();
    assert.ok(Number.isSafeInteger(nativeStartedAt) && nativeStartedAt > 0 && nativeStartedAt <= until && until - nativeStartedAt <= 360000);
    const sinceText = new Date(nativeStartedAt).toISOString(), untilText = new Date(until).toISOString();
    const args = ['--host', endpoint, '--config', configDirectory, 'events', '--since', sinceText, '--until', untilText,
      '--filter', 'type=container', '--filter', 'event=create', '--filter', `container=${spec.name}`,
      '--filter', `label=custody.test.attempt=${ATTEMPT}`, '--filter', `label=custody.test.nonce=${spec.nonce}`,
      '--filter', `label=custody.test.create=${intent.fingerprint}`, '--format', FORMAT];
    const request = { command: docker, args, cwd: root, environment: { PATH: '/usr/bin:/bin' },
      timeoutMs: 3000, maxCaptureBytesTotal: LIMIT, strictUtf8: true };
    Object.assign(record, { status: 'command_unavailable', selectorStage: 'command', commandRequested: true, request,
      originalReportSha256: report.sha256, originalConfigurationSha256: configuration.sha256,
      originalCleanupDebt: true, originalChildJoinedDuringCleanup: true, originalObservedCliElapsedMs: elapsed,
      originalDaemonTupleSha256: createHash('sha256').update(JSON.stringify(daemon)).digest('hex'),
      originalIntent: { attempt: ATTEMPT, nonce: spec.nonce, name: spec.name, fingerprint: intent.fingerprint, imageId },
      window: { since: sinceText, until: untilText, clock: 'wall-time-filter-only', originalMonotonicDeadlineUnchanged: true } });
    const result = await executor.run(request);
    Object.assign(record, { commandExitCode: result.exitCode, commandSignal: result.signal, commandFacts: result.facts,
      stdoutBytes: Buffer.byteLength(result.stdout), stderrBytes: Buffer.byteLength(result.stderr), status: 'event_stream_refused' });
    assert.ok(Buffer.byteLength(result.stdout) + Buffer.byteLength(result.stderr) <= LIMIT);
    assert.equal(result.exitCode, 0); assert.equal(result.signal, null);
    assert.equal(result.facts.outputBounded, true); assert.equal(result.facts.incompleteCustody, false);
    assert.equal(result.facts.lateFailureCodes.length, 0);
    assert.equal(result.facts.initiatingCause, 'exit'); assert.equal(result.facts.completionRequestedBeforeExitObservation, false);
    assert.deepEqual(result.facts.observedExit, { exitCode: 0, signal: null });
    record.selectorStage = 'events';
    const lines = result.stdout.trim() === '' ? [] : result.stdout.trim().split('\n');
    assert.ok(lines.length <= 16);
    const matching: Record<string, unknown>[] = [];
    let rejected = 0;
    for (const line of lines) {
      let event: Record<string, unknown>;
      try { event = object(JSON.parse(line)); } catch { rejected += 1; continue; }
      // Docker's filters are a query restriction, not proof of conjunction.
      // Reject every unmatched field locally; never retain its attributes.
      if (Object.keys(event).sort().join(',') !== 'action,attempt,fingerprint,id,image,name,nonce,time,timeNano,type' ||
          event.type !== 'container' || event.action !== 'create' || event.attempt !== ATTEMPT ||
          event.nonce !== spec.nonce || event.name !== spec.name || event.fingerprint !== intent.fingerprint || event.image !== imageId ||
          typeof event.id !== 'string' || !/^[a-f0-9]{64}$/u.test(event.id) ||
          typeof event.time !== 'number' || !Number.isSafeInteger(event.time) || event.time < 0 ||
          typeof event.timeNano !== 'string' || !/^[0-9]{1,20}$/u.test(event.timeNano)) { rejected += 1; continue; }
      const nanos = BigInt(event.timeNano);
      if (nanos / 1000000000n !== BigInt(event.time) || nanos < BigInt(nativeStartedAt) * 1000000n ||
          nanos > BigInt(until) * 1000000n) { rejected += 1; continue; }
      matching.push(event);
    }
    Object.assign(record, { status: 'events_observed_generation_unqualified', matchingObservedEvents: matching,
      rejectedEventCount: rejected, emptyEventStream: lines.length === 0, originalDaemonProgress: 'unknown' });
  } catch (error) {
    // No raw output/error text, unmatched attributes, ambient env or process list.
    // In particular, a timeout/empty event history cannot establish not_sent.
    const runtime = isProcessRuntimeError(error) ? error : undefined;
    if (runtime) Object.assign(record, { commandErrorCode: runtime.code, commandFacts: runtime.facts });
  }
  try { save(record); } catch { /* Evidence failure never replaces the original qualification failure. */ }
}

/** Verify a current retained direct t08 failure; this reader performs no native action. */
export function coldCreateEligibility(evidenceRoot: string, artifactId: string,
  zipSha256: string, source: unknown): Readonly<Record<string, unknown>> {
  const result: Record<string, unknown> = { schema: 'keeper-cold-create-eligibility-v1',
    eligible: false, status: 'NOT_EXECUTED', diagnosticOnly: true };
  try {
    privateDirectory(evidenceRoot); const root = join(evidenceRoot, ATTEMPT); privateDirectory(root);
    const diagnostic = document(join(evidenceRoot, 'failed-create-events.json')).value;
    const report = document(join(root, 'report.json')), config = document(join(root, 'config.json'));
    const failed = document(join(evidenceRoot, 'failure.json')).value;
    const input = document(join(evidenceRoot, 'export-input.json')).value;
    assert.equal(input.artifactId, artifactId); assert.equal(input.externalZipSha256, zipSha256);
    const manifest = object(input.manifest); assert.deepEqual(manifest.source, object(source));
    assert.equal(manifest.schema, 'closed-native-development-export-v1'); assert.equal(manifest.productionArtifact, false);
    assert.equal(failed.status, 'failed'); assert.equal(failed.packageOnly, false);
    assert.ok(typeof failed.error === 'string' && /native-execute:[\s\S]*not ok 1 - t08 actual confined Node/u.test(failed.error));
    assert.equal(diagnostic.schema, 'keeper-failed-create-diagnostic-v1'); assert.equal(diagnostic.diagnosticOnly, true);
    assert.equal(diagnostic.generationQualified, false); assert.equal(diagnostic.originalDaemonProgress, 'unknown');
    assert.equal(diagnostic.originalReportSha256, report.sha256);
    assert.equal(diagnostic.originalConfigurationSha256, config.sha256);
    const value = report.value;
    assert.equal(value.kind, 'host_keeper_test_observation'); assert.equal(value.scope, 'journal-test');
    assert.equal(value.attempt, ATTEMPT); assert.equal(value.create_outcome, 'unknown');
    assert.equal(value.cleanup_debt, true); assert.equal(value.error_kind, 'TimedOut');
    assert.ok(typeof value.error === 'string' && value.error.startsWith('docker_command ["create", '));
    const separator = value.error.indexOf(']: '); assert.ok(separator > 0);
    const failure = object(JSON.parse(value.error.slice(separator + 3)));
    assert.equal(failure.reason, 'original_cli_deadline'); assert.equal(failure.original_child_joined, true);
    assert.equal(failure.original_handle, 'child_self_pidfd_before_exec');
    const elapsed = failure.elapsed_ms;
    assert.ok(typeof elapsed === 'number' && Number.isSafeInteger(elapsed) && elapsed >= CURRENT_NORMAL_CREATE_CAPTURE_MS);
    assert.equal(diagnostic.originalObservedCliElapsedMs, elapsed);
    const intent = object(value.create_intent), spec = object(intent.spec), observed = object(diagnostic.originalIntent);
    assert.equal(intent.relay, null); assert.deepEqual(intent.target, value.daemon);
    assert.equal(spec.attempt, ATTEMPT); assert.equal(spec.name, observed.name); assert.equal(spec.nonce, observed.nonce);
    assert.equal(intent.fingerprint, observed.fingerprint); assert.equal(spec.image_id, observed.imageId);
    assert.equal(spec.image_id, object(manifest.tuple).imageId); assert.equal(config.value.image, spec.image_id);
    assert.equal(config.value.mode, 'node_document'); assert.equal(config.value.attempt, ATTEMPT);
    Object.assign(result, { eligible: true, status: 'ELIGIBLE_NOT_EXECUTED',
      originalReportSha256: report.sha256, originalConfigurationSha256: config.sha256,
      originalObservedCliElapsedMs: elapsed, imageId: spec.image_id });
  } catch { /* Missing or mismatched evidence remains NOT EXECUTED, never a cold PASS. */ }
  return result;
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  assert.equal(process.argv[2], '--cold-create-eligibility'); assert.equal(process.argv.length, 7);
  const root = process.argv[3], id = process.argv[4], sha = process.argv[5], source = process.argv[6];
  assert.ok(root && id && sha && source);
  console.log(JSON.stringify(coldCreateEligibility(root, id, sha, JSON.parse(source))));
}
