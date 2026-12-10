import { createHash } from 'node:crypto';
import { constants } from 'node:fs';
import { chmod, lstat, mkdir, open, writeFile } from 'node:fs/promises';
import { dirname, isAbsolute, join, resolve } from 'node:path';
import { isDeepStrictEqual } from 'node:util';
import { FIXTURE_PROFILE } from '@custody-fixture/contract';
import type { BootstrapClose, DispatchPermit, FixtureArtifact, FixtureController, JsonObject, NativeDeadline, Prepared } from '@custody-fixture/contract';
import { binding, deadline, integer, jsonObject, key, message, object, text } from './decode.js';
import type { OpenFixtureOptions } from './selection.js';

/** Explicit support for the closed disposable native TEST, never production. */
export interface PrepareDevelopmentFixtureOptions {
  readonly selection: 'development-fixture' | 'production';
  readonly evidenceRoot: string;
  readonly name: string;
  readonly artifact: FixtureArtifact;
  readonly docker: string;
  readonly curl: string;
  readonly endpoint: string;
  readonly mode?: 'hold' | 'echo' | 'node_document';
  readonly replyLoss?: 'start' | 'input_progress';
}
export interface DevelopmentFixture {
  readonly name: string;
  readonly root: string;
  readonly configurationPath: string;
  readonly configurationSha256: string;
  readonly config: JsonObject;
  readonly artifact: FixtureArtifact;
  readonly options: OpenFixtureOptions & { readonly selection: 'development-fixture'; readonly mode: 'create_new' };
}
export interface DevelopmentWriteObservation {
  readonly requestId: string;
  readonly requestedBytes: number;
  readonly pipeWrittenBytes: number;
  readonly outcome: 'pending' | 'not_written' | 'partial' | 'pipe_written';
  readonly effectOutcome: 'unknown';
}
export interface DevelopmentInitObservation {
  readonly attempt: string | null;
  readonly purpose: 'synthetic-workload' | null;
  readonly initPid: number;
  readonly childPid: number | null;
  readonly launches: number;
  readonly absoluteDeadline: NativeDeadline | null;
  readonly rootReaped: boolean;
  readonly groupGone: boolean;
  readonly stdinClosed: boolean;
  readonly rootExitCode: number | null;
  readonly rootExitSignal: number | null;
  readonly cleanupDebt: boolean;
  readonly outputDeliveryIncomplete: boolean;
  readonly writes: readonly DevelopmentWriteObservation[];
}
export interface OriginalDevelopmentObservation {
  readonly schema: 'keeper-development-observation-v1';
  readonly close: BootstrapClose;
  readonly attempt: string;
  readonly containerId: string;
  readonly imageId: string;
  readonly startFramesQueued: number;
  readonly writeFramesQueued: number;
  readonly acceptedDeadline: NativeDeadline | null;
  readonly finalInit: DevelopmentInitObservation | null;
  readonly latestInit: DevelopmentInitObservation | null;
  readonly release: {
    readonly cleanupDebt: boolean;
    readonly exactRemovalAcknowledged: boolean;
    readonly originalAbsentFromExactIdListing: boolean;
    readonly attachCliJoined: boolean;
    readonly attachCliPid: number | null;
    readonly attachCliExitCode: number | null;
    readonly initSettled: boolean;
  };
  readonly terminalJournalAcknowledged: boolean;
  /** Bounded original owner evidence; consumers use the typed observations. */
  readonly report: JsonObject;
}

