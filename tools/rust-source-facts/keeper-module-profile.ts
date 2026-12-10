import { STANDARD } from '@agent-teams/feature-module-standard';
import { SOURCE_PROFILE, type RustFmsProfile } from './fms.ts';
import type { BoundaryRule, ModuleCandidate, ModuleSpec } from './module-join.ts';

const ORACLE = 'fixture-oracle/crates';
export const HISTORICAL_PACKAGES = [
  { id: 'historical-atomic-state-file', name: 'atomic-state-file', directory: 'atomic-state-file', files: ['src/lib.rs'] },
  { id: 'historical-boundary-protocol', name: 'boundary-protocol', directory: 'boundary-protocol',
    files: ['src/lib.rs', 'src/bin/protocol-compat-server.rs'] },
  { id: 'historical-guardian', name: 'execution-guardian', directory: 'guardian', files: [
    'src/lib.rs', 'src/unix_containment.rs', 'src/bin/fixture-child.rs', 'src/bin/fixture-setsid-escape.rs',
    'src/bin/spike-guardian.rs', 'tests/guardian_evidence.rs', 'tests/unix_containment_evidence.rs'] },
  { id: 'historical-supervisor', name: 'boundary-supervisor', directory: 'supervisor', files: [
    'src/lib.rs', 'src/bin/supervisor-driver.rs', 'src/bin/synthetic_host.rs',
    'tests/supervisor_evidence.rs', 'tests/supervisor_host_evidence.rs'] },
] as const;
const NATIVE_SOURCE = [
  'bin/custody-controller-fixture.rs', 'bin/custody-daemon-relay-fixture.rs', 'bin/custody-keeper-fixture.rs',
  'clock.rs', 'control.rs', 'daemon_relay.rs', 'deadline.rs', 'keeper/client_protocol.rs', 'keeper/docker.rs',
  'keeper/identity_reader.rs', 'keeper/io.rs', 'keeper/io_probe.rs', 'keeper/journal.rs', 'keeper/mod.rs',
  'lib.rs', 'main.rs', 'owner.rs', 'protocol.rs', 'synthetic.rs', 'unix.rs',
].map(file => `init-fixture/src/${file}`);
const NATIVE_TESTS = ['native_child_io.rs', 'native_client_protocol.rs', 'native_init.rs', 'native_keeper.rs',
  'native_keeper/create_ack.rs', 'native_keeper/isolation.rs', 'native_keeper/lifecycle.rs',
  'native_keeper/live_ack.rs', 'relay_io.rs'].map(file => `init-fixture/tests/${file}`);
const COMPOSITION = ['lib.rs', 'bin/custody-keeper-fixture.rs', 'bin/custody-daemon-relay-fixture.rs']
  .map(file => `init-fixture/src/${file}`);
const CONTRACTS = ['init-fixture/src/deadline.rs', 'init-fixture/src/protocol.rs'];
const NEGOTIATED = [`${ORACLE}/guardian/src/bin/negotiated-guardian-fixture.rs`, `${ORACLE}/guardian/tests/negotiated_fixture.rs`] as const;
const native: RustFmsProfile = {
  sourceProfile: SOURCE_PROFILE, standardDigest: STANDARD.digest, featureRoots: ['init-fixture'],
  files: NATIVE_SOURCE, testFiles: NATIVE_TESTS,
  roleRoots: [...NATIVE_SOURCE.map(root => ({ root, role: CONTRACTS.includes(root) ? 'contracts' as const
    : COMPOSITION.includes(root) ? 'composition' as const : 'adapters' as const })),
  ...NATIVE_TESTS.map(root => ({ root, role: 'testing' as const }))],
  surfaces: { public: ['clock.rs', 'control.rs', 'deadline.rs', 'protocol.rs', 'unix.rs'].map(file => `init-fixture/src/${file}`) },
};
const negotiated: RustFmsProfile = {
  sourceProfile: SOURCE_PROFILE, standardDigest: STANDARD.digest, featureRoots: [`${ORACLE}/guardian`],
  files: [NEGOTIATED[0]], testFiles: [NEGOTIATED[1]], roleRoots: [
    { root: NEGOTIATED[0], role: 'adapters' }, { root: NEGOTIATED[1], role: 'testing' }],
};
const modules: readonly ModuleSpec[] = [
  { id: 'native-custody', manifest: 'init-fixture/Cargo.toml', files: [...NATIVE_SOURCE, ...NATIVE_TESTS], mode: 'kernel', profile: native },
  { id: 'guardian-negotiation', manifest: `${ORACLE}/guardian/Cargo.toml`, files: NEGOTIATED, mode: 'kernel', profile: negotiated },
  ...HISTORICAL_PACKAGES.map(pkg => ({ id: pkg.id, manifest: `${ORACLE}/${pkg.directory}/Cargo.toml`,
    files: pkg.files.map(file => `${ORACLE}/${pkg.directory}/${file}`), mode: 'historical-compatibility' as const })),
];
const forms = (kind: 'use' | 'reference', mode: 'runtime' | 'type-only', references: readonly string[]) =>
  references.map(reference => ({ kind, mode, reference }));
