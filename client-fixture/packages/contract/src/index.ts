/** Private development protocol; these names never select production. */
export const FIXTURE_PROTOCOL = 1;
export const FIXTURE_SCHEMA = 'custody-keeper-client-fixture';
export const FIXTURE_PROFILE = 'closed-native-keeper-test-v2';
export type FixtureMode = 'create_new' | 'cleanup_only_recovery';
export type JsonValue = null | boolean | number | string | readonly JsonValue[] | JsonObject;
export interface JsonObject { readonly [key: string]: JsonValue }
export interface NativeClock {
  readonly clock: 'CLOCK_MONOTONIC';
  readonly boot_id: string;
  readonly time_namespace: string;
}
export interface ClockObservation extends NativeClock { readonly observed_ms: number }
export interface NativeDeadline extends NativeClock { readonly expires_ms: number }
export interface FixtureBinding {
  readonly daemon: {
    readonly endpoint: string;
    readonly engine_id: string;
    readonly peer: {
      readonly boot_id: string;
      readonly socket_device: number;
      readonly socket_inode: number;
      readonly pid: number;
      readonly uid: number;
      readonly process_birth: string;
    };
  };
  readonly container_id: string;
  readonly image_id: string;
  readonly init_program: readonly string[];
  readonly profile: typeof FIXTURE_PROFILE;
  readonly nonce: string;
  readonly create_fingerprint: string;
}
export interface Prepared {
  readonly kind: 'prepared';
  readonly protocol_version: 1;
  readonly binding: FixtureBinding;
  readonly clock_observation: ClockObservation;
  readonly init_pid: number;
  readonly keeper_pid: number;
  readonly attach_cli_pid: number;
  readonly clock: 'CLOCK_MONOTONIC';
  readonly time_namespace: string;
}
export interface HelloAck {
  readonly kind: 'keeper_client_hello_ack';
  readonly schema: typeof FIXTURE_SCHEMA;
  readonly protocol_version: 1;
  readonly selection: 'development-fixture';
  readonly profile: typeof FIXTURE_PROFILE;
  readonly attempt: string;
  readonly purpose: 'synthetic-workload';
  readonly mode: FixtureMode;
  readonly configuration_sha256: string;
}
export interface DispatchPermit {
  readonly attempt: string;
  readonly purpose: 'synthetic-workload';
  readonly binding: FixtureBinding;
  readonly deadline: NativeDeadline;
}
export type NativeMessage = Prepared
  | { readonly kind: 'refused'; readonly protocol_version: 1; readonly reason: string }
  | { readonly kind: 'init_result'; readonly protocol_version: 1; readonly result: JsonObject }
  | { readonly kind: 'init_output'; readonly protocol_version: 1; readonly output: JsonObject }
  | { readonly kind: 'keeper_observation'; readonly protocol_version: 1; readonly observation: JsonValue; readonly deadline: NativeDeadline | null; readonly start_frames: number }
  | { readonly kind: 'dispatch_retained'; readonly protocol_version: 1; readonly observation: JsonValue; readonly deadline: NativeDeadline }
  | { readonly kind: 'input_retained'; readonly protocol_version: 1; readonly request_id: string; readonly observation: JsonValue };
export interface FixtureArtifact {
  readonly kind: 'native-development-fixture';
  readonly protocolVersion: 1;
  readonly profile: typeof FIXTURE_PROFILE;
  readonly keeper: { readonly path: string; readonly sha256: string };
  readonly init: { readonly path: string; readonly sha256: string };
  readonly imageId: string;
}
export interface RecoveryReference {
  readonly attempt: string;
  readonly purpose: 'synthetic-workload';
  readonly evidenceRoot: string;
  readonly configurationPath: string;
  readonly configurationSha256: string;
  readonly mode: FixtureMode;
}
/** Local stream completion is neither native acceptance nor effect. */
export interface TransportWrite {
  readonly bytes: number;
  readonly boundary: 'local-control-stream';
  readonly nativeAcceptance: 'unobserved';
}
/** Original keeper close, deliberately containing no resource receipt. */
export interface BootstrapClose {
  readonly exitCode: number | null;
  readonly signal: string | null;
  readonly spawnError: string | null;
  readonly stdoutEof: boolean;
  readonly stderrEof: boolean;
  readonly controlEof: boolean;
  readonly controlFault: string | null;
  readonly stdoutBytes: number;
  readonly stderrBytes: number;
  readonly diagnostics: string;
}
export interface FixtureController {
  readonly reference: RecoveryReference;
  readonly connected: Promise<HelloAck>;
  readonly prepared: Promise<Prepared>;
  readonly closed: Promise<BootstrapClose>;
  nextEvent(timeoutMs?: number): Promise<NativeMessage>;
  dispatch(budgetMs: number): Promise<{ readonly permit: DispatchPermit; readonly transport: TransportWrite }>;
  write(requestId: string, bytes: Uint8Array): Promise<TransportWrite>;
  query(): Promise<TransportWrite>;
  stop(): Promise<TransportWrite>;
  disconnect(): void;
  crashBootstrapForTest(): void;
}