function same(actual: unknown, expected: unknown, reason: string): void {
  if (!isDeepStrictEqual(actual, expected)) { throw new Error(reason); }
}
function absolute(value: unknown): string {
  const path = text(value, 4096);
  if (!isAbsolute(path)) { throw new Error('absolute_development_path_required'); }
  return path;
}
function boolean(value: unknown): boolean {
  if (typeof value !== 'boolean') { throw new Error('native_boolean_required'); }
  return value;
}
function nullableInteger(value: unknown, minimum = 0): number | null {
  return value === null ? null : integer(value, minimum);
}
function snapshotArtifact(value: unknown): FixtureArtifact {
  const raw = object(value), keeper = object(raw.keeper), init = object(raw.init);
  if (raw.kind !== 'native-development-fixture' || raw.protocolVersion !== 1 || raw.profile !== FIXTURE_PROFILE) { throw new Error('fixture_artifact_required'); }
  const imageId = text(raw.imageId, 71);
  const keeperPath = absolute(keeper.path), keeperSha = text(keeper.sha256, 64);
  const initPath = absolute(init.path), initSha = text(init.sha256, 64);
  if (!/^sha256:[a-f0-9]{64}$/u.test(imageId) || !/^[a-f0-9]{64}$/u.test(keeperSha) || !/^[a-f0-9]{64}$/u.test(initSha)) { throw new Error('exact_development_artifact_required'); }
  return Object.freeze({ kind: 'native-development-fixture', protocolVersion: 1, profile: FIXTURE_PROFILE, imageId,
    keeper: Object.freeze({ path: keeperPath, sha256: keeperSha }), init: Object.freeze({ path: initPath, sha256: initSha }) });
}

function developmentMode(value: unknown): 'hold' | 'echo' | 'node_document' {
  const mode = value === undefined ? 'hold' : value;
  if (mode !== 'hold' && mode !== 'echo' && mode !== 'node_document') {
    throw new Error('closed_development_mode_required');
  }
  return mode;
}

function requireSyntheticPurpose(value: unknown): void {
  if (value !== 'synthetic-workload') {
    throw new Error('original_permit_purpose_mismatch');
  }
}

/** Create only the private TEST configuration; the existing client owns launch. */
export async function prepareDevelopmentFixture(input: PrepareDevelopmentFixtureOptions): Promise<DevelopmentFixture> {
  const raw = object(input);
  if (raw.selection !== 'development-fixture') { throw new Error('production_fixture_selection_refused'); }
  if (process.platform !== 'linux') { throw new Error('selected_linux_fixture_required'); }
  if (Object.keys(raw).some(field => !['selection', 'evidenceRoot', 'name', 'artifact', 'docker', 'curl', 'endpoint', 'mode', 'replyLoss'].includes(field))) { throw new Error('unexpected_development_option'); }
  // Snapshot caller-owned values before any asynchronous filesystem operation.
  const name = key(raw.name), parent = resolve(absolute(raw.evidenceRoot));
  const root = join(parent, name);
  if (dirname(root) !== parent || root === parent) { throw new Error('one_development_attempt_directory_required'); }
  const artifact = snapshotArtifact(raw.artifact), docker = absolute(raw.docker), curl = absolute(raw.curl);
  const endpoint = text(raw.endpoint, 4096), suppliedMode = raw.mode, replyLoss = raw.replyLoss;
  const mode = developmentMode(suppliedMode);
  if (replyLoss !== undefined && replyLoss !== 'start' && replyLoss !== 'input_progress') { throw new Error('closed_reply_loss_required'); }
  if (!endpoint.startsWith('unix://') || !isAbsolute(endpoint.slice(7))) { throw new Error('development_unix_endpoint_required'); }
  const config: JsonObject = Object.freeze({ docker, curl, endpoint, image: artifact.imageId, evidence: root, attempt: name, mode,
    ...(replyLoss === undefined ? {} : { reply_loss: replyLoss }) });
  const bytes = Buffer.from(`${JSON.stringify(config)}\n`);
  if (bytes.length > 8192) { throw new Error('bounded_fixture_config_required'); }
  const parentMetadata = await lstat(parent);
  if (!parentMetadata.isDirectory() || parentMetadata.mode & 0o077 || parentMetadata.uid !== process.geteuid?.()) { throw new Error('private_development_parent_required'); }
  await mkdir(root, { mode: 0o700 });
  await chmod(root, 0o700);
  const configurationPath = join(root, 'config.json');
  await writeFile(configurationPath, bytes, { flag: 'wx', mode: 0o600 });
  const configurationSha256 = createHash('sha256').update(bytes).digest('hex');
  const options = Object.freeze({ selection: 'development-fixture' as const, artifact, configurationPath,
    configurationSha256, attempt: name, mode: 'create_new' as const });
  return Object.freeze({ name, root, configurationPath, configurationSha256, config, artifact, options });
}

