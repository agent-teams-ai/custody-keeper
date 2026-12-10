import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { realpathSync, writeFileSync } from 'node:fs';
import { basename, dirname, isAbsolute, join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs, TextDecoder } from 'node:util';
import { regularBytes, sha256 } from './collect.ts';
import { array, exactFields, object, path, SOURCE_PROFILE, text, validateRustSourceFacts, type Context } from './fms.ts';
import { checkRustModuleCandidate } from './module-join.ts';
import { HISTORICAL_PACKAGES, KEEPER_MODULE_CANDIDATE } from './keeper-module-profile.ts';

const HISTORICAL_MANIFEST = 'provenance/oracle-source.json';
export const HISTORICAL_MANIFEST_SHA256 = '5f946e9ef56f007e195e77b653b0912d060e5d905a67adf8ba4c0d042824e2d0';
const ORIGINAL_COMMIT = '1490d08913e9be09e9fd161e033d705c8fd0652c';
const NATIVE_PINS = {
  'init-fixture/Cargo.toml': '7a476c63d0349857343e116a13f0d08893c4184bb9759e10aed590823126e93e',
  'init-fixture/Cargo.lock': 'ed38d42cf6a2f7c270c2bdd15c9930613cd2b3ae225848dd938fde3e64adf3f9',
} as const;
const LIMITS = { profileStatus: 'candidate-not-adopted', repositoryAdmission: false, productionAdmission: false } as const;
const json = (bytes: Buffer): Record<string, unknown> => object(JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes)) as unknown);

export function verifyKeeperHistoricalInputs(root: string) {
  const bytes = regularBytes(root, HISTORICAL_MANIFEST, 128 * 1024);
  assert.equal(sha256(bytes), HISTORICAL_MANIFEST_SHA256, 'historical authority manifest changed');
  const manifest = json(bytes); exactFields(manifest, ['schema', 'sourceRepository', 'sourceCommit', 'purpose', 'files']);
  assert.equal(manifest['schema'], 'native-custody-oracle-origin/v1');
  assert.equal(manifest['sourceRepository'], 'agent-teams-ai/agent-runtime'); assert.equal(manifest['sourceCommit'], ORIGINAL_COMMIT);
  const entries = array(manifest['files']); assert.equal(entries.length, 33);
  const files = entries.map(value => {
    const entry = object(value); exactFields(entry, ['sourcePath', 'candidatePath', 'gitBlob', 'sha256', 'bytes', 'change']);
    const candidatePath = path(entry['candidatePath']); const sourcePath = path(entry['sourcePath']);
    assert.equal(entry['change'], 'unchanged historical oracle');
    const contents = regularBytes(root, candidatePath, 2 * 1024 * 1024);
    assert.equal(contents.length, entry['bytes']); assert.equal(sha256(contents), entry['sha256'], `${candidatePath} changed`);
    const gitBlob = createHash('sha1').update(`blob ${contents.length}\0`).update(contents).digest('hex');
    assert.equal(gitBlob, entry['gitBlob']);
    return { candidatePath, sourcePath, bytes: contents.length, sha256: sha256(contents), gitBlob };
  });
  assert.equal(new Set(files.map(file => file.candidatePath)).size, 33);
  assert.equal(new Set(files.map(file => file.sourcePath)).size, 33);
  const rustFiles = files.filter(file => file.candidatePath.endsWith('.rs')).map(file => file.candidatePath).sort();
  assert.deepEqual(rustFiles, HISTORICAL_PACKAGES.flatMap(pkg => pkg.files.map(file => `fixture-oracle/crates/${pkg.directory}/${file}`)).sort());
  return { status: 'verified' as const, manifest: HISTORICAL_MANIFEST, manifestSha256: HISTORICAL_MANIFEST_SHA256,
    sourceRepository: 'agent-teams-ai/agent-runtime', sourceCommit: ORIGINAL_COMMIT, files, rustFiles };
}

function receipt(observed: string, label: string, command: string, args: readonly string[], maximum: number): void {
  const value = json(regularBytes(observed, `${label}.json`, 64 * 1024));
  exactFields(value, ['status', 'command', 'args', 'timeoutMs', 'maxCaptureBytesTotal', 'strictUtf8', 'exitCode', 'signal', 'facts']);
  assert.equal(value['status'], 'completed'); assert.equal(value['command'], command); assert.deepEqual(value['args'], args);
  assert.equal(value['timeoutMs'], 60_000); assert.equal(value['maxCaptureBytesTotal'], maximum); assert.equal(value['strictUtf8'], true);
  assert.equal(value['exitCode'], 0); assert.equal(value['signal'], null);
  const facts = object(value['facts']);
  exactFields(facts, ['initiatingCause', 'completionRequestedBeforeExitObservation', 'observedExit', 'lateFailureCodes', 'outputBounded', 'incompleteCustody']);
  assert.equal(facts['initiatingCause'], 'exit'); assert.equal(facts['completionRequestedBeforeExitObservation'], false);
  assert.deepEqual(facts['observedExit'], { exitCode: 0, signal: null }); assert.deepEqual(facts['lateFailureCodes'], []);
  assert.equal(facts['outputBounded'], true); assert.equal(facts['incompleteCustody'], false);
  assert.equal(regularBytes(observed, `${label}.stderr`, maximum).length, 0, 'unexpected original process stderr');
}
function localCargoPath(originalRoot: string, value: unknown): string {
  const absolute = text(value); assert.ok(isAbsolute(absolute) && !absolute.split(sep).includes('..'));
  return path(relative(originalRoot, absolute));
}

