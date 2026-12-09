import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createProcessExecutor, isProcessRuntimeError, type ProcessRunResult } from 'node-or-bun';
import { createNodeProcessAdapter } from 'node-or-bun/node';
import { observeFailedCreateEvents } from './failed-create-diagnostics.ts';
import { prepareSignedNode, retainedEfInput } from './signed-node.ts';

const project = fileURLToPath(new URL('../', import.meta.url));
const repository = dirname(project.slice(0, -1));
const packageOnly = process.argv.slice(2).join(' ') === '--package-only';
const relocation = process.argv[2] === '--relocated-node-only' && process.argv.length === 6;
assert.ok(process.argv.length === 2 || packageOnly || relocation, 'only the closed preparation/relocation options are supported');
assert.equal(process.version, 'v24.22.3');
const parent = packageOnly ? process.env.CUSTODY_TS_PACKAGE_EVIDENCE : process.env.NATIVE_KEEPER_EVIDENCE;
assert.ok(parent, 'explicit qualification evidence root required');
const evidence = packageOnly ? resolve(parent) : join(parent, 'ts-client');
mkdirSync(evidence, { mode: 0o700 });
const temporary = mkdtempSync(join(tmpdir(), 'custody-ts-consumer-'));
const archives = join(evidence, 'archives');
mkdirSync(archives, { mode: 0o700 });
let commandIndex = 0;
let signedNode: Awaited<ReturnType<typeof prepareSignedNode>> | undefined;
let retainTemporary = false;
let relocationComplete = false, loadPhase = 'not_requested';
let qualificationFailed = false, nativeStartedAt: number | undefined;
const bundle = join(temporary, 'verified-export');
let exported: Record<string, unknown> | undefined;

