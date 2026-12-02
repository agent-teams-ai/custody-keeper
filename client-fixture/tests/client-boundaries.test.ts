import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmod, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { Socket } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { Duplex } from 'node:stream';
import { test, type TestContext } from 'node:test';
import { fileURLToPath } from 'node:url';
import { openFixtureClient, type OpenFixtureOptions } from '@custody-fixture/client';
import { FIXTURE_PROFILE, FIXTURE_SCHEMA } from '@custody-fixture/contract';
import type { FixtureArtifact, FixtureController, Prepared } from '@custody-fixture/contract';
import { Channel } from '../packages/client/dist/channel.js';

// Controlled peers exercise client boundaries only. They make no native custody
// or Docker qualification claim. Child helpers remain in this checked TS source.
const source = fileURLToPath(import.meta.url);
const imageId = `sha256:${'a'.repeat(64)}`;
const digest = (bytes: Uint8Array): string => createHash('sha256').update(bytes).digest('hex');
const quote = (value: string): string => `'${value.replace(/'/gu, "'\\''")}'`;
function argument(index: number): string {
  const value = process.argv[index];
  assert.ok(value, `missing child argument ${index}`);
  return value;
}
function object(value: unknown): Record<string, unknown> {
  assert.ok(typeof value === 'object' && value !== null && !Array.isArray(value));
  return Object.fromEntries(Object.entries(value));
}
function string(value: unknown): string {
  assert.equal(typeof value, 'string');
  assert.ok(typeof value === 'string');
  return value;
}
async function bounded<T>(operation: Promise<T>, milliseconds = 5000): Promise<T> {
  let timer: NodeJS.Timeout | undefined;
  try {
    return await Promise.race([operation, new Promise<never>((_resolve, reject) => {
      timer = setTimeout(() => reject(new Error('boundary_test_wait_budget')), milliseconds);
    })]);
  } finally { if (timer) clearTimeout(timer); }
}
async function fixture(t: TestContext, behavior = 'selected') {
  const root = await mkdtemp(join(tmpdir(), 'custody-client-boundary-'));
  await chmod(root, 0o700);
  const controllers = new Set<FixtureController>();
  t.after(async () => {
    for (const client of controllers) {
      client.disconnect();
      try { await bounded(client.closed, 1000); }
      catch (error) {
        if (!(error instanceof Error) || error.message !== 'boundary_test_wait_budget') throw error;
        // Failure-only cleanup owns this exact synthetic bootstrap handle.
        try { client.crashBootstrapForTest(); }
        catch (crash) {
          if (!(crash instanceof Error) || crash.message !== 'original_bootstrap_already_exited') throw crash;
        }
        await bounded(client.closed, 2000);
      }
    }
    await rm(root, { recursive: true });
  });
  const executable = async (name: string, mode: string) => {
    const path = join(root, name);
    const bytes = Buffer.from(`#!/bin/sh\nexec ${quote(process.execPath)} ${quote(source)} --fake-keeper ${quote(mode)} "$@"\n`);
    await writeFile(path, bytes, { flag: 'wx', mode: 0o700 });
    return { path, sha256: digest(bytes) };
  };
  const keeper = await executable('selected-keeper', behavior);
  const unchecked = await executable('unchecked-keeper', 'unchecked');
  const artifact: FixtureArtifact = { kind: 'native-development-fixture', protocolVersion: 1,
    profile: FIXTURE_PROFILE, keeper, init: keeper, imageId };
  const configurationPath = join(root, 'config.json');
  const bytes = Buffer.from(`${JSON.stringify({ docker: '/usr/bin/true', curl: '/usr/bin/true',
    endpoint: 'unix:///unused-client-boundary', image: imageId, evidence: root, attempt: 'client-boundary', mode: 'echo' })}\n`);
  await writeFile(configurationPath, bytes, { flag: 'wx', mode: 0o600 });
  const options = { selection: 'development-fixture' as const, artifact, configurationPath,
    configurationSha256: digest(bytes), attempt: 'client-boundary', mode: 'create_new' as const };
  return { root, options, unchecked, controllers };
}

