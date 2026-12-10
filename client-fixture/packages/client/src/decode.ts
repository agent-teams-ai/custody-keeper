import type { ClockObservation, FixtureBinding, HelloAck, JsonObject, JsonValue, NativeDeadline, NativeMessage, Prepared, RecoveryReference } from '@custody-fixture/contract';
import { FIXTURE_PROFILE, FIXTURE_SCHEMA } from '@custody-fixture/contract';

export function object(value: unknown): Record<string, unknown> {
  if (!isObject(value)) { throw new Error('object_required'); }
  return value;
}
function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}
export function exact(value: Record<string, unknown>, keys: readonly string[]): void {
  const actual = Object.keys(value).toSorted();
  if (actual.length !== keys.length || actual.join('\0') !== keys.toSorted().join('\0')) { throw new Error('unexpected_fields'); }
}
function hasControlCharacter(value: string): boolean {
  for (let index = 0; index < value.length; index++) {
    if (value.charCodeAt(index) < 0x20) {
      return true;
    }
  }
  return false;
}
export function text(value: unknown, max = 256): string {
  if (typeof value !== 'string' || value.length === 0 || value.length > max || hasControlCharacter(value)) { throw new Error('bounded_string_required'); }
  return value;
}
export function integer(value: unknown, minimum = 0): number {
  if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < minimum) { throw new Error('safe_integer_required'); }
  return value;
}
export function key(value: unknown): string {
  const result = text(value, 64);
  if (!/^[A-Za-z0-9_.-]+$/u.test(result)) { throw new Error('attempt_key_required'); }
  return result;
}
function hex(value: unknown, size: number): string {
  const result = text(value, size);
  if (result.length !== size || !/^[a-f0-9]+$/u.test(result)) { throw new Error('hex_identity_required'); }
  return result;
}
function clock(value: Record<string, unknown>) {
  if (value.clock !== 'CLOCK_MONOTONIC') { throw new Error('native_clock_required'); }
  const boot = text(value.boot_id, 36);
  const namespace = text(value.time_namespace, 64);
  if (!/^[0-9a-f-]{36}$/u.test(boot) || !/^time:\[\d+\]$/u.test(namespace)) { throw new Error('clock_domain_required'); }
  return { clock: 'CLOCK_MONOTONIC' as const, boot_id: boot, time_namespace: namespace };
}
export function deadline(value: unknown): NativeDeadline {
  const data = object(value);
  exact(data, ['clock', 'boot_id', 'time_namespace', 'expires_ms']);
  return Object.freeze({ ...clock(data), expires_ms: integer(data.expires_ms, 1) });
}
function observation(value: unknown): ClockObservation {
  const data = object(value);
  exact(data, ['clock', 'boot_id', 'time_namespace', 'observed_ms']);
  return Object.freeze({ ...clock(data), observed_ms: integer(data.observed_ms) });
}
export function binding(value: unknown): FixtureBinding {
  const data = object(value);
  exact(data, ['daemon', 'container_id', 'image_id', 'init_program', 'profile', 'nonce', 'create_fingerprint']);
  const daemon = object(data.daemon);
  exact(daemon, ['endpoint', 'engine_id', 'peer']);
  const peer = object(daemon.peer);
  exact(peer, ['boot_id', 'socket_device', 'socket_inode', 'pid', 'uid', 'process_birth']);
  if (data.profile !== FIXTURE_PROFILE || !Array.isArray(data.init_program) || data.init_program.length > 16) { throw new Error('closed_native_profile_required'); }
  const image = text(data.image_id, 71);
  if (!/^sha256:[a-f0-9]{64}$/u.test(image)) { throw new Error('exact_image_required'); }
  return Object.freeze({
    daemon: Object.freeze({ endpoint: text(daemon.endpoint, 4096), engine_id: text(daemon.engine_id, 128),
      peer: Object.freeze({ boot_id: text(peer.boot_id, 36), socket_device: integer(peer.socket_device),
        socket_inode: integer(peer.socket_inode), pid: integer(peer.pid, 1), uid: integer(peer.uid), process_birth: text(peer.process_birth, 64) }) }),
    container_id: hex(data.container_id, 64), image_id: image,
    init_program: Object.freeze(data.init_program.map(part => text(part, 4096))), profile: FIXTURE_PROFILE,
    nonce: hex(data.nonce, 32), create_fingerprint: hex(data.create_fingerprint, 64),
  });
}
export function hello(value: unknown, reference: RecoveryReference): HelloAck {
  const data = object(value);
  exact(data, ['kind', 'schema', 'protocol_version', 'selection', 'profile', 'attempt', 'purpose', 'mode', 'configuration_sha256']);
  if (data.kind !== 'keeper_client_hello_ack' || data.schema !== FIXTURE_SCHEMA || data.protocol_version !== 1
    || data.selection !== 'development-fixture' || data.profile !== FIXTURE_PROFILE
    || data.attempt !== reference.attempt || data.purpose !== reference.purpose || data.mode !== reference.mode
    || data.configuration_sha256 !== reference.configurationSha256) { throw new Error('hello_identity_or_version_mismatch'); }
  return Object.freeze({ kind: 'keeper_client_hello_ack', schema: FIXTURE_SCHEMA, protocol_version: 1,
    selection: 'development-fixture', profile: FIXTURE_PROFILE, attempt: reference.attempt, purpose: reference.purpose,
    mode: reference.mode, configuration_sha256: reference.configurationSha256 });
}
function prepared(data: Record<string, unknown>): Prepared {
  exact(data, ['kind', 'protocol_version', 'binding', 'clock_observation', 'init_pid', 'keeper_pid', 'attach_cli_pid', 'clock', 'time_namespace']);
  const stamp = observation(data.clock_observation);
  const bound = binding(data.binding);
  if (data.clock !== stamp.clock || data.time_namespace !== stamp.time_namespace || bound.daemon.peer.boot_id !== stamp.boot_id) { throw new Error('prepared_clock_domain_mismatch'); }
  return Object.freeze({ kind: 'prepared', protocol_version: 1, binding: bound, clock_observation: stamp,
    init_pid: integer(data.init_pid, 1), keeper_pid: integer(data.keeper_pid, 1), attach_cli_pid: integer(data.attach_cli_pid, 1),
    clock: stamp.clock, time_namespace: stamp.time_namespace });
}
function json(value: unknown, depth = 0): JsonValue {
  if (depth > 16) { throw new Error('json_depth_limit'); }
  if (value === null || typeof value === 'boolean') { return value; }
  if (typeof value === 'string') {
    if (value.length > 65536) { throw new Error('json_string_limit'); }
    return value;
  }
  if (typeof value === 'number') { return integer(value); }
  if (Array.isArray(value)) {
    if (value.length > 128) { throw new Error('json_array_limit'); }
    return Object.freeze(value.map(item => json(item, depth + 1)));
  }
  const entries = Object.entries(object(value));
  if (entries.length > 128) { throw new Error('json_object_limit'); }
  const output: Record<string, JsonValue> = {};
  for (const [name, item] of entries) { Object.defineProperty(output, name, { value: json(item, depth + 1), enumerable: true }); }
  return Object.freeze(output);
}
export function jsonObject(value: unknown): JsonObject {
  const result = json(object(value));
  if (isJsonObject(result)) { return result; }
  throw new Error('json_object_required');
}
function isJsonObject(value: JsonValue): value is JsonObject {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}
export function message(value: unknown): NativeMessage {
  const data = object(value);
  if (data.protocol_version !== 1) { throw new Error('connection_version_mismatch'); }
  switch (data.kind) {
    case 'prepared': return prepared(data);
    case 'refused':
      exact(data, ['kind', 'protocol_version', 'reason']);
      return Object.freeze({ kind: 'refused', protocol_version: 1, reason: text(data.reason) });
    case 'init_result':
      exact(data, ['kind', 'protocol_version', 'result']);
      return Object.freeze({ kind: 'init_result', protocol_version: 1, result: jsonObject(data.result) });
    case 'init_output':
      exact(data, ['kind', 'protocol_version', 'output']);
      return Object.freeze({ kind: 'init_output', protocol_version: 1, output: jsonObject(data.output) });
    case 'dispatch_retained':
      exact(data, ['kind', 'protocol_version', 'deadline', 'observation']);
      return Object.freeze({ kind: 'dispatch_retained', protocol_version: 1, deadline: deadline(data.deadline), observation: json(data.observation) });
    case 'input_retained':
      exact(data, ['kind', 'protocol_version', 'request_id', 'observation']);
      return Object.freeze({ kind: 'input_retained', protocol_version: 1, request_id: key(data.request_id), observation: json(data.observation) });
    case 'keeper_observation':
      exact(data, ['kind', 'protocol_version', 'observation', 'deadline', 'start_frames']);
      return Object.freeze({ kind: 'keeper_observation', protocol_version: 1, observation: json(data.observation),
        deadline: data.deadline === null ? null : deadline(data.deadline), start_frames: integer(data.start_frames) });
    default: throw new Error('unknown_native_message');
  }
}
