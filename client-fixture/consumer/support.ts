import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmod, mkdir, readFile, stat, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { setTimeout as pause } from 'node:timers/promises';
import { openFixtureClient } from '@custody-fixture/client';
import type { FixtureArtifact, JsonObject, JsonValue, NativeMessage } from '@custody-fixture/contract';

export type Client = Awaited<ReturnType<typeof openFixtureClient>>;
export const clients = new Set<Client>();
const observed = new Map<Client, { events: NativeMessage[]; bytes: number }>();
const completed = new Set<string>();
export function complete(fixture: Case): void { completed.add(fixture.root); }

export function object(value: unknown): JsonObject {
  assert.ok(typeof value === 'object' && value !== null && !Array.isArray(value));
  const result: Record<string, JsonValue> = {};
  for (const [key, child] of Object.entries(value)) result[key] = json(child);
  return result;
}
function json(value: unknown): JsonValue {
  if (value === null || typeof value === 'boolean' || typeof value === 'string') return value;
  if (typeof value === 'number') { assert.ok(Number.isFinite(value)); return value; }
  if (Array.isArray(value)) return value.map(json);
  return object(value);
}
export function integer(value: unknown): number {
  assert.equal(typeof value, 'number');
  assert.ok(typeof value === 'number' && Number.isSafeInteger(value));
  return value;
}
function text(value: unknown): string { assert.equal(typeof value, 'string'); assert.ok(typeof value === 'string'); return value; }
export function environment(name: string): string { const value = process.env[name]; assert.ok(value, name); return value; }
export const evidence = environment('CUSTODY_TS_EVIDENCE');
export async function document(path: string): Promise<JsonObject> {
  const metadata = await stat(path);
  assert.ok(metadata.isFile() && metadata.size <= 65536, 'bounded original native report');
  const data = await readFile(path);
  assert.ok(data.length <= 65536);
  const value: unknown = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(data));
  return object(value);
}
export async function eventuallyDocument(path: string, budget = 5000): Promise<JsonObject> {
  const until = performance.now() + budget;
  for (;;) {
    try { return await document(path); } catch (error) {
      if (!(error instanceof Error) || !('code' in error) || error.code !== 'ENOENT') throw error;
    }
    assert.ok(performance.now() < until, `missing original document: ${path}`);
    await pause(5);
  }
}
export async function save(path: string, value: unknown): Promise<void> { await writeFile(path, `${JSON.stringify(value, null, 2)}\n`, { flag: 'wx', mode: 0o600 }); }
export async function bounded<T>(promise: Promise<T>, budget = 15000): Promise<T> {
  let timer: NodeJS.Timeout | undefined;
  try {
    return await Promise.race([promise, new Promise<never>((_resolve, reject) => { timer = setTimeout(() => reject(new Error('consumer_original_wait_budget')), budget); })]);
  } finally { if (timer) clearTimeout(timer); }
}
export async function matching(client: Client, predicate: (event: NativeMessage) => boolean, budget = 5000): Promise<NativeMessage> {
  const until = performance.now() + budget;
  for (;;) {
    const remaining = Math.ceil(until - performance.now());
    assert.ok(remaining > 0, 'bounded independent event observation');
    const value = await next(client, remaining);
    if (predicate(value)) return value;
  }
}
export async function result(client: Client, requestId: string): Promise<JsonObject> {
  const value = await matching(client, event => event.kind === 'init_result' && event.result.request_id === requestId);
  assert.equal(value.kind, 'init_result');
  assert.ok(value.kind === 'init_result');
  assert.equal(value.result.result, 'ok');
  return object(value.result.observation);
}
export async function next(client: Client, timeout = 5000): Promise<NativeMessage> {
  const event = await client.nextEvent(timeout);
  const trace = observed.get(client) ?? { events: [], bytes: 0 };
  trace.bytes += Buffer.byteLength(JSON.stringify(event));
  assert.ok(trace.events.length < 128 && trace.bytes <= 1024 * 1024, 'bounded independent event evidence');
  trace.events.push(event); observed.set(client, trace);
  return event;
}
export async function query(client: Client): Promise<JsonObject> { await client.query(); return result(client, 'observe'); }

