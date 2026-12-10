import assert from 'node:assert/strict';
import { stat } from 'node:fs/promises';
import { join } from 'node:path';
import { setTimeout as pause } from 'node:timers/promises';
import { test } from 'node:test';
import { openFixtureClient } from '@custody-fixture/client';
import { bounded, closed, complete, document, eventuallyDocument, finish, inspect, integer, matching, next, object, options, prepare, query, recover, rescue, result, save, start } from './support.js';

test('t01 production, tuple and pre-abort refuse before bootstrap; post-ACK abort retains original custody', { timeout: 65000 }, async () => {
  const fixture = await prepare('ts-abort');
  await assert.rejects(openFixtureClient({ ...options(fixture), selection: 'production' }), /production_fixture_selection_refused/u);
  await assert.rejects(openFixtureClient({ ...options(fixture), artifact: { ...fixture.artifact,
    keeper: { ...fixture.artifact.keeper, sha256: '0'.repeat(64) } } }), /executable_digest_mismatch/u);
  const before = new AbortController(); before.abort();
  await assert.rejects(start(fixture, before.signal), /cancelled_before_bootstrap/u);
  await assert.rejects(stat(join(fixture.root, 'attempt-state')), { code: 'ENOENT' });
  const after = new AbortController();
  const client = await start(fixture, after.signal);
  try {
    const ack = await bounded(client.connected);
    assert.equal(ack.attempt, fixture.name);
    after.abort();
    const original = await closed(fixture, client);
    assert.equal(original.controlFault, 'controller_cancelled_custody_unknown');
    // The complete ACK can admit preparation. Cancellation does not imply
    // zero acquisition or a terminal native record; preserve/reconcile it.
    const journal = await document(join(fixture.root, 'attempt-state/journal.json'));
    assert.equal(journal.workload, null);
    assert.equal(journal.attempt, fixture.name);
    const recovery = await recover(fixture, 'after-abort');
    assert.equal(recovery.report.lock_and_record_accepted, true);
    for (const field of ['create_commands', 'init_start_commands', 'workload_start_frames', 'input_frames']) assert.equal(recovery.report[field], 0);
    await save(join(fixture.root, 'consumer-result.json'), { ack, original, journal, recovery,
      workload_dispatch_sent: false, preparation_absence_inferred: false });
    complete(fixture);
  } finally { await rescue(fixture, client); }
});

test('t02 installed public client uses one real keeper/init/child and preserves independent release facts', { timeout: 30000 }, async () => {
  const fixture = await prepare('ts-echo', 'echo');
  const client = await start(fixture);
  try {
    const prepared = await bounded(client.prepared);
    const actual = inspect(fixture, prepared.binding.container_id);
    assert.equal(object(actual[0]).Image, fixture.artifact.imageId);
    const dispatch = await client.dispatch(5000);
    assert.equal(dispatch.transport.nativeAcceptance, 'unobserved');
    const launched = await result(client, 'original-start');
    assert.equal(launched.launches, 1);
    assert.deepEqual(launched.absolute_deadline, dispatch.permit.deadline);
    const payload = Buffer.from('packed-client-echo\n');
    const local = await client.write('echo-input', payload);
    assert.equal(local.boundary, 'local-control-stream');
    let output = '';
    for (let frames = 0; frames < 30 && !output.includes('packed-client-echo\n'); frames++) {
      const event = await next(client);
      if (event.kind === 'init_output' && event.output.stream === 'stdout') {
        assert.equal(typeof event.output.bytes_hex, 'string');
        assert.ok(typeof event.output.bytes_hex === 'string');
        output += Buffer.from(event.output.bytes_hex, 'hex').toString('utf8');
        assert.ok(Buffer.byteLength(output) <= 8192);
      }
    }
    assert.ok(output.includes('packed-client-echo\n'));
    const observed = await query(client);
    assert.ok(Array.isArray(observed.writes));
    assert.equal(object(observed.writes[0]).pipe_written_bytes, payload.length);
    assert.equal(object(observed.writes[0]).effect_outcome, 'unknown');
    await client.stop();
    const report = await finish(fixture, client, prepared, dispatch.permit);
    assert.equal(report.start_frames_queued, 1);
    assert.equal(report.write_frames_queued, 1);
    await save(join(fixture.root, 'consumer-result.json'), { dispatch, launched, observed, output });
    complete(fixture);
  } finally { await rescue(fixture, client); }
});

