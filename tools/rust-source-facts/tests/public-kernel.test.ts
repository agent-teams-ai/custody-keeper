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
      { root: 'fixture-oracle/src/lib.rs', role: 'application' }, { root: 'init-fixture/src', role: 'application' }],
    surfaces: { public: ['fixture-oracle/src/lib.rs', 'init-fixture/src/lib.rs'] },
  };
}

test('real parsed public reexport reaches the kernel through its API surface', () => {
  const report = parsedFixture('public'); const result = checkRustArchitecture(report, testProfile(report));
  assert.equal(result.status, 'checked', JSON.stringify(result));
  if (result.status !== 'checked') return;
  assert.equal(result.kernel.ok, true, JSON.stringify(result.kernel.diagnostics));
  assert.equal(result.repositoryAdmission, false);
  assert.ok(result.projectedImports > 0 && result.observedEdges > result.projectedImports);
});
test('real parsed direct private path fails the public kernel deep-import rule', () => {
  const report = parsedFixture('deep'); const result = checkRustArchitecture(report, testProfile(report));
  assert.equal(result.status, 'checked', JSON.stringify(result));
  if (result.status !== 'checked') return;
  assert.equal(result.kernel.ok, false);
  assert.ok(result.kernel.diagnostics.some(value => value.code === 'deep-import'));
});
test('the same parsed references obey explicit consumer role directions', () => {
  const report = parsedFixture('public'); const profile = testProfile(report);
  const result = checkRustArchitecture(report, { ...profile,
    roleRoots: profile.roleRoots.map(role => role.root === 'fixture-oracle/src/lib.rs' ? { ...role, role: 'contracts' } : role) });
  assert.equal(result.status, 'checked', JSON.stringify(result));
  if (result.status !== 'checked') return;
  assert.equal(result.kernel.ok, false);
  assert.ok(result.kernel.diagnostics.some(value => value.code === 'layer-direction'));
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