export interface Case {
  readonly name: string;
  readonly root: string;
  readonly configurationPath: string;
  readonly configurationSha256: string;
  readonly config: JsonObject;
  readonly artifact: FixtureArtifact;
}
export async function prepare(name: string, mode = 'hold', extra: JsonObject = {}, artifactPath = environment('CUSTODY_TS_ARTIFACT')): Promise<Case> {
  const root = join(evidence, name);
  await mkdir(root, { mode: 0o700 });
  await chmod(root, 0o700);
  const raw = await document(artifactPath);
  const keeper = object(raw.keeper), init = object(raw.init);
  assert.equal(raw.kind, 'native-development-fixture');
  assert.equal(raw.protocolVersion, 1);
  assert.equal(raw.profile, 'closed-native-keeper-test-v2');
  const artifact: FixtureArtifact = { kind: 'native-development-fixture', protocolVersion: 1,
    profile: 'closed-native-keeper-test-v2', imageId: text(raw.imageId),
    keeper: { path: text(keeper.path), sha256: text(keeper.sha256) },
    init: { path: text(init.path), sha256: text(init.sha256) } };
  const config = { docker: environment('NATIVE_KEEPER_DOCKER'), curl: environment('NATIVE_KEEPER_CURL'),
    endpoint: environment('NATIVE_KEEPER_ENDPOINT'), image: artifact.imageId, evidence: root, attempt: name, mode, ...extra };
  const configurationPath = join(root, 'config.json');
  const bytes = Buffer.from(`${JSON.stringify(config)}\n`);
  await writeFile(configurationPath, bytes, { flag: 'wx', mode: 0o600 });
  return { name, root, configurationPath, configurationSha256: createHash('sha256').update(bytes).digest('hex'), config, artifact };
}
export function options(fixture: Case) {
  return { selection: 'development-fixture', artifact: fixture.artifact, configurationPath: fixture.configurationPath,
    configurationSha256: fixture.configurationSha256, attempt: fixture.name, mode: 'create_new' } as const;
}
export async function start(fixture: Case, signal?: AbortSignal): Promise<Client> {
  const client = await openFixtureClient({ ...options(fixture), ...(signal ? { signal } : {}) });
  clients.add(client);
  return client;
}
export async function closed(fixture: Case, client: Client) {
  const close = await bounded(client.closed);
  await save(join(fixture.root, 'consumer-original-close.json'), close);
  await save(join(fixture.root, 'consumer-events.json'), observed.get(client) ?? { events: [], bytes: 0 });
  assert.equal(close.spawnError, null);
  assert.equal(close.stdoutEof, true);
  assert.equal(close.stderrEof, true);
  clients.delete(client);
  return close;
}
export async function finish(fixture: Case, client: Client): Promise<JsonObject> {
  const close = await closed(fixture, client);
  assert.equal(close.exitCode, 0, close.diagnostics);
  const report = await document(join(fixture.root, 'report.json'));
  const release = object(report.release);
  assert.equal(release.cleanup_debt, false);
  assert.equal(release.exact_removal_acknowledged, true);
  assert.equal(release.original_absent_from_exact_id_listing, true);
  assert.equal(release.attach_cli_joined, true);
  assert.equal(release.init_settled, true);
  assert.equal(report.terminal_journal_acknowledged, true);
  assert.equal(report.attempt, fixture.name);
  const id = text(report.container_id);
  assert.match(id, /^[a-f0-9]{64}$/u);
  assert.deepEqual(inspect(fixture, id, true), []);
  return report;
}
export async function recover(fixture: Case, label: string) {
  const configurationPath = join(fixture.root, `recovery-${label}-config.json`);
  const bytes = Buffer.from(`${JSON.stringify({ ...fixture.config, recovery: label })}\n`);
  await writeFile(configurationPath, bytes, { flag: 'wx', mode: 0o600 });
  const client = await openFixtureClient({ ...options(fixture), configurationPath,
    configurationSha256: createHash('sha256').update(bytes).digest('hex'), mode: 'cleanup_only_recovery' });
  clients.add(client);
  try {
    const ack = await bounded(client.connected);
    assert.equal(ack.attempt, fixture.name);
    assert.equal(ack.mode, 'cleanup_only_recovery');
    const close = await bounded(client.closed, 50000);
    clients.delete(client);
    const report = await document(join(fixture.root, `recovery-${label}`, 'report.json'));
    await save(join(fixture.root, `consumer-recovery-${label}.json`), { ack, close, report });
    return { close, report };
  } finally {
    if (clients.has(client)) {
      client.disconnect();
      const close = await bounded(client.closed, 50000).catch(error => ({ unresolved: String(error) }));
      await save(join(fixture.root, `consumer-recovery-${label}-failure.json`), { not_qualification: true, close });
      clients.delete(client);
    }
  }
}

/** Independent read-only test oracle. This never creates, starts or removes. */
export function inspect(fixture: Case, id: string, absent = false): readonly JsonValue[] {
  assert.match(id, /^[a-f0-9]{64}$/u);
  const args = ['--host', environment('NATIVE_KEEPER_ENDPOINT'), '--config', join(fixture.root, 'docker-config')];
  if (absent) args.push('container', 'ls', '--all', '--no-trunc', '--filter', `id=${id}`, '--format', '{{.ID}}');
  else args.push('container', 'inspect', id);
  const result = spawnSync(environment('NATIVE_KEEPER_DOCKER'), args, { encoding: 'utf8', env: { PATH: '/usr/bin:/bin' }, timeout: 3000, maxBuffer: 65536 });
  assert.equal(result.status, 0, result.stderr);
  if (absent) { assert.equal(result.stdout.trim(), ''); return []; }
  const value: unknown = JSON.parse(result.stdout);
  assert.ok(Array.isArray(value));
  return value.map(json);
}

/** Failure-only native reconciliation; this never turns a failed assertion green. */
export async function rescue(fixture: Case, client: Client): Promise<void> {
  if (completed.has(fixture.root)) return;
  client.disconnect();
  const close = await bounded(client.closed).catch(error => ({ unresolved: String(error) }));
  clients.delete(client);
  let cleanup: unknown;
  try { cleanup = await recover(fixture, 'consumer-rescue'); }
  catch (error) { cleanup = { unresolved: String(error) }; }
  await save(join(fixture.root, 'consumer-test-rescue.json'), { not_qualification: true, close, cleanup });
  console.error(`test_rescue ts_consumer=${fixture.name} not_native_release=true`);
}
