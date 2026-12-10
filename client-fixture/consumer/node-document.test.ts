import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readdir, stat } from 'node:fs/promises';
import { join } from 'node:path';
import { test } from 'node:test';
import type { JsonObject, NativeMessage } from '@custody-fixture/contract';
import { ArtifactError } from '@extension-foundation/node-artifact';
import { captureNodePayload } from './signed-node.js';
import { bounded, complete, environment, evidence, finish, inspect, next, object, prepare, rescue, result, save, start, type Client } from './support.js';

/** Independent reader for the fixed guest document protocol, over native output. */
function guest(client: Client) {
  let pending = '', bytes = 0;
  const queued: JsonObject[] = [], retained: JsonObject[] = [];
  function capture(event: NativeMessage): void {
    if (event.kind !== 'init_output') return;
    assert.equal(event.output.stream, 'stdout', 'the fixed Node guest emits no diagnostics');
    assert.equal(typeof event.output.bytes_hex, 'string');
    assert.ok(typeof event.output.bytes_hex === 'string');
    const chunk = Buffer.from(event.output.bytes_hex, 'hex'); bytes += chunk.length;
    assert.ok(bytes <= 8192, 'native guest output bound');
    pending += new TextDecoder('utf-8', { fatal: true }).decode(chunk);
    for (;;) {
      const end = pending.indexOf('\n'); if (end < 0) break;
      const value: unknown = JSON.parse(pending.slice(0, end)); pending = pending.slice(end + 1);
      const frame = object(value);
      assert.ok(retained.length < 16);
      queued.push(frame); retained.push(frame);
    }
  }
  return {
    retained,
    bytes: () => bytes,
    async read(): Promise<JsonObject> {
      while (queued.length === 0) capture(await next(client));
      const value = queued.shift(); assert.ok(value); return value;
    },
    async observe(): Promise<JsonObject> {
      await client.query();
      for (;;) {
        const event = await next(client); capture(event);
        if (event.kind === 'init_result' && event.result.request_id === 'observe') return object(event.result.observation);
      }
    },
  };
}

function assertProfile(raw: unknown, image: string): void {
  const actual = object(raw), config = object(actual.Config), host = object(actual.HostConfig);
  assert.equal(actual.Image, image);
  assert.equal(config.User, '65532:65532');
  assert.equal(host.NetworkMode, 'none'); assert.equal(host.ReadonlyRootfs, true);
  assert.equal(host.Privileged, false); assert.deepEqual(host.CapDrop, ['ALL']);
  assert.deepEqual(host.SecurityOpt, ['no-new-privileges']);
  assert.equal(host.Memory, 134217728); assert.equal(host.PidsLimit, 64); assert.equal(host.NanoCpus, 1000000000);
  assert.deepEqual(host.Tmpfs, { '/tmp': 'rw,noexec,nosuid,nodev,size=32m' });
  const mounts = actual.Mounts; assert.ok(Array.isArray(mounts));
  assert.equal(mounts.filter(mount => object(mount).Type === 'bind').length, 0);
}

