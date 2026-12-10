import { spawn, type ChildProcess } from 'node:child_process';
import { Duplex, type Readable } from 'node:stream';
import { FIXTURE_PROFILE, FIXTURE_SCHEMA } from '@custody-fixture/contract';
import type { BootstrapClose, DispatchPermit, FixtureController, HelloAck, NativeMessage, Prepared, RecoveryReference, TransportWrite } from '@custody-fixture/contract';
import { Channel } from './channel.js';
import { correlate } from './correlation.js';
import { hello, integer, key, message } from './decode.js';
import { select, type OpenFixtureOptions } from './selection.js';
export type { OpenFixtureOptions } from './selection.js';

/** The original keeper bootstrap handle, never Docker or journal custody. */
class FixtureClient implements FixtureController {
  readonly reference: RecoveryReference;
  readonly connected: Promise<HelloAck>;
  readonly prepared: Promise<Prepared>;
  readonly closed: Promise<BootstrapClose>;
  private readonly connection = Promise.withResolvers<HelloAck>();
  private readonly preparation = Promise.withResolvers<Prepared>();
  private readonly completion = Promise.withResolvers<BootstrapClose>();
  private readonly child: ChildProcess;
  private readonly channel: Channel;
  private acknowledged = false;
  private originalPrepared: Prepared | undefined;
  private originalPermit: DispatchPermit | undefined;
  private originalBudget: number | undefined;
  private ended = false;
  private stdoutEof = false;
  private stderrEof = false;
  private stdoutBytes = 0;
  private stderrBytes = 0;
  private diagnostics = '';
  private diagnosticBytes = 0;
  private spawnError: string | null = null;

  constructor(child: ChildProcess, control: Duplex | undefined, reference: RecoveryReference, imageId: string, signal?: AbortSignal) {
    this.child = child;
    this.reference = reference;
    this.connected = this.connection.promise;
    this.prepared = this.preparation.promise;
    this.closed = this.completion.promise;
    void this.connected.catch(() => {});
    void this.prepared.catch(() => {});
    this.channel = new Channel(control, (value, size) => { this.receive(value, size, imageId); }, error => {
      this.connection.reject(error);
      this.preparation.reject(error);
    });
    const helloTimer = setTimeout(() => { this.channel.fail(new Error('hello_timeout_custody_unknown')); }, 3000);
    const readyTimer = setTimeout(() => { this.channel.fail(new Error('ready_timeout_custody_unknown')); }, 35000);
    void this.connected.finally(() => { clearTimeout(helloTimer); }).catch(() => {});
    void this.prepared.finally(() => { clearTimeout(readyTimer); }).catch(() => {});
    if (reference.mode === 'cleanup_only_recovery') { this.preparation.reject(new Error('cleanup_only_has_no_prepared_workload')); }
    this.capture(child.stdout, 'stdout');
    this.capture(child.stderr, 'stderr');
    const abort = () => { this.channel.fail(new Error('controller_cancelled_custody_unknown')); };
    signal?.addEventListener('abort', abort, { once: true });
    child.once('error', (error: Error) => { this.spawnError = error.message; this.channel.fail(error); });
    child.once('close', (exitCode, exitSignal) => {
      this.ended = true;
      clearTimeout(helloTimer);
      clearTimeout(readyTimer);
      signal?.removeEventListener('abort', abort);
      this.completion.resolve(Object.freeze({ exitCode, signal: exitSignal, spawnError: this.spawnError,
        stdoutEof: this.stdoutEof, stderrEof: this.stderrEof, controlEof: this.channel.eof,
        controlFault: this.channel.fault, stdoutBytes: this.stdoutBytes, stderrBytes: this.stderrBytes, diagnostics: this.diagnostics }));
    });
    if (signal?.aborted === true) { abort(); }
    else { void this.channel.write({ kind: 'keeper_client_hello', schema: FIXTURE_SCHEMA, versions: [1],
      selection: 'development-fixture', profile: FIXTURE_PROFILE, attempt: reference.attempt,
      purpose: reference.purpose, mode: reference.mode, configuration_sha256: reference.configurationSha256 }).catch((error: unknown) => { this.channel.fail(error); }); }
  }