async function probe(options: OpenFixtureOptions, expected: string) {
  const child = spawn(process.execPath, [source, '--fifo-probe', options.configurationPath,
    options.configurationSha256, options.attempt, options.artifact.keeper.path,
    options.artifact.keeper.sha256, options.artifact.init.path, options.artifact.init.sha256,
    options.artifact.imageId, expected], { stdio: ['ignore', 'pipe', 'pipe'] });
  let timedOut = false;
  let output = '';
  let outputLimit = false;
  const timer = setTimeout(() => { timedOut = true; child.kill('SIGKILL'); }, 5000);
  const collect = (bytes: Buffer) => {
    if (output.length + bytes.length > 4096) { outputLimit = true; child.kill('SIGKILL'); return; }
    output += bytes.toString('utf8');
  };
  child.stdout.on('data', collect);
  child.stderr.on('data', collect);
  try {
    const exit = await new Promise<{ code: number | null; signal: string | null }>((resolve, reject) => {
      child.once('error', reject);
      child.once('close', (code, signal) => resolve({ code, signal }));
    });
    assert.equal(timedOut, false, 'FIFO open must refuse without waiting for a writer');
    assert.equal(outputLimit, false);
    assert.deepEqual(exit, { code: 0, signal: null }, output);
    assert.equal(output.trim(), `refused:${expected}`);
  } finally { clearTimeout(timer); }
}

async function fakeKeeper(behavior: string): Promise<void> {
  const configIndex = process.argv.indexOf('--config');
  assert.ok(configIndex > 0);
  const bytes = await readFile(argument(configIndex + 1));
  const parsed: unknown = JSON.parse(bytes.toString('utf8'));
  const config = object(parsed);
  if (behavior === 'selected' || behavior === 'unchecked') {
    await writeFile(join(string(config.evidence), `${behavior}.marker`), 'executed\n', { flag: 'wx' });
    return;
  }
  assert.ok(behavior === 'deadline' || behavior === 'starts');
  const socket = new Socket({ fd: 3, readable: true, writable: true });
  const closed = new Promise<void>(resolve => socket.once('close', () => resolve()));
  // A client refusal closes this owned transport; it is not a helper failure.
  socket.on('error', () => undefined);
  const boot = '11111111-2222-3333-4444-555555555555';
  const namespace = 'time:[424242]';
  const uid = process.geteuid?.();
  assert.ok(typeof uid === 'number');
  const prepared: Prepared = { kind: 'prepared', protocol_version: 1,
    binding: { daemon: { endpoint: string(config.endpoint), engine_id: 'controlled-client-peer',
      peer: { boot_id: boot, socket_device: 1, socket_inode: 1, pid: process.pid, uid, process_birth: '1' } },
      container_id: '1'.repeat(64), image_id: string(config.image), init_program: ['/synthetic/init'],
      profile: FIXTURE_PROFILE, nonce: 'a'.repeat(32), create_fingerprint: 'b'.repeat(64) },
    // Synthetic protocol value, deliberately unrelated to JavaScript wall time.
    clock_observation: { clock: 'CLOCK_MONOTONIC', boot_id: boot, time_namespace: namespace, observed_ms: 1000 },
    init_pid: 1, keeper_pid: process.pid, attach_cli_pid: 2, clock: 'CLOCK_MONOTONIC', time_namespace: namespace };
  let pending = Buffer.alloc(0);
  let originalDeadline: Record<string, unknown> | undefined;
  const send = (value: unknown) => socket.write(`${JSON.stringify(value)}\n`);
  socket.on('data', (chunk: Buffer) => {
    try {
      assert.ok(pending.length + chunk.length <= 65536);
      pending = Buffer.concat([pending, chunk]);
      for (;;) {
        const end = pending.indexOf(10);
        if (end < 0) break;
        const parsedLine: unknown = JSON.parse(pending.subarray(0, end).toString('utf8'));
        pending = pending.subarray(end + 1);
        const value = object(parsedLine);
        if (value.kind === 'keeper_client_hello') {
          assert.equal(value.configuration_sha256, digest(bytes));
          send({ kind: 'keeper_client_hello_ack', schema: FIXTURE_SCHEMA, protocol_version: 1,
            selection: 'development-fixture', profile: FIXTURE_PROFILE, attempt: string(config.attempt),
            purpose: 'synthetic-workload', mode: 'create_new', configuration_sha256: digest(bytes) });
          send(prepared);
          continue;
        }
        assert.equal(value.protocol_version, 1);
        const request = object(value.request);
        if (request.kind === 'dispatch') {
          originalDeadline = object(object(request.permit).deadline);
          send({ kind: 'dispatch_retained', protocol_version: 1, deadline: originalDeadline, observation: null });
        } else if (request.kind === 'query') {
          if (!originalDeadline) {
            send({ kind: 'keeper_observation', protocol_version: 1, deadline: null, observation: null, start_frames: 0 });
          } else {
            assert.ok(typeof originalDeadline.expires_ms === 'number');
            const returned = behavior === 'deadline'
              ? { ...originalDeadline, expires_ms: originalDeadline.expires_ms + 1 } : originalDeadline;
            send({ kind: 'keeper_observation', protocol_version: 1, deadline: returned,
              observation: null, start_frames: behavior === 'starts' ? 2 : 1 });
          }
        } else throw new Error('unexpected_controlled_peer_request');
      }
    } catch (error) {
      console.error(error);
      process.exitCode = 1;
      socket.destroy();
    }
  });
  await closed;
}

