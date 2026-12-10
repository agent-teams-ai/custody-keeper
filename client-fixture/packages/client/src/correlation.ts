import type { DispatchPermit, JsonValue, NativeDeadline, NativeMessage, Prepared, RecoveryReference } from '@custody-fixture/contract';
import { deadline, exact, integer, key, object, text } from './decode.js';

function sameDeadline(actual: NativeDeadline, original: Readonly<Record<keyof NativeDeadline, unknown>>): boolean {
  return actual.clock === original.clock && actual.boot_id === original.boot_id
    && actual.time_namespace === original.time_namespace && actual.expires_ms === original.expires_ms;
}

function requireDeadline(value: unknown, permit: DispatchPermit | undefined): void {
  if (!permit || !sameDeadline(deadline(value), permit.deadline)) { throw new Error('original_deadline_observation_mismatch'); }
}

function requireObservation(value: JsonValue, prepared: Prepared | undefined, permit: DispatchPermit | undefined, reference: RecoveryReference): void {
  if (value === null) { return; }
  const observation = object(value);
  if (!prepared || observation.init_pid !== prepared.init_pid || integer(observation.launches) > 1) { throw new Error('original_init_observation_mismatch'); }
  if (observation.attempt === null && observation.purpose === null && observation.absolute_deadline === null) {
    if (observation.launches !== 0) { throw new Error('unbound_launch_observation'); }
    return;
  }
  if (observation.attempt !== reference.attempt || observation.purpose !== reference.purpose) { throw new Error('original_attempt_observation_mismatch'); }
  requireDeadline(observation.absolute_deadline, permit);
}

function requireOutput(value: Extract<NativeMessage, { kind: 'init_output' }>, prepared: Prepared | undefined, permit: DispatchPermit | undefined): void {
  exact(value.output, ['kind', 'stream', 'bytes_hex']);
  if (!prepared || !permit || value.output.kind !== 'output'
    || (value.output.stream !== 'stdout' && value.output.stream !== 'stderr')
    || typeof value.output.bytes_hex !== 'string' || !/^(?:[a-f0-9]{2}){1,4096}$/u.test(value.output.bytes_hex)) { throw new Error('original_output_shape_mismatch'); }
}

/** Native facts must correlate to this original handle before reaching a caller. */
export function correlate(value: NativeMessage, prepared: Prepared | undefined, permit: DispatchPermit | undefined, reference: RecoveryReference): void {
  switch (value.kind) {
    case 'keeper_observation':
      if (value.start_frames > 1 || (value.start_frames === 1) !== (value.deadline !== null)) { throw new Error('original_start_count_mismatch'); }
      if (value.deadline !== null) { requireDeadline(value.deadline, permit); }
      requireObservation(value.observation, prepared, permit, reference);
      return;
    case 'dispatch_retained':
      requireDeadline(value.deadline, permit);
      requireObservation(value.observation, prepared, permit, reference);
      return;
    case 'input_retained':
      if (!permit) { throw new Error('input_observation_before_original_dispatch'); }
      requireObservation(value.observation, prepared, permit, reference);
      return;
    case 'init_result':
      exact(value.result, ['kind', 'request_id', 'result', 'observation']);
      if (value.result.kind !== 'result' || value.result.observation === undefined || value.result.observation === null) { throw new Error('init_result_shape_mismatch'); }
      key(value.result.request_id);
      text(value.result.result);
      requireObservation(value.result.observation, prepared, permit, reference);
      return;
    case 'init_output':
      requireOutput(value, prepared, permit);
      return;
    case 'prepared':
    case 'refused':
    default: return;
  }
}