  private capture(stream: Readable | null, name: 'stdout' | 'stderr'): void {
    if (!stream) { this.channel.fail(new Error('bootstrap_pipe_missing_outcome_unknown')); return; }
    stream.on('data', (value: unknown) => {
      if (!Buffer.isBuffer(value)) { this.channel.fail(new Error('bootstrap_bytes_required')); return; }
      if (name === 'stdout') { this.stdoutBytes += value.length; } else { this.stderrBytes += value.length; }
      if (value.length > 65536 - this.diagnosticBytes) { this.channel.fail(new Error('bootstrap_diagnostic_limit')); return; }
      this.diagnosticBytes += value.length;
      this.diagnostics += value.toString('utf8');
    });
    stream.once('end', () => { if (name === 'stdout') { this.stdoutEof = true; } else { this.stderrEof = true; } });
    stream.once('error', (error: Error) => { this.channel.fail(error); });
  }

  private receive(value: unknown, size: number, imageId: string): void {
    if (!this.acknowledged) {
      const ack = hello(value, this.reference);
      this.acknowledged = true;
      this.connection.resolve(ack);
      return;
    }
    const decoded = message(value);
    if (decoded.kind === 'prepared') {
      if (this.reference.mode !== 'create_new' || this.originalPrepared || decoded.binding.image_id !== imageId
        || decoded.keeper_pid !== this.child.pid) { throw new Error('original_prepared_identity_mismatch'); }
      this.originalPrepared = decoded;
      this.preparation.resolve(decoded);
      return;
    }
    correlate(decoded, this.originalPrepared, this.originalPermit, this.reference);
    this.channel.enqueue(decoded, size);
  }

  nextEvent(timeoutMs = 5000): Promise<NativeMessage> { return this.channel.next(timeoutMs); }

  async dispatch(budgetMs: number): Promise<{ readonly permit: DispatchPermit; readonly transport: TransportWrite }> {
    integer(budgetMs, 100);
    if (budgetMs > 5000) { throw new Error('native_workload_budget_limit'); }
    const prepared = await this.prepared;
    if (this.originalPermit && this.originalBudget !== budgetMs) { throw new Error('original_dispatch_budget_conflict'); }
    if (!this.originalPermit) {
      const stamp = prepared.clock_observation;
      const expiry = integer(stamp.observed_ms + budgetMs, 1);
      this.originalPermit = Object.freeze({ attempt: this.reference.attempt, purpose: this.reference.purpose,
        binding: prepared.binding, deadline: Object.freeze({ clock: stamp.clock, boot_id: stamp.boot_id,
          time_namespace: stamp.time_namespace, expires_ms: expiry }) });
      this.originalBudget = budgetMs;
    }
    const permit = this.originalPermit;
    const transport = await this.channel.write({ protocol_version: 1, request: { kind: 'dispatch', permit } });
    return Object.freeze({ permit, transport });
  }

  async write(requestId: string, bytes: Uint8Array): Promise<TransportWrite> {
    if (!this.originalPermit) { throw new Error('original_dispatch_required'); }
    key(requestId);
    if (!(bytes instanceof Uint8Array) || !bytes.byteLength || bytes.byteLength > 16384) { throw new Error('native_input_limit'); }
    return this.channel.write({ protocol_version: 1, request: { kind: 'write', request_id: requestId, bytes_hex: Buffer.from(bytes).toString('hex') } });
  }

  async query(): Promise<TransportWrite> {
    await this.connected;
    return this.channel.write({ protocol_version: 1, request: { kind: 'query' } });
  }
  async stop(): Promise<TransportWrite> {
    await this.connected;
    return this.channel.write({ protocol_version: 1, request: { kind: 'stop' } });
  }
  /** Close only this controller channel. Native owns stop/reconciliation. */
  disconnect(): void { this.channel.disconnect(); }
  /** Crash this retained TEST bootstrap Child; never a PID lookup. */
  crashBootstrapForTest(): void {
    if (this.ended || this.child.exitCode !== null || this.child.signalCode !== null) { throw new Error('original_bootstrap_already_exited'); }
    if (!this.child.kill('SIGKILL')) { throw new Error('original_bootstrap_signal_not_sent'); }
  }
}

export async function openFixtureClient(options: OpenFixtureOptions): Promise<FixtureController> {
  const selected = await select(options);
  const { reference } = selected;
  if (selected.signal?.aborted === true) { throw new Error('cancelled_before_bootstrap'); }
  const child = spawn(selected.keeperPath, ['--config', reference.configurationPath, '--control-fd', '3'], {
    cwd: reference.evidenceRoot, env: { PATH: '/usr/bin:/bin' }, stdio: ['ignore', 'pipe', 'pipe', 'pipe'],
  });
  const control = child.stdio[3];
  if (control && !(control instanceof Duplex)) {control.destroy(); }
  // Once spawn returns its original Child, retain that owner and its close
  // observation even when bootstrap transport creation failed.
  return new FixtureClient(child, control instanceof Duplex ? control : undefined, reference, selected.imageId, selected.signal);
}
