import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { constants, closeSync, fstatSync, lstatSync, mkdirSync, openSync, readSync, realpathSync, writeFileSync } from 'node:fs';
import { dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createProcessExecutor, isProcessRuntimeError, type ProcessRunResult } from 'node-or-bun';
import { createNodeProcessAdapter } from 'node-or-bun/node';
import { checkRustArchitecture } from './fms.ts';

const MANIFESTS = [
  'fixture-oracle/Cargo.toml', 'fixture-oracle/Cargo.lock', 'fixture-oracle/rust-toolchain.toml',
  'fixture-oracle/crates/atomic-state-file/Cargo.toml', 'fixture-oracle/crates/boundary-protocol/Cargo.toml',
  'fixture-oracle/crates/guardian/Cargo.toml', 'fixture-oracle/crates/supervisor/Cargo.toml',
  'init-fixture/Cargo.toml', 'init-fixture/Cargo.lock',
] as const;
const executor = createProcessExecutor(createNodeProcessAdapter());
export const sha256 = (bytes: Uint8Array | string): string => createHash('sha256').update(bytes).digest('hex');

export function regularBytes(root: string, path: string, limit: number): Buffer {
  assert.ok(isAbsolute(root));
  assert.ok(!path.split(sep).includes('..'), 'lexical parent traversal refused');
  const candidate = resolve(root, path);
  const local = relative(root, candidate);
  assert.ok(local !== '' && !local.startsWith(`..${sep}`) && local !== '..' && !isAbsolute(local), 'contained input required');
  let current = root;
  for (const segment of local.split(sep)) { current = join(current, segment); assert.equal(lstatSync(current).isSymbolicLink(), false, 'symlink input refused'); }
  const descriptor = openSync(candidate, constants.O_RDONLY | constants.O_NONBLOCK | constants.O_NOFOLLOW);
  try {
    const before = fstatSync(descriptor);
    assert.ok(before.isFile() && before.size <= limit, 'bounded regular input required');
    const storage = Buffer.alloc(before.size + 1);
    let total = 0;
    while (total < storage.length) {
      const count = readSync(descriptor, storage, total, storage.length - total, null);
      if (count === 0) break;
      total += count;
    }
    const bytes = storage.subarray(0, total);
    const after = fstatSync(descriptor);
    assert.ok(bytes.length <= limit && bytes.length === before.size && after.size === before.size
      && before.mtimeMs === after.mtimeMs && before.ctimeMs === after.ctimeMs, 'input changed during read');
    return bytes;
  } finally { closeSync(descriptor); }
}

function snapshots(root: string): Record<string, string> {
  return Object.fromEntries(MANIFESTS.map(path => [path, sha256(regularBytes(root, path, 2 * 1024 * 1024))]));
}
function save(root: string, name: string, value: unknown): void {
  writeFileSync(join(root, name), `${JSON.stringify(value, null, 2)}\n`, { flag: 'wx', mode: 0o600 });
}
function parsed(text: string): Record<string, unknown> {
  const value: unknown = JSON.parse(text);
  assert.ok(value !== null && typeof value === 'object' && !Array.isArray(value));
  return Object.fromEntries(Object.entries(value));
}

export interface CollectionOptions {
  readonly root: string;
  readonly evidence: string;
  readonly rustc: string;
  readonly cargo: string;
  readonly producer: string;
  readonly cargoHome: string;
}