async function exercise(scenario: 'positive' | 'changed-bytes' | 'revocation' | 'bad-signature'): Promise<void> {
  const capture = await captureNodePayload(environment('CUSTODY_TS_NODE_SIGNED_INPUT'), scenario, scenario === 'bad-signature');
  const original = capture.bytes;
  assert.ok(original.length > 0 && original.length <= 4096);
  const expectedDigest = environment('CUSTODY_TS_NODE_EXPECTED_SHA');
  assert.equal(createHash('sha256').update(original).digest('hex'), expectedDigest);
  // Only this independently known source is expected by the read-only image.
  const transferred = scenario === 'changed-bytes' ? Buffer.concat([original, Buffer.from('\n// changed bytes\n')]) : original;
  const fixture = await prepare(`ts-node-${scenario}`, 'node_document', {}, environment('CUSTODY_TS_NODE_ARTIFACT'));
  const client = await start(fixture);
  let acceptedReads = 0, current = true;
  const decisions: JsonObject[] = [];
  const expectedDocument = { revision: 7, text: 'document supplied by the host-only TEST receiver' };
  try {
    const prepared = await bounded(client.prepared);
    const observedContainer = inspect(fixture, prepared.binding.container_id);
    assert.equal(observedContainer.length, 1); assertProfile(observedContainer[0], fixture.artifact.imageId);
    const dispatch = await client.dispatch(5000);
    const launched = await result(client, 'original-start');
    assert.equal(launched.launches, 1);
    const output = guest(client);
    const transport = await client.write('node-load', Buffer.from(`${JSON.stringify({ kind: 'load', scenario: scenario === 'revocation' ? 'revocation' : 'positive', source_base64: transferred.toString('base64') })}\n`));
    assert.equal(transport.nativeAcceptance, 'unobserved');
    let done: JsonObject | undefined;
    if (scenario === 'changed-bytes') {
      assert.deepEqual(await output.read(), { kind: 'refused', reason: 'payload_digest_mismatch' });
    } else {
      assert.deepEqual(await output.read(), { kind: 'payload_verified', digest: expectedDigest, node: 'v24.22.3' });
      assert.deepEqual(await output.read(), { kind: 'payload_evaluated' });
      const count = scenario === 'revocation' ? 4 : 1;
      for (let id = 1; id <= count; id++) {
        const frame = await output.read();
        assert.deepEqual(Object.keys(frame).sort(), ['kind', 'request', 'request_id']);
        assert.equal(frame.kind, 'document_request'); assert.equal(frame.request_id, id);
        const request = object(frame.request);
        assert.deepEqual(Object.keys(request).sort(), ['incarnation', 'operation', 'scope']);
        assert.equal(request.operation, 'read_document');
        let decision: JsonObject;
        if (request.scope !== 'fixture-document') decision = { status: 'refused', reason: 'wrong_scope' };
        else if (request.incarnation !== 1) decision = { status: 'refused', reason: 'stale_incarnation' };
        else if (!current) decision = { status: 'refused', reason: 'revoked' };
        else {
          // This is the actual read-only acceptance point of this TEST receiver.
          acceptedReads += 1;
          decision = { status: 'allowed', document: { ...expectedDocument } };
          if (scenario === 'revocation') current = false;
        }
        decisions.push(decision);
        await client.write(`document-response-${id}`, Buffer.from(`${JSON.stringify({ kind: 'document_response', request_id: id, ...decision })}\n`));
      }
      done = await output.read(); assert.equal(done.kind, 'done');
      const nodeResult = object(done.result);
      assert.deepEqual(object(nodeResult.initial).document, expectedDocument);
      assert.equal(acceptedReads, 1);
      if (scenario === 'revocation') {
        assert.deepEqual(decisions.map(decision => decision.status), ['allowed', 'refused', 'refused', 'refused']);
        assert.deepEqual(decisions.slice(1).map(decision => decision.reason), ['wrong_scope', 'stale_incarnation', 'revoked']);
        assert.deepEqual(['wrongScope', 'stale', 'revoked'].map(key => object(nodeResult[key]).reason),
          ['wrong_scope', 'stale_incarnation', 'revoked']);
      }
      const alive = await output.observe();
      assert.equal(alive.child_pid, launched.child_pid); assert.equal(alive.root_reaped, false);
      assert.deepEqual(alive.absolute_deadline, dispatch.permit.deadline);
    }
    // A digest refusal exits itself with code 2; let the same native owner
    // observe that original exit before it performs the usual group cleanup.
    if (scenario !== 'changed-bytes') await client.stop();
    const report = await finish(fixture, client, prepared, dispatch.permit);
    const terminal = object(report.init_observation);
    assert.equal(terminal.child_pid, launched.child_pid); assert.equal(terminal.launches, 1);
    assert.equal(terminal.root_reaped, true); assert.equal(terminal.group_gone, true);
    assert.equal(terminal.cleanup_debt, false); assert.equal(terminal.stderr_bytes, 0);
    assert.equal(terminal.stdout_bytes, output.bytes(), 'no unobserved evaluation marker or document request');
    assert.equal(report.start_frames_queued, 1);
    assert.deepEqual(terminal.absolute_deadline, dispatch.permit.deadline);
    if (scenario === 'changed-bytes') {
      assert.equal(acceptedReads, 0); assert.deepEqual(decisions, []);
      assert.deepEqual(output.retained.map(frame => frame.kind), ['refused']);
      assert.equal(terminal.root_exit_code, 2);
    } else {
      assert.equal(report.stop_reason, 'requested');
      assert.equal(output.retained.length, scenario === 'positive' ? 4 : 7);
    }
    await save(join(fixture.root, 'consumer-result.json'), { expectedDigest, transferredDigest: createHash('sha256').update(transferred).digest('hex'),
      dispatch, launched, frames: output.retained, decisions, acceptedReads, done: done ?? null, terminal,
      signedExecutableTransfer: capture.proof, fullEfAdmission: false, productionRuntimeAdoption: false });
    complete(fixture);
  } finally { await rescue(fixture, client); }
}

test('t08 actual confined Node consumes exact payload bytes and a useful host-mediated document read', { timeout: 30000 }, async () => exercise('positive'));
test('t09 changed Node payload refuses before evaluation or document effect and retains exact cleanup', { timeout: 30000 }, async () => exercise('changed-bytes'));
test('t10 current receiver revoke, wrong scope and stale incarnation refuse on the original Node before native stop', { timeout: 30000 }, async () => exercise('revocation'));
test('t11 an altered real signature refuses before any original keeper acquisition', { timeout: 30000 }, async () => {
  const before = (await readdir(evidence)).sort();
  await assert.rejects(exercise('bad-signature'), error => error instanceof ArtifactError && error.code === 'artifact.signature');
  assert.deepEqual((await readdir(evidence)).sort(), before, 'no native evidence/attempt namespace was allocated');
  await assert.rejects(stat(join(evidence, 'ts-node-bad-signature')), { code: 'ENOENT' });
  await save(join(evidence, 'node-signature-refusal.json'), { refusal: 'artifact.signature', nativeAttemptAllocated: false,
    observedNativeNamespaces: before, hostEvaluationRequested: false });
});