test('t03 lost real Start reply reconciles the original attempt without another launch or deadline', { timeout: 30000 }, async () => {
  const fixture = await prepare('ts-lost-start', 'echo', { reply_loss: 'start' });
  const client = await start(fixture);
  try {
    const prepared = await bounded(client.prepared);
    const first = await client.dispatch(5000);
    const lost = await eventuallyDocument(join(fixture.root, 'actual-discarded-reply.json'));
    assert.equal(lost.request_id, 'original-start');
    const original = object(lost.observation);
    assert.equal(original.launches, 1);
    const replay = await client.dispatch(5000);
    assert.deepEqual(replay.permit, first.permit);
    const retained = await matching(client, event => event.kind === 'dispatch_retained');
    assert.ok(retained.kind === 'dispatch_retained');
    assert.equal(object(retained.observation).child_pid, original.child_pid);
    assert.deepEqual(retained.deadline, first.permit.deadline);
    await assert.rejects(client.dispatch(4000), /original_dispatch_budget_conflict/u);
    const observed = await query(client);
    assert.equal(observed.child_pid, original.child_pid);
    assert.deepEqual(observed.absolute_deadline, first.permit.deadline);
    await client.stop();
    const report = await finish(fixture, client, prepared, first.permit);
    assert.equal(report.start_frames_queued, 1);
    assert.equal(report.actual_reply_discarded, true);
    await save(join(fixture.root, 'consumer-result.json'), { first, replay, retained, original, observed });
    complete(fixture);
  } finally { await rescue(fixture, client); }
});

test('t04 lost partial-input receipt preserves the unknown suffix; controller loss retains exact cleanup facts', { timeout: 30000 }, async () => {
  const fixture = await prepare('ts-partial-input', 'hold', { reply_loss: 'input_progress' });
  const client = await start(fixture);
  try {
    const prepared = await bounded(client.prepared);
    const dispatch = await client.dispatch(5000);
    const launched = await result(client, 'original-start');
    await client.write('partial-input', Buffer.alloc(16384, 0x61));
    // The initial Write reply can precede pipe progress. Request the original
    // init's next observation so the fixture can discard that actual reply.
    await client.query(); // local transport only: the native reply may be lost
    const beforeLostQuery = await matching(client, event => event.kind === 'keeper_observation');
    assert.ok(beforeLostQuery.kind === 'keeper_observation');
    assert.deepEqual(beforeLostQuery.deadline, dispatch.permit.deadline);
    assert.equal(beforeLostQuery.start_frames, 1);
    const discarded = await eventuallyDocument(join(fixture.root, 'actual-discarded-reply.json'), 2000);
    assert.equal(discarded.kind, 'result');
    assert.equal(discarded.request_id, 'observe');
    assert.equal(discarded.result, 'ok');
    const lostObservation = object(discarded.observation);
    assert.equal(lostObservation.attempt, fixture.name);
    assert.equal(lostObservation.purpose, 'synthetic-workload');
    assert.equal(lostObservation.child_pid, launched.child_pid);
    assert.deepEqual(lostObservation.absolute_deadline, dispatch.permit.deadline);
    assert.ok(Array.isArray(lostObservation.writes) && lostObservation.writes.length === 1);
    const lostWrite = object(lostObservation.writes[0]);
    assert.equal(lostWrite.request_id, 'partial-input');
    assert.equal(lostWrite.requested_bytes, 16384);
    assert.equal(lostObservation.pipe_capacity_bytes, 4096);
    // Loss selects the first actual positive progress receipt. The original
    // init can report a strict prefix before the pipe reaches its full capacity.
    const firstProgress = lostWrite.pipe_written_bytes;
    assert.ok(typeof firstProgress === 'number' && Number.isSafeInteger(firstProgress)
      && firstProgress > 0 && firstProgress <= 4096);
    assert.equal(lostWrite.outcome, 'pending');
    assert.equal(lostWrite.effect_outcome, 'unknown');
    let observed = await query(client);
    for (let count = 0; count < 12; count++) {
      assert.ok(Array.isArray(observed.writes));
      if (object(observed.writes[0]).pipe_written_bytes === 4096) break;
      observed = await query(client);
    }
    assert.ok(Array.isArray(observed.writes));
    const written = object(observed.writes[0]);
    assert.equal(written.requested_bytes, 16384);
    assert.equal(written.pipe_written_bytes, 4096);
    assert.equal(observed.pipe_capacity_bytes, 4096);
    assert.deepEqual(observed.absolute_deadline, dispatch.permit.deadline);
    assert.equal(written.effect_outcome, 'unknown');
    assert.equal(observed.child_pid, launched.child_pid);
    await client.write('partial-input', Buffer.from('changed'));
    const refused = await matching(client, event => event.kind === 'refused');
    assert.ok(refused.kind === 'refused');
    assert.equal(refused.reason, 'original_input_conflict');
    client.disconnect();
    const report = await finish(fixture, client, prepared, dispatch.permit);
    assert.equal(report.stop_reason, 'controller_loss');
    assert.equal(report.actual_reply_discarded, true);
    assert.equal(report.start_frames_queued, 1);
    assert.equal(report.write_frames_queued, 1);
    assert.deepEqual(report.accepted_deadline, dispatch.permit.deadline);
    const final = object(report.init_observation);
    assert.ok(Array.isArray(final.writes) && final.writes.length === 1);
    const finalWrite = object(final.writes[0]);
    assert.equal(finalWrite.request_id, 'partial-input');
    assert.equal(finalWrite.requested_bytes, 16384);
    assert.equal(finalWrite.pipe_written_bytes, 4096);
    assert.equal(finalWrite.outcome, 'partial');
    assert.equal(finalWrite.effect_outcome, 'unknown');
    assert.equal(16384 - finalWrite.pipe_written_bytes, 12288);
    await save(join(fixture.root, 'consumer-result.json'), { dispatch, beforeLostQuery, discarded, observed, refused,
      unknown_suffix_bytes: 12288, suffix_replayed: false });
    complete(fixture);
  } finally { await rescue(fixture, client); }
});