function save(path: string, value: unknown): void { writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`, { flag: 'wx', mode: 0o600 }); }
function digest(path: string): string {
  const metadata = statSync(path);
  assert.ok(metadata.isFile() && metadata.size <= 64 * 1024 * 1024, 'bounded exact input');
  const bytes = readFileSync(path);
  assert.equal(bytes.length, metadata.size);
  return createHash('sha256').update(bytes).digest('hex');
}
function run(label: string, executable: string, args: readonly string[], cwd: string, extra: NodeJS.ProcessEnv = {}, timeout = 180000, expectedStatus = 0, maxBuffer = 8 * 1024 * 1024): string {
  // Local preparation may keep the already verified store outside the small
  // checkout. Preserve that exact store, while each isolated consumer retains
  // its own node_modules/virtual closure. Hosted default installation needs no
  // overrides; none changes dependency or engine enforcement.
  const store = process.env.CUSTODY_TS_PNPM_STORE;
  const virtual = process.env.CUSTODY_TS_PNPM_VIRTUAL;
  const ownWorkspace = resolve(cwd).startsWith(resolve(project));
  const location: NodeJS.ProcessEnv = executable === 'pnpm' ? {
    ...(store ? { PNPM_CONFIG_STORE_DIR: store } : {}),
    ...(virtual && ownWorkspace ? { PNPM_CONFIG_VIRTUAL_STORE_DIR: virtual } : {}),
  } : {};
  const result = spawnSync(executable, args, { cwd, encoding: 'utf8', env: { ...process.env, ...location, ...extra }, timeout, maxBuffer });
  const filename = `${String(++commandIndex).padStart(2, '0')}-${label}.log`;
  const captured = `${result.stdout ?? ''}${result.stderr ?? ''}`;
  writeFileSync(join(evidence, filename), captured, { flag: 'wx' });
  const failureExcerpt = Buffer.from(captured).subarray(-64 * 1024).toString('utf8');
  assert.equal(result.error, undefined, `${label}: ${result.error?.message}\n${failureExcerpt}`);
  assert.equal(result.status, expectedStatus, `${label}: see ${filename} (last 64 KiB below)\n${failureExcerpt}`);
  return result.stdout;
}
const controlExecutor = createProcessExecutor(createNodeProcessAdapter());
async function runControl(label: string, executable: string, args: readonly string[], cwd: string,
  extra: NodeJS.ProcessEnv = {}, timeoutMs = 180000, expectedExitCode = 0, maxCaptureBytesTotal = 4 * 1024 * 1024): Promise<string> {
  const name = `${String(++commandIndex).padStart(2, '0')}-${label}`;
  const filename = `${name}.log`;
  const request = { executor: 'node-or-bun@0.3.0', strictUtf8: true, timeoutMs, maxCaptureBytesTotal, expectedExitCode };
  const environment = Object.fromEntries(Object.entries({ ...process.env, ...extra })
    .filter((entry): entry is [string, string] => entry[1] !== undefined));
  let result: ProcessRunResult;
  try {
    result = await controlExecutor.run({ command: executable, args, cwd, environment,
      timeoutMs, maxCaptureBytesTotal, strictUtf8: true });
  } catch (error) {
    const runtime = isProcessRuntimeError(error) ? error : undefined;
    const output = runtime?.output;
    writeFileSync(join(evidence, filename), output ? `${output.stdout}${output.stderr}` : '', { flag: 'wx' });
    save(join(evidence, `${name}.json`), { ...request, status: 'failed', code: runtime?.code ?? null,
      facts: runtime?.facts ?? null, outputAvailable: output !== undefined && output !== null });
    throw error;
  }
  const captured = `${result.stdout}${result.stderr}`;
  writeFileSync(join(evidence, filename), captured, { flag: 'wx' });
  save(join(evidence, `${name}.json`), { ...request, status: 'completed', exitCode: result.exitCode,
    signal: result.signal, facts: result.facts, outputAvailable: true });
  const failureExcerpt = Buffer.from(captured).subarray(-64 * 1024).toString('utf8');
  assert.equal(result.signal, null, `${label}: see ${filename} (last 64 KiB below)\n${failureExcerpt}`);
  assert.equal(result.exitCode, expectedExitCode, `${label}: see ${filename} (last 64 KiB below)\n${failureExcerpt}`);
  return result.stdout;
}
function parsed(text: string): Record<string, unknown> {
  const value: unknown = JSON.parse(text);
  assert.ok(typeof value === 'object' && value !== null && !Array.isArray(value));
  return Object.fromEntries(Object.entries(value));
}
function copyEvidence(directory: string, label: string): void {
  const target = join(evidence, label); mkdirSync(target, { mode: 0o700 });
  let count = 0, total = 0;
  function visit(from: string, to: string): void {
    for (const entry of readdirSync(from, { withFileTypes: true })) {
      if (entry.name === 'node_modules') continue;
      const path = join(from, entry.name), destination = join(to, entry.name);
      const metadata = lstatSync(path);
      assert.ok(!metadata.isSymbolicLink(), 'retain ordinary owned consumer files only');
      if (entry.isDirectory()) { mkdirSync(destination); visit(path, destination); }
      else {
        assert.ok(metadata.isFile() && metadata.size <= 512 * 1024);
        count++; total += metadata.size;
        assert.ok(count <= 100 && total <= 2 * 1024 * 1024, 'bounded consumer source evidence');
        copyFileSync(path, destination);
      }
    }
  }
  visit(directory, target);
}
function checkTap(output: string, count: number): void {
  for (const [key, expected] of [['tests', count], ['pass', count], ['fail', 0], ['cancelled', 0], ['skipped', 0], ['todo', 0]] as const) {
    const found = [...output.matchAll(new RegExp(`^# ${key} (\\d+)$`, 'gmu'))];
    assert.equal(found.length, 1, `one actual ${key} census`);
    assert.equal(Number(found[0]?.[1]), expected, `${key} census`);
  }
}
function isolated(label: string, dependencies: Readonly<Record<string, string>>, sources: readonly string[]): string {
  const directory = join(temporary, label); mkdirSync(directory, { mode: 0o700 });
  save(join(directory, 'package.json'), { name: `custody-${label}-consumer`, private: true, version: '0.0.0', type: 'module',
    engines: { node: '24.22.3' }, packageManager: 'pnpm@11.25.0', dependencies,
    devDependencies: { typescript: '7.0.2', '@types/node': '24.19.1' } });
  if (dependencies['@custody-fixture/client']) {
    // The private 0.0.0 contract has no registry publication. Bind the client's
    // matching declared edge to the exact SAME retained contract tarball,
    // rather than resolving a workspace directory or fabricating a release.
    const contract = dependencies['@custody-fixture/contract'];
    assert.ok(contract?.startsWith('file:'));
    writeFileSync(join(directory, 'pnpm-workspace.yaml'), `packages: []\noverrides:\n  '@custody-fixture/client@0.0.0>@custody-fixture/contract@0.0.0': ${JSON.stringify(contract)}\n`, { flag: 'wx' });
  }
  const base = parsed(readFileSync(join(project, 'tsconfig.base.json'), 'utf8'));
  assert.ok(typeof base.compilerOptions === 'object' && base.compilerOptions !== null);
  save(join(directory, 'tsconfig.json'), { compilerOptions: { ...base.compilerOptions, types: ['node'], outDir: 'dist', declaration: false }, include: ['*.ts'] });
  for (const source of sources) copyFileSync(join(project, 'consumer', source), join(directory, source));
  run(`${label}-install`, 'pnpm', ['install', '--offline', '--ignore-scripts', '--engine-strict', '--strict-peer-dependencies'], directory);
  const selectedContract = realpathSync(join(directory, 'node_modules/@custody-fixture/contract'));
  assert.ok(selectedContract.startsWith(`${directory}/node_modules/`));
  let selectedClient: string | null = null;
  if (dependencies['@custody-fixture/client']) {
    selectedClient = realpathSync(join(directory, 'node_modules/@custody-fixture/client'));
    assert.ok(selectedClient.startsWith(`${directory}/node_modules/`));
    assert.equal(realpathSync(join(dirname(selectedClient), 'contract')), selectedContract, 'one exact installed contract closure');
    const installed = parsed(readFileSync(join(selectedClient, 'package.json'), 'utf8'));
    assert.deepEqual(installed.dependencies, { '@custody-fixture/contract': '0.0.0' }, 'archive manifest remains unchanged');
  }
  let selectedEf: string | null = null;
  if (dependencies['@extension-foundation/node-artifact']) {
    selectedEf = realpathSync(join(directory, 'node_modules/@extension-foundation/node-artifact'));
    assert.ok(selectedEf.startsWith(`${directory}/node_modules/`));
    assert.deepEqual(parsed(readFileSync(join(selectedEf, 'package.json'), 'utf8')).dependencies, { 'es-module-lexer': '3.0.5' });
  }
  save(join(directory, 'installed-closure.json'), { selectedContract, selectedClient, selectedEf,
    contractManifestSha256: digest(join(selectedContract, 'package.json')), contractEntrySha256: digest(join(selectedContract, 'dist/index.js')),
    clientManifestSha256: selectedClient ? digest(join(selectedClient, 'package.json')) : null });
  assert.equal(run(`${label}-compiler`, 'pnpm', ['exec', 'tsc', '--version'], directory).trim(), 'Version 7.0.2');
  run(`${label}-typecheck`, 'pnpm', ['exec', 'tsc', '--project', 'tsconfig.json'], directory);
  return directory;
}