export function checkKeeperModuleCandidate(options: Readonly<{ root: string; observed: string }>) {
  try {
    assert.ok(isAbsolute(options.root) && isAbsolute(options.observed));
    const root = realpathSync(options.root); const observed = realpathSync(options.observed);
    assert.ok(observed !== root && !observed.startsWith(`${root}${sep}`));
    const historicalIdentity = verifyKeeperHistoricalInputs(root);
    for (const [file, digest] of Object.entries(NATIVE_PINS)) assert.equal(sha256(regularBytes(root, file, 2 * 1024 * 1024)), digest);
    const reportBytes = regularBytes(observed, 'producer.stdout', 4 * 1024 * 1024); const report = json(reportBytes);
    // Bind bytes and original Cargo facts before projection; the pure entrypoint uses this same validator.
    const source = validateRustSourceFacts(report);
    for (const [file, digest] of Object.entries(source.snapshots)) assert.equal(sha256(regularBytes(root, file, 2 * 1024 * 1024)), digest,
      `original source snapshot changed: ${file}`);
    const launch = json(regularBytes(observed, 'launch.json', 64 * 1024));
    exactFields(launch, ['schema', 'root', 'sourceProfile', 'repositoryAdmission', 'node', 'executor', 'identities', 'snapshots']);
    assert.equal(launch['schema'], 'keeper-rust-facts-launch-v1'); assert.equal(launch['sourceProfile'], SOURCE_PROFILE);
    assert.equal(launch['repositoryAdmission'], false); assert.equal(launch['node'], 'v26.12.1'); assert.equal(launch['executor'], 'node-or-bun@0.3.0');
    const originalRoot = text(launch['root']); assert.ok(isAbsolute(originalRoot));
    const identities = object(launch['identities']); exactFields(identities, ['rustc', 'cargo', 'producer']);
    const toolPath = (name: string): string => {
      const identity = object(identities[name]); exactFields(identity, ['path', 'sha256']);
      assert.match(text(identity['sha256']), /^[a-f0-9]{64}$/u); const file = text(identity['path']); assert.ok(isAbsolute(file)); return file;
    };
    const observationsBytes = regularBytes(observed, 'observations.json', 4 * 1024 * 1024); const observations = json(observationsBytes);
    exactFields(observations, ['schema', 'compiler', 'cargo', 'snapshots']);
    assert.equal(observations['schema'], 'keeper-rust-tool-observations-v1');
    assert.equal(observations['compiler'], source.compiler);
    assert.ok(source.compiler.startsWith('rustc 1.97.1 ') && source.compiler.split('\n').includes('release: 1.97.1')
      && source.compiler.split('\n').includes('host: x86_64-unknown-linux-gnu'));
    assert.equal(regularBytes(observed, 'rustc.stdout', 64 * 1024).toString('utf8'), source.compiler);
    receipt(observed, 'rustc', toolPath('rustc'), ['--version', '--verbose'], 64 * 1024);
    assert.deepEqual(observations['snapshots'], launch['snapshots']);
    const originalSnapshots = object(observations['snapshots']);
    const expectedManifests = [...HISTORICAL_PACKAGES.map(pkg => `fixture-oracle/crates/${pkg.directory}/Cargo.toml`),
      'fixture-oracle/Cargo.toml', 'fixture-oracle/Cargo.lock', 'fixture-oracle/rust-toolchain.toml', ...Object.keys(NATIVE_PINS)];
    assert.deepEqual(Object.keys(originalSnapshots).sort(), expectedManifests.sort());
    for (const [file, digest] of Object.entries(originalSnapshots)) assert.equal(digest, source.snapshots[file]);
    const cargo = array(observations['cargo']); assert.equal(cargo.length, 2);
    const targets: Context[] = []; const packages: { manifest: string; name: string; version: string; metadataSha256: string }[] = [];
    for (const [index, entry] of cargo.entries()) {
      const item = object(entry); exactFields(item, ['manifest', 'stdout', 'sha256']);
      const manifest = ['fixture-oracle/Cargo.toml', 'init-fixture/Cargo.toml'][index]; assert.ok(manifest);
      assert.equal(item['manifest'], manifest); const stdout = text(item['stdout']); assert.equal(sha256(stdout), item['sha256']);
      const label = `cargo-${dirname(manifest)}`;
      assert.equal(regularBytes(observed, `${label}.stdout`, 4 * 1024 * 1024).toString('utf8'), stdout);
      receipt(observed, label, toolPath('cargo'), ['metadata', '--format-version', '1', '--locked', '--offline', '--no-deps', '--manifest-path', manifest], 4 * 1024 * 1024);
      const metadata = object(JSON.parse(stdout) as unknown); assert.equal(metadata['version'], 1); assert.equal(metadata['resolve'], null);
      assert.equal(localCargoPath(originalRoot, metadata['workspace_root']), dirname(manifest));
      for (const value of array(metadata['packages'])) {
        const pkg = object(value); const packagePath = localCargoPath(originalRoot, pkg['manifest_path']);
        const expected = HISTORICAL_PACKAGES.find(selected => packagePath === `fixture-oracle/crates/${selected.directory}/Cargo.toml`);
        const name = text(pkg['name']); const version = text(pkg['version']);
        assert.equal(name, expected?.name ?? 'custody-init-fixture'); assert.equal(version, expected ? '0.0.0-spike' : '0.0.0-fixture');
        assert.ok(expected ? index === 0 : index === 1 && packagePath === 'init-fixture/Cargo.toml'); assert.equal(pkg['source'], null);
        packages.push({ manifest: packagePath, name, version, metadataSha256: sha256(stdout) });
        for (const value of array(pkg['targets'])) {
          const target = object(value); const kinds = array(target['kind']); assert.equal(kinds.length, 1);
          const targetKind = kinds[0]; assert.ok(targetKind === 'lib' || targetKind === 'bin' || targetKind === 'test');
          const selected = { package: packagePath, target: text(target['name']), targetKind, source: localCargoPath(originalRoot, target['src_path']) };
          if (targetKind !== 'test') targets.push({ ...selected, targetKind, kind: 'production' });
          targets.push({ ...selected, targetKind, kind: 'test' });
        }
      }
    }
    assert.equal(packages.length, 5); assert.equal(new Set(packages.map(pkg => pkg.manifest)).size, 5);
    const identity = (context: Context): string => JSON.stringify([context.package, context.target, context.targetKind, context.source, context.kind]);
    assert.deepEqual(targets.map(identity).sort(), Object.values(source.coverage.contexts).map(identity).sort(), 'Cargo/context census differs');
    const producer = json(regularBytes(observed, 'producer.json', 64 * 1024)); const args = array(producer['args']).map(text);
    assert.equal(args.length, 2); assert.equal(args[0], originalRoot); assert.ok(args[1] && isAbsolute(args[1]) && basename(args[1]) === 'observations.json');
    receipt(observed, 'producer', toolPath('producer'), args, 4 * 1024 * 1024);
    const retained = json(regularBytes(observed, 'source-result.json', 1024 * 1024));
    exactFields(retained, ['sourceComplete', 'repositoryAdmission', 'architecture', 'producerStdoutSha256', 'snapshots']);
    assert.equal(retained['sourceComplete'], true); assert.equal(retained['repositoryAdmission'], false);
    assert.equal(retained['producerStdoutSha256'], sha256(reportBytes)); assert.deepEqual(retained['snapshots'], source.snapshots);
    const architecture = object(retained['architecture']); assert.equal(architecture['status'], 'refused');
    assert.equal(architecture['reason'], 'missing-owned-rust-fms-profile'); assert.deepEqual(architecture['coverage'], source.coverage);
    const result = checkRustModuleCandidate(report, KEEPER_MODULE_CANDIDATE);
    if (result.status === 'refused') return { ...result, candidateOk: false };
    return { ...result, schema: 'keeper-rust-finite-module-candidate-v1', candidateOk: result.moduleChecksOk,
      historicalIdentity, packages, producerStdoutSha256: sha256(reportBytes), observationsSha256: sha256(observationsBytes),
      candidateProfileSha256: sha256(JSON.stringify(KEEPER_MODULE_CANDIDATE)), sourceRoot: root, originalSourceRoot: originalRoot };
  } catch (error) {
    return { ...LIMITS, status: 'refused' as const, candidateOk: false,
      detail: error instanceof Error ? error.message : 'invalid Keeper candidate evidence' };
  }
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { values } = parseArgs({ options: { root: { type: 'string' }, observed: { type: 'string' }, output: { type: 'string' } }, strict: true });
  const { root, observed, output } = values; assert.ok(root && observed && output && [root, observed, output].every(isAbsolute));
  const source = realpathSync(root); const destination = join(realpathSync(dirname(output)), basename(output));
  assert.ok(destination !== source && !destination.startsWith(`${source}${sep}`), 'candidate evidence belongs outside source');
  const result = checkKeeperModuleCandidate({ root, observed }); const serialized = `${JSON.stringify(result, null, 2)}\n`;
  assert.ok(Buffer.byteLength(serialized) <= 8 * 1024 * 1024, 'candidate result exceeds its evidence bound');
  writeFileSync(destination, serialized, { flag: 'wx', mode: 0o600 });
  process.stdout.write(`${JSON.stringify({ status: result.status, candidateOk: result.candidateOk, repositoryAdmission: false, output: destination })}\n`);
  if (!result.candidateOk) process.exitCode = 1;
}