export async function collect(options: CollectionOptions): Promise<Record<string, unknown>> {
  for (const path of Object.values(options)) assert.ok(isAbsolute(path), 'explicit absolute tool/source/evidence paths required');
  assert.equal(process.platform, 'linux', 'selected observer host');
  const root = realpathSync(options.root);
  const evidence = resolve(options.evidence);
  assert.ok(evidence !== root && !evidence.startsWith(`${root}${sep}`), 'evidence belongs outside the source checkout');
  mkdirSync(evidence, { mode: 0o700 });
  const original = snapshots(root);
  const environment = {
    PATH: [dirname(options.rustc), dirname(options.cargo), dirname(process.execPath), '/usr/bin', '/bin'].join(':'),
    CARGO_HOME: realpathSync(options.cargoHome),
    CARGO_NET_OFFLINE: 'true',
    RUSTC: options.rustc,
    LC_ALL: 'C.UTF-8',
  };
  const identities = Object.fromEntries([['rustc', options.rustc], ['cargo', options.cargo], ['producer', options.producer]].map(([name, path]) => {
    assert.ok(name && path); const actual = realpathSync(path);
    return [name, { path: actual, sha256: sha256(regularBytes(dirname(actual), actual, 64 * 1024 * 1024)) }];
  }));
  save(evidence, 'launch.json', { schema: 'keeper-rust-facts-launch-v1', root, sourceProfile: 'linux-x86_64-debug-all-targets-v1', repositoryAdmission: false, node: process.version, executor: 'node-or-bun@0.3.0', identities, snapshots: original });
  async function run(label: string, command: string, args: readonly string[], maximum: number, accepted: readonly number[]): Promise<ProcessRunResult> {
    const request = { command, args, cwd: root, environment, timeoutMs: 60_000, maxCaptureBytesTotal: maximum, strictUtf8: true };
    let result: ProcessRunResult;
    try { result = await executor.run(request); }
    catch (error) {
      const failure = isProcessRuntimeError(error) ? error : undefined;
      if (failure?.output) {
        writeFileSync(join(evidence, `${label}.stdout`), failure.output.stdout, { flag: 'wx', mode: 0o600 });
        writeFileSync(join(evidence, `${label}.stderr`), failure.output.stderr, { flag: 'wx', mode: 0o600 });
      }
      save(evidence, `${label}.json`, { status: 'failed', code: failure?.code ?? null, facts: failure?.facts ?? null });
      throw error;
    }
    writeFileSync(join(evidence, `${label}.stdout`), result.stdout, { flag: 'wx', mode: 0o600 });
    writeFileSync(join(evidence, `${label}.stderr`), result.stderr, { flag: 'wx', mode: 0o600 });
    save(evidence, `${label}.json`, { status: 'completed', command, args, timeoutMs: request.timeoutMs, maxCaptureBytesTotal: maximum, strictUtf8: true, exitCode: result.exitCode, signal: result.signal, facts: result.facts });
    assert.equal(result.signal, null, `${label} signal`);
    assert.ok(result.exitCode !== null && accepted.includes(result.exitCode), `${label} exit ${result.exitCode}`);
    return result;
  }
  const compiler = (await run('rustc', options.rustc, ['--version', '--verbose'], 64 * 1024, [0])).stdout;
  const cargo: { manifest: string; stdout: string; sha256: string }[] = [];
  for (const directory of ['fixture-oracle', 'init-fixture']) {
    const manifest = `${directory}/Cargo.toml`;
    const result = await run(`cargo-${directory}`, options.cargo, ['metadata', '--format-version', '1', '--locked', '--offline', '--no-deps', '--manifest-path', manifest], 4 * 1024 * 1024, [0]);
    cargo.push({ manifest, stdout: result.stdout, sha256: sha256(result.stdout) });
  }
  assert.deepEqual(snapshots(root), original, 'Cargo inputs changed during metadata');
  save(evidence, 'observations.json', { schema: 'keeper-rust-tool-observations-v1', compiler, cargo, snapshots: original });
  const observed = await run('producer', options.producer, [root, join(evidence, 'observations.json')], 4 * 1024 * 1024, [0, 1]);
  const report = parsed(observed.stdout);
  assert.equal(report['schema'], 'keeper-rust-source-facts-v2');
  assert.equal(report['repositoryAdmission'], false);
  assert.equal(report['complete'], observed.exitCode === 0, 'original source outcome mismatch');
  const files = report['snapshots'];
  assert.ok(files !== null && typeof files === 'object' && !Array.isArray(files));
  for (const [path, digest] of Object.entries(files)) {
    assert.equal(typeof digest, 'string');
    assert.equal(sha256(regularBytes(root, path, 2 * 1024 * 1024)), digest, 'original parsed bytes changed');
  }
  assert.deepEqual(snapshots(root), original);
  const architecture = checkRustArchitecture(report);
  save(evidence, 'source-result.json', { sourceComplete: report['complete'], repositoryAdmission: false, architecture, producerStdoutSha256: sha256(observed.stdout), snapshots: files });
  return report;
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [root, evidence, rustc, cargo, producer, cargoHome, ...extra] = process.argv.slice(2);
  assert.ok(root && evidence && rustc && cargo && producer && cargoHome && extra.length === 0, 'usage: collect.ts ROOT EVIDENCE RUSTC CARGO PRODUCER CARGO_HOME');
  const report = await collect({ root, evidence, rustc, cargo, producer, cargoHome });
  process.stdout.write(`${JSON.stringify({ complete: report['complete'], repositoryAdmission: false, evidence })}\n`);
  if (report['complete'] !== true) process.exitCode = 1;
}
