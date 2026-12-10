import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { isAbsolute, join } from 'node:path';
import { test } from 'node:test';
import { STANDARD } from '@agent-teams/feature-module-standard';
import { sha256 } from '../collect.ts';
import { checkRustArchitecture, type RustFmsProfile } from '../fms.ts';

function object(value: unknown): Record<string, unknown> {
  assert.ok(value !== null && typeof value === 'object' && !Array.isArray(value));
  return Object.fromEntries(Object.entries(value));
}
function parsedFixture(name: string): Record<string, unknown> {
  const directory = process.env['KEEPER_RUST_FACTS_TEST_EXPORT_DIR'];
  assert.ok(directory && isAbsolute(directory), 'run the Rust parsed-fixture export test first');
  const fixture = object(JSON.parse(readFileSync(join(directory, `${name}.json`), 'utf8')) as unknown);
  assert.equal(fixture['testOnly'], true);
  const report = object(fixture['report']); const sources = object(fixture['sources']);
  const snapshots = object(report['snapshots']);
  assert.deepEqual(Object.keys(sources).sort(), Object.keys(snapshots).sort());
  for (const [path, source] of Object.entries(sources)) {
    assert.equal(typeof source, 'string');
    assert.equal(sha256(String(source)), snapshots[path], 'original parsed fixture bytes differ');
  }
  assert.equal(report['complete'], true);
  return report;
}
function testProfile(report: Record<string, unknown>): RustFmsProfile {
  const files = report['sourceFiles']; assert.ok(Array.isArray(files) && files.every(file => typeof file === 'string'));
  return {
    sourceProfile: 'linux-x86_64-debug-all-targets-v1', standardDigest: STANDARD.digest,
    files: files.map(String), featureRoots: ['fixture-oracle', 'init-fixture'],
    roleRoots: [{ root: 'fixture-oracle/src', role: 'domain' },
      { root: 'fixture-oracle/src/lib.rs', role: 'application' }, { root: 'init-fixture/src', role: 'application' },
      { root: 'init-fixture/src/private.rs', role: 'adapters' }],
    surfaces: { public: ['fixture-oracle/src/lib.rs', 'init-fixture/src/lib.rs'] },
  };
}

test('real parsed public reexport reaches the kernel through its API surface', () => {
  const report = parsedFixture('public'); const result = checkRustArchitecture(report, testProfile(report));
  assert.equal(result.status, 'checked', JSON.stringify(result));
  if (result.status !== 'checked') return;
  assert.equal(result.ok, true, JSON.stringify(result));
  assert.equal(result.production.ok, true); assert.equal(result.tests.ok, true);
  assert.equal(result.repositoryAdmission, false);
  assert.ok(result.projectedImports > 0 && result.observedEdges > result.projectedImports);
});
test('real parsed direct private path fails the public kernel deep-import rule', () => {
  const report = parsedFixture('deep'); const result = checkRustArchitecture(report, testProfile(report));
  assert.equal(result.status, 'checked', JSON.stringify(result));
  if (result.status !== 'checked') return;
  assert.equal(result.ok, false);
  assert.ok(result.production.diagnostics.some(value => value.code === 'deep-import'));
});
test('the same parsed references obey explicit consumer role directions', () => {
  const report = parsedFixture('public'); const profile = testProfile(report);
  const result = checkRustArchitecture(report, { ...profile,
    roleRoots: profile.roleRoots.map(role => role.root === 'fixture-oracle/src/lib.rs' ? { ...role, role: 'contracts' } : role) });
  assert.equal(result.status, 'checked', JSON.stringify(result));
  if (result.status !== 'checked') return;
  assert.equal(result.ok, false);
  assert.ok(result.production.diagnostics.some(value => value.code === 'layer-direction'));
});
test('missing mapping, incomplete observation, dropped census and invented surface are refused', () => {
  const report = parsedFixture('public'); const profile = testProfile(report);
  assert.deepEqual(checkRustArchitecture(report).status, 'refused');
  assert.equal(checkRustArchitecture({ ...report, complete: false }, profile).status, 'refused');
  assert.equal(checkRustArchitecture(report, { ...profile, files: profile.files.slice(1) }).status, 'refused');
  const edges = report['edges']; assert.ok(Array.isArray(edges));
  const altered = edges.map(value => ({ ...object(value), to: 'fixture-oracle/src/invented.rs' }));
  assert.equal(checkRustArchitecture({ ...report, edges: altered }, profile).status, 'refused');
  assert.equal(checkRustArchitecture({ ...report, edges: [] }, profile).status, 'refused');
});