try {
  assert.equal(run('package-manager', 'pnpm', ['--version'], project).trim(), '11.25.0');
  const head = run('source-head', 'git', ['rev-parse', 'HEAD'], repository).trim();
  const tree = run('source-tree', 'git', ['rev-parse', 'HEAD^{tree}'], repository).trim();
  const sourceStatus = run('source-status', 'git', ['status', '--porcelain=v1', '--untracked-files=no'], repository).trim();
  if (!packageOnly) assert.equal(sourceStatus, '', 'actual qualification requires unchanged tracked source');
  if (relocation) {
    retainTemporary = true;
    const zip = process.argv[3], sha = process.argv[4]?.replace(/^sha256:/u, ''), id = process.argv[5];
    assert.ok(zip && sha && id); assert.match(sha, /^[a-f0-9]{64}$/u); assert.match(id, /^[0-9]+$/u);
    const helper = join(repository, 'scripts/native-development-bundle.py'), rejected = join(temporary, 'refused-export');
    const wrong = (sha.startsWith('a') ? 'b' : 'a') + sha.slice(1);
    await runControl('wrong-external-digest', 'python3', [helper, 'extract', zip, wrong, rejected], repository, {}, 120000, 1, 65536);
    assert.ok(readFileSync(join(evidence, `${String(commandIndex).padStart(2, '0')}-wrong-external-digest.log`), 'utf8').includes('external_zip_digest_mismatch'));
    assert.equal(existsSync(rejected), false);
    await runControl('verify-extract-export', 'python3', [helper, 'extract', zip, sha, bundle], repository, {}, 120000, 0, 65536);
    exported = parsed(readFileSync(join(bundle, 'manifest.json'), 'utf8'));
    const tuple = parsed(JSON.stringify(exported.tuple)); assert.equal(typeof tuple.imageId, 'string');
    save(join(evidence, 'export-input.json'), { artifactId: id, externalZipSha256: sha, manifest: exported, wrongDigestRefusedBeforeExtraction: true });
    process.env.NATIVE_KEEPER_EXECUTABLE = join(bundle, 'keeper'); process.env.NATIVE_KEEPER_INIT_EXECUTABLE = join(bundle, 'init');
    process.env.NATIVE_KEEPER_IMAGE = String(tuple.imageId); process.env.NATIVE_KEEPER_NODE_IMAGE = String(tuple.imageId);
    process.env.NATIVE_KEEPER_NODE_PAYLOAD = join(bundle, 'payload.mjs'); process.env.NATIVE_KEEPER_NODE_TUPLE = join(temporary, 'node-tuple.json');
    save(process.env.NATIVE_KEEPER_NODE_TUPLE, tuple);
    process.env.NATIVE_KEEPER_DOCKER = realpathSync((await runControl('docker-path', 'which', ['docker'], repository)).trim());
    process.env.NATIVE_KEEPER_CURL = realpathSync((await runControl('curl-path', 'which', ['curl'], repository)).trim());
    process.env.NATIVE_KEEPER_ENDPOINT = 'unix:///var/run/docker.sock';
  }
  const efInput = retainedEfInput(project); save(join(evidence, 'ef-inputs.json'), efInput.record);
  const clientSource: { path: string; sha256: string; bytes: number }[] = [];
  function sourceInputs(directory: string, prefix = ''): void {
    for (const entry of readdirSync(directory, { withFileTypes: true })) {
      if (entry.name === 'node_modules' || entry.name === 'dist') continue;
      const path = join(directory, entry.name), relative = `${prefix}${entry.name}`;
      if (entry.isDirectory()) sourceInputs(path, `${relative}/`);
      else { assert.ok(entry.isFile()); clientSource.push({ path: relative, sha256: digest(path), bytes: statSync(path).size }); }
    }
  }
  sourceInputs(project);
  clientSource.sort((a, b) => a.path.localeCompare(b.path));
  save(join(evidence, 'client-source-manifest.json'), { head, tree, sourceStatus, clientSource });
  if (relocation) {
    copyFileSync(join(bundle, 'contract.tgz'), join(archives, 'custody-fixture-contract-0.0.0.tgz'));
    copyFileSync(join(bundle, 'client.tgz'), join(archives, 'custody-fixture-client-0.0.0.tgz'));
  } else {
    run('pack-contract', 'pnpm', ['pack', '--pack-destination', archives], join(project, 'packages/contract'));
    run('pack-client', 'pnpm', ['pack', '--pack-destination', archives], join(project, 'packages/client'));
  }
  const names = readdirSync(archives).filter(name => name.endsWith('.tgz')).sort();
  assert.deepEqual(names, ['custody-fixture-client-0.0.0.tgz', 'custody-fixture-contract-0.0.0.tgz']);
  const contractTar = join(archives, 'custody-fixture-contract-0.0.0.tgz');
  const clientTar = join(archives, 'custody-fixture-client-0.0.0.tgz');
  const contractManifest = parsed(run('packed-contract-manifest', 'tar', ['-xOf', contractTar, 'package/package.json'], project));
  const clientManifest = parsed(run('packed-client-manifest', 'tar', ['-xOf', clientTar, 'package/package.json'], project));
  assert.deepEqual(contractManifest.dependencies ?? {}, {});
  assert.deepEqual(clientManifest.dependencies, { '@custody-fixture/contract': '0.0.0' });
  const packages = names.map(name => ({ name, sha256: digest(join(archives, name)), bytes: statSync(join(archives, name)).size,
    integrity: `sha512-${createHash('sha512').update(readFileSync(join(archives, name))).digest('base64')}` }));
  save(join(evidence, 'package-inputs.json'), { head, tree, sourceStatus, node: process.version, pnpm: '11.25.0', typescript: '7.0.2', packages,
    contractManifest, clientManifest, ownerLockSha256: digest(join(project, 'pnpm-lock.yaml')) });
  if (relocation) assert.deepEqual(packages, exported?.packages);
  else {
    const contract = isolated('contract-only', { '@custody-fixture/contract': `file:${contractTar}` }, ['contract-only.test.ts']);
    const contractLog = run('contract-only-execute', process.execPath, ['--permission', `--allow-fs-read=${contract}`, '--test-reporter=tap', 'dist/contract-only.test.js'], contract);
    checkTap(contractLog, 1); copyEvidence(contract, 'contract-only-consumer');
  }
  const client = isolated('native', { '@custody-fixture/contract': `file:${contractTar}`, '@custody-fixture/client': `file:${clientTar}`,
    '@extension-foundation/node-artifact': `file:${efInput.archive}` }, ['support.ts', 'native.test.ts', 'node-document.test.ts', 'signed-node.ts', 'relocation-refusal.ts']);
  copyEvidence(client, 'native-consumer');
  if (packageOnly) {
    save(join(evidence, 'summary.json'), { status: 'package-only-preparation', head, tree, sourceStatus, contractOnlyTests: 1, nativeTests: 0,
      noNativeExecutionClaim: true, packages, efArchiveSha256: efInput.sha256 });
    console.log('client_package_preparation contract-only=1 native=0');
  } else {
    const keeper = process.env.NATIVE_KEEPER_EXECUTABLE, init = process.env.NATIVE_KEEPER_INIT_EXECUTABLE;
    const image = process.env.NATIVE_KEEPER_IMAGE;
    assert.ok(keeper && init && image);
    assert.match(image, /^sha256:[a-f0-9]{64}$/u);
    const artifact = { kind: 'native-development-fixture', protocolVersion: 1, profile: 'closed-native-keeper-test-v2',
      keeper: { path: realpathSync(keeper), sha256: digest(keeper) }, init: { path: realpathSync(init), sha256: digest(init) }, imageId: image };
    const artifactPath = join(evidence, 'native-artifact.json'); save(artifactPath, artifact);
    const nodeImage = process.env.NATIVE_KEEPER_NODE_IMAGE, nodePayload = process.env.NATIVE_KEEPER_NODE_PAYLOAD;
    const nodeTuplePath = process.env.NATIVE_KEEPER_NODE_TUPLE;
    assert.ok(nodeImage && nodePayload && nodeTuplePath);
    assert.match(nodeImage, /^sha256:[a-f0-9]{64}$/u);
    const nodeTuple = parsed(readFileSync(nodeTuplePath, 'utf8'));
    assert.equal(nodeTuple.imageId, nodeImage); assert.equal(nodeTuple.initSha256, artifact.init.sha256);
    assert.equal(nodeTuple.payloadSha256, digest(nodePayload)); assert.equal(nodeTuple.expectedPayloadSha256, digest(nodePayload));
    assert.equal(nodeTuple.bootstrapSha256, digest(relocation ? join(bundle, 'bootstrap.mjs') : join(project, 'node-payload/dist/bootstrap.js')));
    const nodeArtifact = { ...artifact, imageId: nodeImage };
    const nodeArtifactPath = join(evidence, 'native-node-artifact.json'); save(nodeArtifactPath, nodeArtifact);
    if (relocation) {
      await runControl('relocated-binary-refusal', process.execPath, ['dist/relocation-refusal.js'], client,
        { CUSTODY_TS_EVIDENCE: evidence, CUSTODY_TS_NODE_ARTIFACT: nodeArtifactPath });
      const docker = process.env.NATIVE_KEEPER_DOCKER; assert.ok(docker);
      const config = join(temporary, 'docker-config'); mkdirSync(config, { mode: 0o700 });
      const args = ['--host', 'unix:///var/run/docker.sock', '--config', config];
      loadPhase = 'original_load_outcome_unknown';
      save(join(evidence, 'image-load-intent.json'), { imageId: nodeImage, loadPhase, retainedUntilRunnerDisposal: true });
      await runControl('original-image-load', docker, [...args, 'image', 'load', '--input', join(bundle, 'node-image.tar')], repository, {}, 120000, 0, 65536);
      const images: unknown = JSON.parse(await runControl('loaded-image-observation', docker, [...args, 'image', 'inspect', nodeImage], repository, {}, 3000, 0, 65536));
      assert.ok(Array.isArray(images) && images.length === 1);
      const image = parsed(JSON.stringify(images[0]));
      assert.equal(image.Id, nodeImage); assert.equal(image.Os, 'linux'); assert.equal(image.Architecture, 'amd64');
      loadPhase = 'original_load_completed';
      save(join(evidence, 'loaded-image.json'), { image, loadPhase, retainedUntilRunnerDisposal: true, noImageRemovalAuthority: true });
    }
    const efTools = process.env.EF_ARTIFACT_TOOLS_DIR; assert.ok(efTools);
    retainTemporary = true; // Setup/cleanup uncertainty must retain the original root.
    signedNode = await prepareSignedNode(nodePayload, join(temporary, 'signed-node'), efTools);
    assert.equal(signedNode.identity.moduleSha256, nodeTuple.payloadSha256);
    save(join(evidence, 'signed-node-input.json'), { ...signedNode.identity, efArchiveSha256: efInput.sha256 });
    nativeStartedAt = Date.now();
    const log = run('native-execute', process.execPath, ['--test', '--test-concurrency=1', '--test-reporter=tap', ...(relocation ? [] : ['dist/native.test.js']), 'dist/node-document.test.js'], client,
      { CUSTODY_TS_EVIDENCE: evidence, CUSTODY_TS_ARTIFACT: artifactPath,
        CUSTODY_TS_NODE_ARTIFACT: nodeArtifactPath, CUSTODY_TS_NODE_EXPECTED_SHA: digest(nodePayload),
        CUSTODY_TS_NODE_SIGNED_INPUT: signedNode.inputPath }, 300000);
    checkTap(log, relocation ? 4 : 11);
    assert.ok(!log.includes('{"kind":"payload_evaluated"}'), 'guest entry must not be evaluated in the host test process');
    assert.equal(parsed(readFileSync(join(evidence, 'node-signature-refusal.json'), 'utf8')).nativeAttemptAllocated, false);
    const cases = readdirSync(evidence).filter(name => name.startsWith('ts-')).sort();
    assert.deepEqual(cases, relocation ? ['ts-node-changed-bytes', 'ts-node-positive', 'ts-node-revocation'] :
      ['ts-abort', 'ts-crash-recovery', 'ts-echo', 'ts-expired-dispatch', 'ts-live-exclusion', 'ts-lost-start',
        'ts-node-changed-bytes', 'ts-node-positive', 'ts-node-revocation', 'ts-partial-input']);
    for (const name of cases) {
      const path = join(evidence, name, 'consumer-result.json'); assert.ok(statSync(path).isFile());
      assert.equal(readdirSync(join(evidence, name)).some(entry => entry.includes('rescue')), false, 'no TEST rescue in accepted consumer cases');
    }
    const completedSigning = signedNode;
    signedNode = undefined; // The original close must not be retried if it fails.
    try { await completedSigning.close(); retainTemporary = false; }
    catch (error) { save(join(evidence, 'signing-cleanup-debt.json'), { temporary, error: String(error) }); throw error; }
    if (relocation) {
      retainTemporary = true; // A failed staging removal must not be retried or reported as passed.
      rmSync(temporary, { recursive: true }); retainTemporary = false; relocationComplete = true;
    }
    save(join(evidence, 'summary.json'), { status: 'passed', head, tree, sourceStatus, contractOnlyTests: relocation ? 0 : 1, nativeTests: relocation ? 4 : 11,
      originalKeeperAttempts: relocation ? 3 : 10, recoveryAttempts: relocation ? 0 : 3, actualDockerTarget: process.env.NATIVE_KEEPER_ENDPOINT,
      relocation, originalPrivateStagingRemoved: relocationComplete, loadPhase,
      artifact, nodeArtifact, nodeTuple, signedExecutable: completedSigning.identity, efArchiveSha256: efInput.sha256,
      preAcquisitionSignatureRefusals: 1, packages, cases, notProductionQualification: true });
    console.log(relocation ? 'client_native_relocation native=4 original-keeper=3 signature-refusal=1' : 'client_native_qualification contract-only=1 native=11 original-keeper=10 recovery=3 signature-refusal=1');
  }
} catch (error) {
  qualificationFailed = true;
  save(join(evidence, 'failure.json'), { status: 'failed', error: error instanceof Error ? error.stack : String(error), packageOnly });
  if (relocation) save(join(evidence, 'bootstrap-debt.json'), { temporary, loadPhase, originalStagingRemoved: relocationComplete, noImageRemovalAuthority: true });
  throw error;
} finally {
  try {
    if (signedNode) {
      try { await signedNode.close(); retainTemporary = false; }
      catch (error) { save(join(evidence, 'signing-cleanup-debt.json'), { temporary, error: String(error) }); throw error; }
    }
    if (relocation && !relocationComplete) retainTemporary = true;
    if (!retainTemporary && !relocationComplete) rmSync(temporary, { recursive: true, force: true });
  } finally {
    const docker = process.env.NATIVE_KEEPER_DOCKER, endpoint = process.env.NATIVE_KEEPER_ENDPOINT, imageId = process.env.NATIVE_KEEPER_NODE_IMAGE;
    if (qualificationFailed && relocation && nativeStartedAt !== undefined && docker && endpoint && imageId) {
      await observeFailedCreateEvents({ evidenceRoot: evidence, nativeStartedAt, docker, endpoint, imageId }, controlExecutor,
        record => save(join(evidence, 'failed-create-events.json'), record));
    }
  }
}