test('t05 native recovery refuses the live original owner without a sibling effect', { timeout: 30000 }, async () => {
  const fixture = await prepare('ts-live-exclusion', 'hold');
  const client = await start(fixture);
  try {
    const prepared = await bounded(client.prepared);
    const dispatch = await client.dispatch(5000);
    const launched = await result(client, 'original-start');
    const recovery = await recover(fixture, 'while-live');
    assert.equal(recovery.close.exitCode, 2);
    assert.equal(recovery.report.lock_and_record_accepted, false);
    assert.equal(recovery.report.lifecycle_effects, 0);
    assert.equal(recovery.report.cleanup_debt, true);
    const actual = inspect(fixture, prepared.binding.container_id);
    assert.equal(object(object(actual[0]).State).Running, true);
    const observed = await query(client);
    assert.equal(observed.child_pid, launched.child_pid);
    await client.stop();
    await finish(fixture, client, prepared, dispatch.permit);
    await save(join(fixture.root, 'consumer-result.json'), { recovery, launched, observed, actual });
    complete(fixture);
  } finally { await rescue(fixture, client); }
});

test('t06 actual keeper SIGKILL recovers only the original resource and preserves lost wait/init debt', { timeout: 65000 }, async () => {
  const fixture = await prepare('ts-crash-recovery', 'hold');
  const client = await start(fixture);
  try {
    const prepared = await bounded(client.prepared);
    const dispatch = await client.dispatch(5000);
    await result(client, 'original-start');
    const originalJournal = await document(join(fixture.root, 'attempt-state/journal.json'));
    client.crashBootstrapForTest();
    const originalClose = await closed(fixture, client);
    assert.equal(originalClose.signal, 'SIGKILL');
    const recovery = await recover(fixture, 'after-crash');
    assert.equal(recovery.close.exitCode, 2);
    assert.equal(recovery.report.lock_and_record_accepted, true);
    assert.equal(recovery.report.exact_removal_acknowledged, true);
    assert.equal(recovery.report.cleanup_debt, true);
    assert.equal(recovery.report.original_full_id, prepared.binding.container_id);
    assert.equal(recovery.report.original_cli_wait, 'unknown');
    assert.equal(recovery.report.original_init_settlement, 'unknown');
    assert.equal(recovery.report.preparation_or_workload_renewed, false);
    assert.deepEqual(recovery.report.original_preparation, originalJournal.preparation);
    assert.deepEqual(recovery.report.original_workload_deadline, dispatch.permit.deadline);
    for (const field of ['create_commands', 'init_start_commands', 'workload_start_frames', 'input_frames']) assert.equal(recovery.report[field], 0);
    assert.deepEqual(inspect(fixture, prepared.binding.container_id, true), []);
    await save(join(fixture.root, 'consumer-result.json'), { prepared, dispatch, originalJournal, originalClose, recovery });
    complete(fixture);
  } finally { await rescue(fixture, client); }
});

test('t07 delayed dispatch retains the original native timestamp and refuses instead of renewing', { timeout: 30000 }, async () => {
  const fixture = await prepare('ts-expired-dispatch', 'hold');
  const client = await start(fixture);
  try {
    const prepared = await bounded(client.prepared);
    await pause(220);
    const first = await client.dispatch(100);
    assert.equal(first.permit.deadline.expires_ms, integer(prepared.clock_observation.observed_ms) + 100);
    const refused = await matching(client, event => event.kind === 'refused');
    assert.ok(refused.kind === 'refused');
    assert.equal(refused.reason, 'original_deadline_refused');
    const again = await client.dispatch(100);
    assert.deepEqual(again.permit, first.permit);
    const second = await matching(client, event => event.kind === 'refused');
    assert.ok(second.kind === 'refused');
    assert.equal(second.reason, 'original_deadline_refused');
    await client.stop();
    const report = await finish(fixture, client, prepared, first.permit);
    assert.equal(report.start_frames_queued, 0);
    assert.equal(report.accepted_deadline, null);
    assert.equal(object(report.init_observation).launches, 0);
    await save(join(fixture.root, 'consumer-result.json'), { first, again, refused, second, prepared });
    complete(fixture);
  } finally { await rescue(fixture, client); }
});