test('inline own-feature tests pass while foreign private tests and production deep imports remain separate failures', () => {
  for (const [name, productionOk, testsOk] of [
    ['inline-own', true, true], ['inline-foreign', true, false], ['production-with-inline', false, true],
    ['changed-test-alias', true, false],
  ] as const) {
    const report = parsedFixture(name); const result = checkRustArchitecture(report, testProfile(report));
    assert.ok(result.status === 'checked', JSON.stringify(result));
    assert.equal(result.production.ok, productionOk, JSON.stringify(result.production));
    assert.equal(result.tests.ok, testsOk, JSON.stringify(result.tests));
    assert.equal(result.ok, productionOk && testsOk);
    const coverage = result.coverage;
    assert.ok(coverage.productionFiles.includes('init-fixture/src/lib.rs'));
    assert.ok(coverage.testFiles.includes('init-fixture/src/lib.rs'));
    assert.ok(coverage.additionalTestEdges.length > 0 && coverage.testProductionLinks.length > 0);
    const all = [...coverage.moduleDeclarations, ...coverage.productionEdges,
      ...coverage.additionalTestEdges, ...coverage.testProductionLinks.map(link => link.testEdge)];
    const edges = report['edges']; assert.ok(Array.isArray(edges));
    assert.deepEqual(all.sort((left, right) => left - right), edges.map((_, index) => index));
    for (const link of coverage.testProductionLinks) {
      const production = object(edges[link.productionEdge]); const test = object(edges[link.testEdge]);
      const { context: productionId, contextKind: _productionKind, ...productionSemantics } = production;
      const { context: testId, contextKind: _testKind, ...testSemantics } = test;
      assert.deepEqual(productionSemantics, testSemantics);
      assert.equal(production['contextKind'], 'production'); assert.equal(test['contextKind'], 'test');
      const productionContext = coverage.contexts[String(productionId)]; const testContext = coverage.contexts[String(testId)];
      assert.ok(productionContext && testContext);
      const { kind: _production, ...productionPeer } = productionContext;
      const { kind: _test, ...testPeer } = testContext;
      assert.deepEqual(productionPeer, testPeer, 'equal names alone must never link different Cargo targets');
    }
    if (name === 'inline-own') assert.ok(coverage.inactiveModules.length > 0, 'inactive inline module remains accounted');
  }
});

function compositionProfile(report: Record<string, unknown>): RustFmsProfile {
  const profile = testProfile(report);
  return { ...profile, featureRoots: [...profile.featureRoots, 'init-fixture/features/child'],
    roleRoots: [...profile.roleRoots, { root: 'init-fixture/src/lib.rs', role: 'composition' },
      { root: 'init-fixture/features/child', role: 'composition' }],
    surfaces: { ...profile.surfaces, compositionSurface: ['init-fixture/features/child/wiring.rs'] } };
}
test('exact production wiring duplicates are covered, additional test wiring and missing production wiring refuse', () => {
  for (const [name, productionOk, testsOk] of [
    ['wired-inline', true, true], ['unwired-inline', false, false], ['illegal-test-wiring', true, false],
  ] as const) {
    const report = parsedFixture(name); const result = checkRustArchitecture(report, compositionProfile(report));
    assert.ok(result.status === 'checked', JSON.stringify(result));
    assert.equal(result.production.ok, productionOk, JSON.stringify(result.production));
    assert.equal(result.tests.ok, testsOk, JSON.stringify(result.tests));
    assert.equal(result.ok, productionOk && testsOk);
    if (!productionOk) assert.ok(result.production.diagnostics.some(value => value.code === 'assembly-missing'));
    if (!testsOk) assert.ok(result.tests.diagnostics.some(value => value.code === 'deep-import'));
  }
  // Even an explicitly public child callable by tests does not satisfy the mandatory production assembly.
  const report = parsedFixture('unwired-inline'); const profile = compositionProfile(report);
  const result = checkRustArchitecture(report, { ...profile, surfaces: { ...profile.surfaces,
    public: [...(profile.surfaces?.public ?? []), 'init-fixture/features/child/wiring.rs'] } });
  assert.ok(result.status === 'checked', JSON.stringify(result));
  assert.equal(result.tests.ok, true, JSON.stringify(result.tests));
  assert.equal(result.production.ok, false); assert.equal(result.ok, false);
  assert.ok(result.production.diagnostics.some(value => value.code === 'assembly-missing'));
});

test('wrong manifest peer, missing test context, changed origin and production relabelling refuse', () => {
  const report = parsedFixture('inline-own'); const profile = testProfile(report);
  const contexts = object(report['contexts']);
  const entry = Object.entries(contexts).find(([, value]) => object(value)['kind'] === 'test'
    && object(value)['source'] === 'init-fixture/src/lib.rs'); assert.ok(entry);
  const [id, value] = entry;
  assert.equal(checkRustArchitecture({ ...report, contexts: { ...contexts,
    [id]: { ...object(value), package: 'fixture-oracle/Cargo.toml' } } }, profile).status, 'refused');
  assert.equal(checkRustArchitecture({ ...report,
    contexts: Object.fromEntries(Object.entries(contexts).filter(([key]) => key !== id)) }, profile).status, 'refused');
  const edges = report['edges']; assert.ok(Array.isArray(edges));
  assert.equal(checkRustArchitecture({ ...report,
    edges: edges.map(value => ({ ...object(value), logicalPath: 'invented' })) }, profile).status, 'refused');
  assert.equal(checkRustArchitecture({ ...report,
    edges: edges.map(value => ({ ...object(value), contextKind: 'test' })) }, profile).status, 'refused');
  assert.equal(checkRustArchitecture(report, { ...profile,
    files: profile.files.filter(file => file !== 'init-fixture/src/lib.rs'), testFiles: ['init-fixture/src/lib.rs'] }).status, 'refused');
});