class StalledDuplex extends Duplex {
  held: ((error?: Error | null) => void) | undefined;
  constructor() { super({ highWaterMark: 1 }); }
  override _read(): void {}
  override _write(_chunk: Buffer, _encoding: BufferEncoding, callback: (error?: Error | null) => void): void { this.held = callback; }
  override _destroy(error: Error | null, callback: (error?: Error | null) => void): void {
    const held = this.held;
    this.held = undefined;
    held?.(error ?? new Error('owned_stalled_transport_destroyed'));
    callback(error);
  }
}

if (process.argv[2] === '--fake-keeper') {
  await fakeKeeper(argument(3));
} else if (process.argv[2] === '--fifo-probe') {
  const options: OpenFixtureOptions = { selection: 'development-fixture', configurationPath: argument(3),
    configurationSha256: argument(4), attempt: argument(5), mode: 'create_new',
    artifact: { kind: 'native-development-fixture', protocolVersion: 1, profile: FIXTURE_PROFILE,
      keeper: { path: argument(6), sha256: argument(7) }, init: { path: argument(8), sha256: argument(9) }, imageId: argument(10) } };
  await assert.rejects(openFixtureClient(options), { message: argument(11) });
  process.stdout.write(`refused:${argument(11)}\n`);
} else {
  for (const kind of ['binary', 'configuration'] as const) {
    test(`an actual ${kind} FIFO refuses before spawn without waiting for a writer`, async t => {
      const f = await fixture(t);
      const fifo = join(f.root, `${kind}.fifo`);
      execFileSync('/usr/bin/mkfifo', ['-m', '700', fifo]);
      const options = kind === 'configuration' ? { ...f.options, configurationPath: fifo }
        : { ...f.options, artifact: { ...f.options.artifact, keeper: { path: fifo, sha256: '0'.repeat(64) } } };
      // A regressed blocking open cannot leave this runner's libuv worker stuck.
      await probe(options, kind === 'binary' ? 'bounded_executable_required' : 'bounded_fixture_config_required');
      await assert.rejects(readFile(join(f.root, 'selected.marker')), { code: 'ENOENT' });
    });
  }

  test('mutating caller options after open cannot spawn an unchecked executable', async t => {
    const f = await fixture(t);
    const opening = openFixtureClient(f.options);
    f.options.artifact = { ...f.options.artifact, keeper: { path: f.unchecked.path, sha256: '0'.repeat(64) } };
    const client = await bounded(opening);
    f.controllers.add(client);
    const close = await bounded(client.closed);
    assert.equal(close.spawnError, null);
    assert.equal(close.exitCode, 0, close.diagnostics);
    assert.equal(close.signal, null);
    assert.equal(await readFile(join(f.root, 'selected.marker'), 'utf8'), 'executed\n');
    await assert.rejects(readFile(join(f.root, 'unchecked.marker')), { code: 'ENOENT' });
  });

  test('an actual asynchronous spawn failure retains the original public handle and reference', async t => {
    const f = await fixture(t);
    const path = join(f.root, 'invalid-interpreter-keeper');
    const bytes = Buffer.from(`#!${join(f.root, 'absent-interpreter')}\n`);
    await writeFile(path, bytes, { flag: 'wx', mode: 0o700 });
    const client = await bounded(openFixtureClient({ ...f.options,
      artifact: { ...f.options.artifact, keeper: { path, sha256: digest(bytes) } } }));
    f.controllers.add(client);
    assert.equal(client.reference.attempt, f.options.attempt);
    assert.equal(client.reference.configurationSha256, f.options.configurationSha256);
    await assert.rejects(client.connected);
    const close = await bounded(client.closed);
    assert.ok(typeof close.spawnError === 'string');
    assert.match(close.spawnError, /ENOENT/u);
    assert.equal(close.signal, null);
    await assert.rejects(readFile(join(f.root, 'selected.marker')), { code: 'ENOENT' });
  });

  for (const behavior of ['deadline', 'starts'] as const) {
    test(`the original handle rejects a mismatched ${behavior} observation after valid replies`, async t => {
      const f = await fixture(t, behavior);
      const client = await bounded(openFixtureClient(f.options));
      f.controllers.add(client);
      await bounded(client.connected).catch(async (error: unknown) => {
        const close = await bounded(client.closed);
        throw new Error(`controlled_peer_failed_before_ack: ${close.diagnostics}`, { cause: error });
      });
      const prepared = await bounded(client.prepared);
      await client.query();
      assert.deepEqual(await client.nextEvent(), { kind: 'keeper_observation', protocol_version: 1,
        deadline: null, observation: null, start_frames: 0 });
      const dispatch = await client.dispatch(5000);
      assert.equal(dispatch.permit.deadline.expires_ms, prepared.clock_observation.observed_ms + 5000);
      assert.equal(dispatch.transport.nativeAcceptance, 'unobserved');
      const retained = await client.nextEvent();
      assert.equal(retained.kind, 'dispatch_retained');
      assert.ok(retained.kind === 'dispatch_retained');
      assert.deepEqual(retained.deadline, dispatch.permit.deadline);
      await client.query();
      const expected = behavior === 'deadline' ? 'original_deadline_observation_mismatch' : 'original_start_count_mismatch';
      await assert.rejects(client.nextEvent(), { message: expected });
      const close = await bounded(client.closed);
      assert.equal(close.controlFault, expected);
      assert.equal(close.exitCode, 0, close.diagnostics);
      assert.equal(close.signal, null);
      assert.equal(close.stdoutEof, true);
      assert.equal(close.stderrEof, true);
    });
  }

  test('actual stalled control backpressure has a finite unknown outcome and closes only its stream', async t => {
    const stream = new StalledDuplex();
    const closed = new Promise<void>(resolve => stream.once('close', () => resolve()));
    const failures: string[] = [];
    const channel = new Channel(stream, () => assert.fail('no peer bytes were supplied'), error => failures.push(error.message));
    t.after(() => channel.disconnect());
    const writing = channel.write({ protocol_version: 1, request: { kind: 'query' } });
    assert.ok(stream.held, 'actual Writable callback is withheld');
    assert.equal(stream.writableNeedDrain, true, 'actual high-water mark applies backpressure');
    await assert.rejects(bounded(writing, 5000), (error: unknown) => error instanceof Error
      && error.message === 'control_write_failed_native_outcome_unknown'
      && error.cause instanceof Error && error.cause.message === 'control_write_timeout_native_outcome_unknown');
    await bounded(closed);
    assert.equal(stream.destroyed, true);
    assert.equal(channel.eof, false, 'destroying a local stream is not observed peer EOF');
    assert.equal(channel.fault, 'control_write_timeout_native_outcome_unknown');
    assert.ok(failures.includes('control_write_timeout_native_outcome_unknown'));
    await assert.rejects(channel.next(100), { message: 'control_write_timeout_native_outcome_unknown' });
  });
}
