import { createHash } from 'node:crypto';
import { constants } from 'node:fs';
import { lstat, open } from 'node:fs/promises';
import { isAbsolute } from 'node:path';
import type { FixtureArtifact, FixtureMode, RecoveryReference } from '@custody-fixture/contract';
import { FIXTURE_PROFILE } from '@custody-fixture/contract';
import { key, object, text } from './decode.js';

export interface OpenFixtureOptions {
  readonly selection: 'development-fixture' | 'production';
  readonly artifact: FixtureArtifact;
  readonly configurationPath: string;
  readonly configurationSha256: string;
  readonly attempt: string;
  readonly mode: FixtureMode;
  readonly signal?: AbortSignal;
}
interface Selected {
  readonly reference: RecoveryReference;
  readonly keeperPath: string;
  readonly imageId: string;
  readonly signal: AbortSignal | undefined;
}

function requireArtifact(value: {
  readonly kind: unknown;
  readonly protocolVersion: unknown;
  readonly profile: unknown;
}): void {
  if (value.kind !== 'native-development-fixture' || value.protocolVersion !== 1 || value.profile !== FIXTURE_PROFILE) {
    throw new Error('fixture_artifact_required');
  }
}

function requireMode(value: unknown): asserts value is FixtureMode {
  if (value !== 'create_new' && value !== 'cleanup_only_recovery') {
    throw new Error('fixture_mode_required');
  }
}

function requireUncancelledBootstrap(signal: AbortSignal | undefined): void {
  if (signal?.aborted === true) {
    throw new Error('cancelled_before_bootstrap');
  }
}

async function verifyBinary(path: string, expected: string): Promise<void> {
  if (!isAbsolute(path) || !/^[a-f0-9]{64}$/u.test(expected)) { throw new Error('exact_binary_identity_required'); }
  const file = await open(path, constants.O_RDONLY | constants.O_NONBLOCK | constants.O_NOFOLLOW);
  try {
    const before = await file.stat();
    if (!before.isFile() || before.size > 64 * 1024 * 1024 || !(before.mode & 0o111)) { throw new Error('bounded_executable_required'); }
    const hash = createHash('sha256');
    const block = Buffer.alloc(65536);
    let total = 0;
    for (;;) {
      const read = await file.read(block);
      if (!read.bytesRead) { break; }
      total += read.bytesRead;
      if (total > before.size) { throw new Error('executable_changed'); }
      hash.update(block.subarray(0, read.bytesRead));
    }
    const after = await file.stat();
    if (total !== before.size || after.size !== before.size || after.mtimeMs !== before.mtimeMs
      || after.ctimeMs !== before.ctimeMs || after.dev !== before.dev || after.ino !== before.ino
      || hash.digest('hex') !== expected) { throw new Error('executable_digest_mismatch'); }
  } finally { await file.close(); }
}

async function readConfiguration(configurationPath: string): Promise<Buffer> {
  const file = await open(configurationPath, constants.O_RDONLY | constants.O_NONBLOCK | constants.O_NOFOLLOW);
  try {
    const metadata = await file.stat();
    if (!metadata.isFile() || metadata.size > 8192) { throw new Error('bounded_fixture_config_required'); }
    const buffer = Buffer.alloc(8193);
    let length = 0;
    for (;;) {
      const read = await file.read(buffer, length, buffer.length - length);
      length += read.bytesRead;
      if (length > 8192) { throw new Error('bounded_fixture_config_required'); }
      if (read.bytesRead === 0) { break; }
    }
    const bytes = buffer.subarray(0, length);
    const after = await file.stat();
    if (length !== metadata.size || after.size !== metadata.size || after.dev !== metadata.dev
      || after.ino !== metadata.ino || after.mtimeMs !== metadata.mtimeMs || after.ctimeMs !== metadata.ctimeMs) { throw new Error('fixture_config_changed'); }
    return bytes;
  } finally { await file.close(); }
}

/** All fixture/tuple/config refusals happen before creating a keeper process. */
export async function select(options: OpenFixtureOptions): Promise<Selected> {
  if (options.selection !== 'development-fixture') { throw new Error('production_fixture_selection_refused'); }
  if (process.platform !== 'linux') { throw new Error('selected_linux_fixture_required'); }
  const artifact = options.artifact;
  requireArtifact(artifact);
  // Snapshot every caller-owned scalar before the first asynchronous operation.
  const imageId = text(artifact.imageId, 71);
  const keeperPath = text(artifact.keeper.path, 4096), keeperHash = text(artifact.keeper.sha256, 64);
  const initPath = text(artifact.init.path, 4096), initHash = text(artifact.init.sha256, 64);
  const configurationPath = text(options.configurationPath, 4096), configurationSha256 = text(options.configurationSha256, 64);
  const mode = options.mode, signal = options.signal, attempt = key(options.attempt);
  if (!/^sha256:[a-f0-9]{64}$/u.test(imageId)) { throw new Error('exact_fixture_image_required'); }
  requireMode(mode);
  requireUncancelledBootstrap(signal);
  if (!isAbsolute(configurationPath)) { throw new Error('absolute_fixture_config_required'); }
  const bytes = await readConfiguration(configurationPath);
  if (createHash('sha256').update(bytes).digest('hex') !== configurationSha256) { throw new Error('fixture_config_digest_mismatch'); }
  const parsed: unknown = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes));
  const config = object(parsed);
  const evidenceRoot = text(config.evidence, 4096);
  if (config.attempt !== attempt || config.image !== imageId || !isAbsolute(evidenceRoot)) { throw new Error('fixture_config_identity_mismatch'); }
  const recovering = typeof config.recovery === 'string';
  if (recovering !== (mode === 'cleanup_only_recovery')) { throw new Error('fixture_recovery_mode_mismatch'); }
  const root = await lstat(evidenceRoot);
  if (!root.isDirectory() || root.mode & 0o077 || root.uid !== process.geteuid?.()) { throw new Error('private_fixture_root_required'); }
  await verifyBinary(keeperPath, keeperHash);
  await verifyBinary(initPath, initHash);
  requireUncancelledBootstrap(signal);
  return Object.freeze({ keeperPath, imageId, signal, reference: Object.freeze({ attempt, purpose: 'synthetic-workload',
    evidenceRoot, configurationPath, configurationSha256, mode }) });
}
