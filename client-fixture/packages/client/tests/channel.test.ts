import assert from 'node:assert/strict';
import { Duplex } from 'node:stream';
import { test } from 'node:test';
import { Channel } from '../dist/channel.js';

// The original white-box stream test belongs to the SDK package whose emitted
// private implementation it exercises. No private package export is added.
async function bounded<T>(operation: Promise<T>, milliseconds = 5000): Promise<T> {
  let timer: NodeJS.Timeout | undefined;
  try {
    return await Promise.race([operation, new Promise<never>((_resolve, reject) => {
      timer = setTimeout(() => reject(new Error('boundary_test_wait_budget')), milliseconds);
    })]);
  } finally { if (timer) clearTimeout(timer); }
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