/** Observe the retained bootstrap handle only; this performs no stop or recovery. */
export async function awaitOriginalDevelopmentClose(client: FixtureController): Promise<BootstrapClose> {
  let timer: NodeJS.Timeout | undefined;
  try {
    return await Promise.race([client.closed, new Promise<never>((_resolve, reject) => {
      timer = setTimeout(() => { reject(new Error('development_original_wait_budget')); }, 15000);
    })]);
  } finally { if (timer) { clearTimeout(timer); } }
}

async function originalReport(path: string): Promise<JsonObject> {
  const file = await open(path, constants.O_RDONLY | constants.O_NONBLOCK | constants.O_NOFOLLOW);
  try {
    const before = await file.stat();
    if (!before.isFile() || before.size > 65536) { throw new Error('bounded_original_report_required'); }
    const bytes = Buffer.alloc(65537);
    let length = 0;
    for (;;) {
      const read = await file.read(bytes, length, bytes.length - length);
      length += read.bytesRead;
      if (length > 65536) { throw new Error('bounded_original_report_required'); }
      if (read.bytesRead === 0) { break; }
    }
    const after = await file.stat();
    if (length !== before.size || after.size !== before.size || after.dev !== before.dev || after.ino !== before.ino
      || after.mtimeMs !== before.mtimeMs || after.ctimeMs !== before.ctimeMs) { throw new Error('original_report_changed'); }
    const parsed: unknown = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes.subarray(0, length)));
    return jsonObject(parsed);
  } finally { await file.close(); }
}

function writeObservation(value: unknown): DevelopmentWriteObservation {
  const raw = object(value), outcome = raw.outcome;
  if (outcome !== 'pending' && outcome !== 'not_written' && outcome !== 'partial' && outcome !== 'pipe_written') { throw new Error('native_write_outcome_required'); }
  if (raw.effect_outcome !== 'unknown') { throw new Error('native_write_effect_must_remain_unknown'); }
  const requestedBytes = integer(raw.requested_bytes), pipeWrittenBytes = integer(raw.pipe_written_bytes);
  if (requestedBytes > 16384 || pipeWrittenBytes > requestedBytes) { throw new Error('native_write_byte_bound'); }
  return Object.freeze({ requestId: key(raw.request_id), requestedBytes, pipeWrittenBytes, outcome, effectOutcome: 'unknown' });
}
function initObservation(value: unknown, attempt: string, prepared: Prepared, permit: DispatchPermit | undefined): DevelopmentInitObservation | null {
  if (value === null) { return null; }
  const raw = object(value), purpose = raw.purpose;
  if (raw.kind !== 'native_init_observation' || (purpose !== null && purpose !== 'synthetic-workload')) { throw new Error('native_init_observation_required'); }
  const observedAttempt = raw.attempt === null ? null : key(raw.attempt), initPid = integer(raw.init_pid, 1);
  if (observedAttempt !== null) { same(observedAttempt, attempt, 'original_init_attempt_mismatch'); }
  same(initPid, prepared.init_pid, 'original_init_pid_mismatch');
  const absoluteDeadline = raw.absolute_deadline === null ? null : deadline(raw.absolute_deadline);
  if (absoluteDeadline !== null) {
    if (!permit) { throw new Error('original_dispatch_permit_required'); }
    same(absoluteDeadline, permit.deadline, 'original_init_deadline_mismatch');
  }
  if (!Array.isArray(raw.writes) || raw.writes.length > 8) { throw new Error('bounded_native_write_observations_required'); }
  return Object.freeze({ attempt: observedAttempt, purpose, initPid, childPid: nullableInteger(raw.child_pid, 1), launches: integer(raw.launches),
    absoluteDeadline, rootReaped: boolean(raw.root_reaped), groupGone: boolean(raw.group_gone), stdinClosed: boolean(raw.stdin_closed),
    rootExitCode: nullableInteger(raw.root_exit_code, -2147483648), rootExitSignal: nullableInteger(raw.root_exit_signal, 1),
    cleanupDebt: boolean(raw.cleanup_debt), outputDeliveryIncomplete: boolean(raw.output_delivery_incomplete),
    writes: Object.freeze(raw.writes.map(writeObservation)) });
}