function rule(id: string, fromOwner: string, from: string, directory: string, toOwner: string,
  selected: BoundaryRule['forms']): BoundaryRule {
  const target = `${ORACLE}/${directory}/src/lib.rs`;
  return { id, fromOwner, from, toOwner, to: target, definition: target,
    via: [], reexport: false, externalPackage: null, forms: selected };
}
const atomic = [...forms('use', 'runtime', ['atomic_state_file::replace_file_atomically']),
  ...forms('reference', 'runtime', ['replace_file_atomically'])];
// Literal reviewed public names from immutable oracle source. Never infer permissions from observed edges.
const boundaries: readonly BoundaryRule[] = [
  rule('native-atomic', 'native-custody', 'init-fixture/src/keeper/journal.rs', 'atomic-state-file', 'historical-atomic-state-file', atomic),
  rule('native-protocol-constant', 'native-custody', 'init-fixture/src/protocol.rs',
    'boundary-protocol', 'historical-boundary-protocol', forms('reference', 'runtime', ['boundary_protocol::MAX_FRAME_BYTES'])),
  rule('native-main-protocol', 'native-custody', 'init-fixture/src/main.rs',
    'boundary-protocol', 'historical-boundary-protocol', forms('reference', 'runtime', [
      'boundary_protocol::decode_client_hello', 'boundary_protocol::encode_server_hello_ack',
      'boundary_protocol::encode_server_hello_rejection', 'boundary_protocol::negotiate_protocol'])),
  rule('negotiated-bin-guardian', 'guardian-negotiation', NEGOTIATED[0], 'guardian', 'historical-guardian', [
    ...forms('use', 'type-only', ['execution_guardian::DispatchOutcome', 'execution_guardian::Guardian',
      'execution_guardian::GuardianResult']),
    ...forms('reference', 'runtime', ['DispatchOutcome::DropResponse', 'DispatchOutcome::Respond', 'Guardian::open', 'GuardianResult::ProtocolRejected']),
  ]),
  rule('negotiated-test-guardian', 'guardian-negotiation', NEGOTIATED[1], 'guardian', 'historical-guardian', [
    ...forms('use', 'type-only', ['execution_guardian::DispatchOutcome', 'execution_guardian::Guardian',
      'execution_guardian::GuardianErrorCode', 'execution_guardian::GuardianResult']),
    ...forms('reference', 'runtime', ['DispatchOutcome::Respond', 'Guardian::open', 'GuardianErrorCode::OperationNotFound',
      'GuardianResult::ReconcileGone', 'GuardianResult::Rejected', 'GuardianResult::Terminated']),
  ]),
  rule('negotiated-bin-protocol', 'guardian-negotiation', NEGOTIATED[0], 'boundary-protocol', 'historical-boundary-protocol', [
    ...forms('use', 'runtime', ['boundary_protocol::decode_client_hello', 'boundary_protocol::decode_negotiated_request',
      'boundary_protocol::encode_response', 'boundary_protocol::encode_server_hello_ack', 'boundary_protocol::encode_server_hello_rejection',
      'boundary_protocol::encode_server_hello_rejection_for_client', 'boundary_protocol::negotiate_protocol', 'boundary_protocol::read_next_frame']),
    ...forms('use', 'type-only', ['boundary_protocol::NegotiatedProtocol', 'boundary_protocol::ReadFrame', 'boundary_protocol::ResponseEnvelope']),
    ...forms('reference', 'type-only', ['NegotiatedProtocol']),
    ...forms('reference', 'runtime', ['ReadFrame::Fatal', 'ReadFrame::Frame', 'ResponseEnvelope',
      'decode_client_hello', 'decode_negotiated_request', 'encode_response', 'encode_server_hello_ack', 'encode_server_hello_rejection',
      'encode_server_hello_rejection_for_client', 'negotiate_protocol', 'read_next_frame']),
  ]),
  rule('negotiated-test-protocol', 'guardian-negotiation', NEGOTIATED[1], 'boundary-protocol', 'historical-boundary-protocol', [
    ...forms('use', 'type-only', ['boundary_protocol::GuardianCommand', 'boundary_protocol::RequestEnvelope']),
    ...forms('reference', 'runtime', ['GuardianCommand::Terminate', 'RequestEnvelope']),
  ]),
  rule('historical-guardian-atomic', 'historical-guardian', `${ORACLE}/guardian/src/lib.rs`, 'atomic-state-file', 'historical-atomic-state-file', atomic),
  rule('historical-supervisor-atomic', 'historical-supervisor', `${ORACLE}/supervisor/src/lib.rs`, 'atomic-state-file', 'historical-atomic-state-file', atomic),
  rule('historical-guardian-bin-protocol', 'historical-guardian', `${ORACLE}/guardian/src/bin/spike-guardian.rs`,
    'boundary-protocol', 'historical-boundary-protocol', [
    ...forms('use', 'runtime', ['boundary_protocol::encode_response', 'boundary_protocol::read_next_request']),
    ...forms('use', 'type-only', ['boundary_protocol::ReadRequest', 'boundary_protocol::ResponseEnvelope']),
    ...forms('reference', 'runtime', ['ReadRequest::Fatal', 'ReadRequest::Frame', 'ResponseEnvelope',
      'boundary_protocol::CURRENT_PROTOCOL_VERSION', 'encode_response', 'read_next_request']),
  ]),
  rule('historical-guardian-lib-protocol', 'historical-guardian', `${ORACLE}/guardian/src/lib.rs`,
    'boundary-protocol', 'historical-boundary-protocol', [
    ...forms('use', 'runtime', ['boundary_protocol::validate_protocol_version']),
    ...forms('use', 'type-only', ['boundary_protocol::GuardianCommand', 'boundary_protocol::ProtocolErrorCode', 'boundary_protocol::RequestEnvelope']),
    ...forms('reference', 'type-only', ['ProtocolErrorCode', 'RequestEnvelope']),
    ...forms('reference', 'runtime', ['GuardianCommand::AdvanceFence', 'GuardianCommand::InspectContainment',
      'GuardianCommand::Query', 'GuardianCommand::Spawn', 'GuardianCommand::Terminate', 'validate_protocol_version']),
  ]),
  rule('historical-guardian-test-protocol', 'historical-guardian', `${ORACLE}/guardian/tests/guardian_evidence.rs`,
    'boundary-protocol', 'historical-boundary-protocol', [
    ...forms('use', 'runtime', ['boundary_protocol::CURRENT_PROTOCOL_VERSION']),
    ...forms('use', 'type-only', ['boundary_protocol::GuardianCommand', 'boundary_protocol::RequestEnvelope', 'boundary_protocol::ResponseEnvelope']),
    ...forms('reference', 'type-only', ['RequestEnvelope', 'ResponseEnvelope']),
    ...forms('reference', 'runtime', ['CURRENT_PROTOCOL_VERSION', 'GuardianCommand::AdvanceFence', 'GuardianCommand::InspectContainment',
      'GuardianCommand::Query', 'GuardianCommand::Spawn', 'GuardianCommand::Terminate', 'RequestEnvelope']),
  ]),
];
export const KEEPER_MODULE_CANDIDATE: ModuleCandidate = { modules, boundaries };
