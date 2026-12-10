import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';

const FRAME_LIMIT = 8192;
const INPUT_LIMIT = 16384;
let outputBytes = 0;
const record = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

async function send(value: unknown): Promise<void> {
  const bytes = Buffer.from(`${JSON.stringify(value)}\n`);
  outputBytes += bytes.length;
  if (outputBytes > FRAME_LIMIT) throw new Error('node_output_limit');
  await new Promise<void>((resolve, reject) => process.stdout.write(bytes, error => error ? reject(error) : resolve()));
}

async function* frames(): AsyncGenerator<unknown, void, unknown> {
  let pending = Buffer.alloc(0), total = 0;
  for await (const chunk of process.stdin) {
    if (!Buffer.isBuffer(chunk)) throw new Error('node_bytes_required');
    total += chunk.length;
    if (total > INPUT_LIMIT || pending.length + chunk.length > FRAME_LIMIT) throw new Error('node_input_limit');
    pending = Buffer.concat([pending, chunk]);
    for (;;) {
      const end = pending.indexOf(10);
      if (end < 0) break;
      const line = pending.subarray(0, end); pending = pending.subarray(end + 1);
      const value: unknown = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(line));
      yield value;
    }
  }
  if (pending.length) throw new Error('node_incomplete_input');
}

interface Payload {
  run(read: (request: Readonly<Record<string, unknown>>) => Promise<unknown>, scenario: 'positive' | 'revocation'): Promise<unknown>;
}
const isPayload = (value: unknown): value is Payload => record(value) && typeof value['run'] === 'function';

const input = frames();
try {
  if (process.version !== 'v24.22.3') throw new Error('node_version_refused');
  const expected = (await readFile('/fixture/node-payload.sha256', 'utf8')).trim();
  if (!/^[a-f0-9]{64}$/u.test(expected)) throw new Error('node_image_expectation_refused');
  const first = await input.next();
  if (first.done || !record(first.value)) throw new Error('node_load_required');
  const load = first.value;
  if (Object.keys(load).sort().join(',') !== 'kind,scenario,source_base64' || load['kind'] !== 'load'
    || (load['scenario'] !== 'positive' && load['scenario'] !== 'revocation')
    || typeof load['source_base64'] !== 'string' || load['source_base64'].length > 5500) throw new Error('node_load_refused');
  const source = Buffer.from(load['source_base64'], 'base64');
  if (source.length > 4096 || source.toString('base64') !== load['source_base64']) throw new Error('node_source_refused');
  if (createHash('sha256').update(source).digest('hex') !== expected) throw new Error('payload_digest_mismatch');
  await send({ kind: 'payload_verified', digest: expected, node: process.version });
  // First guest evaluation occurs only in the already-confined original child,
  // after matching the immutable image expectation to the received byte copy.
  const loaded: unknown = await import(`data:text/javascript;base64,${source.toString('base64')}`);
  if (!isPayload(loaded)) throw new Error('node_exports_refused');
  let requestId = 0;
  const result = await loaded.run(async request => {
    requestId += 1;
    if (requestId > 4) throw new Error('node_request_limit');
    await send({ kind: 'document_request', request_id: requestId, request });
    const next = await input.next();
    if (next.done || !record(next.value) || next.value['kind'] !== 'document_response'
      || next.value['request_id'] !== requestId) throw new Error('node_response_refused');
    return next.value;
  }, load['scenario']);
  await send({ kind: 'done', result });
  // Retain the same Node child until the original native owner closes input.
  // This is neither a second lifetime manager nor a guest cleanup receipt.
  if (!(await input.next()).done) throw new Error('node_unexpected_trailing_input');
} catch (error) {
  const reason = error instanceof Error && error.message === 'payload_digest_mismatch'
    ? 'payload_digest_mismatch' : 'node_fixture_refused';
  await send({ kind: 'refused', reason }).catch(() => undefined);
  process.exitCode = 2;
} finally {
  process.stdin.destroy();
  await input.return(undefined).catch(() => undefined);
}
