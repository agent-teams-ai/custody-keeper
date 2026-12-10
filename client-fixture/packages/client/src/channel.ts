import { Duplex } from 'node:stream';
import type { NativeMessage, TransportWrite } from '@custody-fixture/contract';

const LIMIT = 64 * 1024;
const TOTAL_LIMIT = 1024 * 1024;

/** Finite framing and pending events. Loss is terminal and never a receipt. */
export class Channel {
  readonly stream: Duplex | undefined;
  eof = false;
  fault: string | null = null;
  private bytes = Buffer.alloc(0);
  private total = 0;
  private pendingBytes = 0;
  private pendingWrites = 0;
  private readonly events: { value: NativeMessage; bytes: number }[] = [];
  private waiter: { resolve: (value: NativeMessage) => void; reject: (error: Error) => void; timer: NodeJS.Timeout } | undefined;
  private ended = false;
  private readonly accept: (value: unknown, bytes: number) => void;
  private readonly failed: (error: Error) => void;

  constructor(stream: Duplex | undefined, accept: (value: unknown, bytes: number) => void, failed: (error: Error) => void) {
    this.stream = stream;
    this.accept = accept;
    this.failed = failed;
    if (!stream) {
      queueMicrotask(() => { this.fail(new Error('private_duplex_bootstrap_unavailable_outcome_unknown')); });
      return;
    }
    stream.on('data', (chunk: unknown) => {
      try { this.receive(chunk); } catch (error) { this.fail(error); }
    });
    stream.once('end', () => {
      this.eof = true;
      if (this.bytes.length) { this.fail(new Error('incomplete_native_frame')); }
      this.finish();
    });
    stream.once('error', (error: Error) => { this.fail(error); });
    stream.once('close', () => { this.finish(); });
  }

  private receive(chunk: unknown): void {
    if (this.ended) { return; }
    if (!Buffer.isBuffer(chunk) || chunk.length > LIMIT) { throw new Error('native_chunk_limit'); }
    this.total += chunk.length;
    if (this.total > TOTAL_LIMIT) { throw new Error('native_total_limit'); }
    // At most one prior partial line plus one bounded Node chunk is allocated.
    const incoming = Buffer.concat([this.bytes, chunk]);
    let offset = 0;
    for (;;) {
      const end = incoming.indexOf(10, offset);
      if (end < 0) { break; }
      const size = end - offset + 1;
      if (size > LIMIT) { throw new Error('native_frame_limit'); }
      const encoded = incoming.subarray(offset, end);
      const decoded = new TextDecoder('utf-8', { fatal: true }).decode(encoded);
      const value: unknown = JSON.parse(decoded);
      this.accept(value, size);
      offset = end + 1;
    }
    this.bytes = Buffer.from(incoming.subarray(offset));
    if (this.bytes.length >= LIMIT) { throw new Error('native_frame_limit'); }
  }

  enqueue(value: NativeMessage, bytes: number): void {
    const waiter = this.waiter;
    if (waiter) {
      this.waiter = undefined;
      clearTimeout(waiter.timer);
      waiter.resolve(value);
    } else {
      if (bytes > LIMIT - this.pendingBytes || this.events.length >= 64) { throw new Error('native_event_queue_limit'); }
      this.events.push({ value, bytes });
      this.pendingBytes += bytes;
    }
  }

  next(timeoutMs = 5000): Promise<NativeMessage> {
    if (!Number.isSafeInteger(timeoutMs) || timeoutMs < 1 || timeoutMs > 60000) { return Promise.reject(new Error('bounded_local_wait_required')); }
    if (this.waiter) { return Promise.reject(new Error('one_event_reader_required')); }
    const next = this.events.shift();
    if (next) { this.pendingBytes -= next.bytes; return Promise.resolve(next.value); }
    if (this.ended) { return Promise.reject(new Error(this.fault ?? 'native_control_closed')); }
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.waiter = undefined;
        reject(new Error('local_observation_timeout_native_outcome_unknown'));
      }, timeoutMs);
      this.waiter = { resolve, reject, timer };
    });
  }

  write(value: unknown): Promise<TransportWrite> {
    const stream = this.stream;
    if (this.ended || !stream || stream.destroyed) { return Promise.reject(new Error('native_control_closed_outcome_unknown')); }
    const bytes = Buffer.from(`${JSON.stringify(value)}\n`);
    if (bytes.length > LIMIT || this.pendingWrites + bytes.length > LIMIT) { return Promise.reject(new Error('client_write_queue_limit')); }
    this.pendingWrites += bytes.length;
    return new Promise((resolve, reject) => {
      let settled = false;
      const finish = (error?: Error | null): void => {
        if (settled) { return; }
        settled = true;
        clearTimeout(timer);
        this.pendingWrites -= bytes.length;
        if (error) { reject(new Error('control_write_failed_native_outcome_unknown', { cause: error })); }
        else { resolve(Object.freeze({ bytes: bytes.length, boundary: 'local-control-stream', nativeAcceptance: 'unobserved' })); }
      };
      const timer = setTimeout(() => {
        const error = new Error('control_write_timeout_native_outcome_unknown');
        finish(error);
        this.fail(error);
      }, 3000);
      try { stream.write(bytes, finish); }
      catch (error) {
        finish(error instanceof Error ? error : new Error('control_write_failure'));
        this.fail(error);
      }
    });
  }

  fail(reason: unknown): void {
    const error = reason instanceof Error ? reason : new Error('native_transport_failure');
    this.fault ??= error.message;
    this.failed(error);
    this.stream?.destroy();
    this.finish();
  }

  disconnect(): void { this.stream?.destroy(); this.finish(); }

  private finish(): void {
    if (this.ended) { return; }
    this.ended = true;
    const error = new Error(this.fault ?? 'native_control_closed_outcome_unknown');
    this.failed(error);
    const waiter = this.waiter;
    this.waiter = undefined;
    if (waiter) { clearTimeout(waiter.timer); waiter.reject(error); }
  }
}