/** Report original technical observations, retaining false/null/unknown outcomes. */
export async function observeOriginalDevelopmentFixture(input: {
  readonly fixture: DevelopmentFixture;
  readonly client: FixtureController;
  readonly prepared: Prepared;
  readonly permit?: DispatchPermit;
}): Promise<OriginalDevelopmentObservation> {
  const { fixture, client } = input;
  const name = key(fixture.name), root = absolute(fixture.root), configurationPath = absolute(fixture.configurationPath);
  const configurationSha256 = text(fixture.configurationSha256, 64), imageId = text(fixture.artifact.imageId, 71);
  if (!/^[a-f0-9]{64}$/u.test(configurationSha256) || !/^sha256:[a-f0-9]{64}$/u.test(imageId)) { throw new Error('exact_original_fixture_required'); }
  same(configurationPath, join(root, 'config.json'), 'original_configuration_path_mismatch');
  const prepared = message(input.prepared);
  if (prepared.kind !== 'prepared') { throw new Error('original_prepared_required'); }
  same(client.reference, { attempt: name, purpose: 'synthetic-workload', evidenceRoot: root,
    configurationPath, configurationSha256, mode: 'create_new' }, 'original_client_reference_mismatch');
  same(prepared.binding.image_id, imageId, 'original_prepared_image_mismatch');
  const suppliedPermit = input.permit;
  let permit: DispatchPermit | undefined;
  if (suppliedPermit !== undefined) {
    requireSyntheticPurpose(suppliedPermit.purpose);
    permit = Object.freeze({ attempt: key(suppliedPermit.attempt), purpose: suppliedPermit.purpose,
      binding: binding(suppliedPermit.binding), deadline: deadline(suppliedPermit.deadline) });
    same(permit.attempt, name, 'original_permit_attempt_mismatch');
    same(permit.binding, prepared.binding, 'original_permit_binding_mismatch');
    same({ clock: permit.deadline.clock, boot_id: permit.deadline.boot_id, time_namespace: permit.deadline.time_namespace },
      { clock: prepared.clock_observation.clock, boot_id: prepared.clock_observation.boot_id, time_namespace: prepared.clock_observation.time_namespace }, 'original_permit_clock_mismatch');
  }
  const close = await awaitOriginalDevelopmentClose(client);
  const report = await originalReport(join(root, 'report.json'));
  if (report.kind !== 'host_keeper_test_observation' || report.scope !== 'live-owner-journal-test' || report.purpose !== 'synthetic-workload') { throw new Error('original_keeper_observation_required'); }
  same(report.attempt, name, 'original_report_attempt_mismatch');
  same(binding(report.binding), prepared.binding, 'original_report_binding_mismatch');
  same(report.keeper_pid, prepared.keeper_pid, 'original_report_keeper_mismatch');
  same(report.init_pid, prepared.init_pid, 'original_report_init_mismatch');
  same(report.container_id, prepared.binding.container_id, 'original_report_container_mismatch');
  same(report.image_id, imageId, 'original_report_image_mismatch');
  same(report.time_namespace, prepared.time_namespace, 'original_report_clock_mismatch');
  const acceptedDeadline = report.accepted_deadline === null ? null : deadline(report.accepted_deadline);
  if (acceptedDeadline !== null) {
    if (!permit) { throw new Error('original_dispatch_permit_required'); }
    same(acceptedDeadline, permit.deadline, 'original_report_deadline_mismatch');
  }
  const release = object(report.release);
  same(release.attach_cli_pid, prepared.attach_cli_pid, 'original_report_attach_mismatch');
  return Object.freeze({ schema: 'keeper-development-observation-v1', close, attempt: name,
    containerId: prepared.binding.container_id, imageId,
    startFramesQueued: integer(report.start_frames_queued), writeFramesQueued: integer(report.write_frames_queued), acceptedDeadline,
    finalInit: initObservation(report.init_observation, name, prepared, permit),
    latestInit: initObservation(report.latest_observation, name, prepared, permit),
    release: Object.freeze({ cleanupDebt: boolean(release.cleanup_debt), exactRemovalAcknowledged: boolean(release.exact_removal_acknowledged),
      originalAbsentFromExactIdListing: boolean(release.original_absent_from_exact_id_listing), attachCliJoined: boolean(release.attach_cli_joined),
      attachCliPid: nullableInteger(release.attach_cli_pid, 1), attachCliExitCode: nullableInteger(release.attach_cli_exit_code, -2147483648), initSettled: boolean(release.init_settled) }),
    terminalJournalAcknowledged: boolean(report.terminal_journal_acknowledged), report });
}
