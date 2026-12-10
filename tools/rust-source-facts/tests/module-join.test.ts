import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { isAbsolute, join } from 'node:path';
import { test } from 'node:test';
import { STANDARD } from '@agent-teams/feature-module-standard';
import { sha256 } from '../collect.ts';
import { array, object, SOURCE_PROFILE, text, validateRustSourceFacts, type RustFmsProfile } from '../fms.ts';
import { checkRustModuleCandidate, type ModuleCandidate, type ModuleSpec } from '../module-join.ts';

function parsed(name: string): Record<string, unknown> {
  const directory = process.env['KEEPER_RUST_FACTS_TEST_EXPORT_DIR']; assert.ok(directory && isAbsolute(directory));
  const bundle = object(JSON.parse(readFileSync(join(directory, `${name}.json`), 'utf8')) as unknown);
  assert.equal(bundle['testOnly'], true); const report = object(bundle['report']);
  const sources = object(bundle['sources']); const snapshots = object(report['snapshots']);
  assert.deepEqual(Object.keys(sources).sort(), Object.keys(snapshots).sort());
  for (const [file, bytes] of Object.entries(sources)) assert.equal(sha256(text(bytes)), snapshots[file]);
  return report;
}
function candidate(report: Record<string, unknown>, wiring = false): ModuleCandidate {
  const files = array(report['sourceFiles']).map(text);
  const modules: ModuleSpec[] = ['fixture-oracle', 'init-fixture'].map((root): ModuleSpec => {
    const selected = files.filter(file => file.startsWith(`${root}/`));
    const profile: RustFmsProfile = {
      sourceProfile: SOURCE_PROFILE, standardDigest: STANDARD.digest, files: selected,
      featureRoots: [root, ...(wiring && root === 'init-fixture' ? ['init-fixture/features/child'] : [])],
      roleRoots: [{ root: `${root}/src`, role: root === 'fixture-oracle' ? 'domain' : 'application' },
        { root: `${root}/src/lib.rs`, role: wiring && root === 'init-fixture' ? 'composition' : 'application' },
        ...(root === 'init-fixture' ? [{ root: 'init-fixture/src/private.rs', role: 'adapters' as const }] : []),
        ...(wiring && root === 'init-fixture' ? [{ root: 'init-fixture/features/child', role: 'composition' as const }] : [])],
      surfaces: { public: [`${root}/src/lib.rs`],
        ...(wiring && root === 'init-fixture' ? { compositionSurface: ['init-fixture/features/child/wiring.rs'] } : {}) },
    };
    return { id: root, manifest: `${root}/Cargo.toml`, files: selected, mode: 'kernel', profile };
  });
  return { modules, boundaries: [{ id: 'public-make', fromOwner: 'init-fixture', from: 'init-fixture/src/lib.rs',
    toOwner: 'fixture-oracle', to: 'fixture-oracle/src/lib.rs', definition: 'fixture-oracle/src/shared.rs',
    via: [{ path: 'fixture-oracle/src/lib.rs', symbol: 'make', kind: 'reexport' }], reexport: false, externalPackage: null,
    forms: [{ kind: 'reference', mode: 'runtime', reference: 'oracle_fixture::make' },
      { kind: 'use', mode: 'runtime', reference: 'oracle_fixture::make' }, { kind: 'reference', mode: 'runtime', reference: 'selected' }] }] };
}

test('parsed public boundary joins real modules with complete raw index and context accounting', () => {
  const report = parsed('public'); const result = checkRustModuleCandidate(report, candidate(report));
  assert.ok(result.status === 'checked', JSON.stringify(result)); assert.equal(result.moduleChecksOk, true);
  assert.equal(result.repositoryAdmission, false); assert.equal(result.productionAdmission, false);
  assert.equal(result.profileStatus, 'candidate-not-adopted'); assert.equal(result.historicalIdentity.status, 'not-applicable');
  assert.deepEqual(result.dispositions.map(row => row.index), array(report['edges']).map((_, index) => index));
  assert.deepEqual(result.source.rawEdges, report['edges']); assert.deepEqual(result.source.modules, report['modules']);
  assert.deepEqual(result.source.externalReferences, report['externalReferences']); assert.deepEqual(result.source.snapshots, report['snapshots']);
  assert.equal(Object.keys(result.contextOwners).length, Object.keys(object(report['contexts'])).length);
  assert.equal(result.kernel.length, 2); assert.ok(result.kernel.every(module => module.production.ok && module.tests.ok));
  assert.ok(result.dispositions.some(row => row.route === 'cross-owner'));
  assert.ok(result.dispositions.some(row => row.route === 'production-link' && row.productionEdge !== undefined));
});
test('parsed private and changed-alias edges refuse instead of disappearing outside a kernel module', () => {
  for (const name of ['deep', 'inline-foreign', 'production-with-inline', 'changed-test-alias']) {
    const report = parsed(name); const result = checkRustModuleCandidate(report, candidate(report));
    assert.equal(result.status, 'refused', name); if (result.status === 'refused') assert.match(result.detail, /unreviewed or ambiguous module boundary/u);
  }
});
test('literal caller, direction, symbol, mode and surface permissions are required', () => {
  const report = parsed('public'); const profile = candidate(report); const original = profile.boundaries[0]; assert.ok(original);
  for (const rule of [
    { ...original, from: 'fixture-oracle/src/lib.rs' },
    { ...original, fromOwner: 'fixture-oracle', toOwner: 'init-fixture' },
    { ...original, forms: [{ kind: 'reference' as const, mode: 'runtime' as const, reference: 'different' }] },
    { ...original, forms: original.forms.map(form => ({ ...form, mode: 'type-only' as const })) },
    { ...original, via: [] }, { ...original, reexport: true },
  ]) assert.equal(checkRustModuleCandidate(report, { ...profile, boundaries: [rule] }).status, 'refused');
  assert.equal(checkRustModuleCandidate(report, { ...profile, boundaries: [original, { ...original, id: 'ambiguous' }] }).status, 'refused');
});
test('a second real caller in the same owner cannot borrow the first callers public boundary', () => {
  const report = parsed('inline-own'); const profile = candidate(report); const edges = array(report['edges']);
  const index = edges.findIndex(value => { const edge = object(value);
    return edge['from'] === 'init-fixture/src/lib.rs' && edge['to'] === 'fixture-oracle/src/lib.rs' && edge['contextKind'] === 'production'; });
  assert.ok(index >= 0);
  // Negative mutation of a real parsed edge into another observed, active logical module in the same Cargo target.
  const changed = { ...report, edges: edges.map((value, at) => at === index
    ? { ...object(value), from: 'init-fixture/src/private.rs', logicalPath: 'private' } : value) };
  assert.doesNotThrow(() => validateRustSourceFacts(changed), 'the refusal must be the caller boundary, not malformed source context');
  const result = checkRustModuleCandidate(changed, profile); assert.equal(result.status, 'refused');
  if (result.status === 'refused') assert.match(result.detail, /unreviewed or ambiguous module boundary/u);
});
test('exact ownership rejects omission, overlap and a wrong Cargo manifest even when paths still exist', () => {
  const report = parsed('public'); const profile = candidate(report); const first = profile.modules[0]; assert.ok(first);
  for (const modules of [
    profile.modules.slice(1), [...profile.modules, { ...first, id: 'duplicate-owner' }],
    profile.modules.map(module => ({ ...module, manifest: 'init-fixture/Cargo.toml' })),
  ]) assert.equal(checkRustModuleCandidate(report, { ...profile, modules }).status, 'refused');
});
test('both original kernel phases remain required after module joining', () => {
  for (const [name, wiring, productionOk, testOk] of [
    ['inline-own', false, true, true], ['wired-inline', true, true, true],
    ['unwired-inline', true, false, false], ['illegal-test-wiring', true, true, false],
  ] as const) {
    const report = parsed(name); const result = checkRustModuleCandidate(report, candidate(report, wiring));
    assert.ok(result.status === 'checked', JSON.stringify(result));
    const native = result.kernel.find(module => module.owner === 'init-fixture'); assert.ok(native);
    assert.equal(native.production.ok, productionOk); assert.equal(native.tests.ok, testOk);
    assert.equal(result.moduleChecksOk, productionOk && testOk);
    if (!productionOk) assert.ok(native.production.diagnostics.some(item => item.code === 'assembly-missing'));
    if (!testOk) assert.ok(native.tests.diagnostics.some(item => item.code === 'deep-import'));
    assert.ok(result.source.coverage.testProductionLinks.length > 0);
    if (name === 'inline-own') assert.ok(result.source.coverage.inactiveModules.length > 0);
  }
});
test('pure historical routing cannot manufacture the concrete 33-file identity proof', () => {
  const report = parsed('public'); const profile = candidate(report);
  const result = checkRustModuleCandidate(report, { ...profile, modules: profile.modules.map(module => module.id === 'fixture-oracle'
    ? { id: module.id, manifest: module.manifest, files: module.files, mode: 'historical-compatibility' as const } : module) });
  assert.ok(result.status === 'checked', JSON.stringify(result));
  assert.equal(result.historicalIdentity.status, 'pending-concrete-proof'); assert.equal('candidateOk' in result, false);
  assert.ok(result.dispositions.some(row => row.route === 'historical-compatibility'));
});
test('retained module and external records require closed fields and a positive safe integer line', () => {
  const report = parsed('public'); const profile = candidate(report); const edge = object(array(report['edges'])[0]);
  // Deliberately malformed negative records only; positive graph facts above all came from real Rust parsing.
  const external = { from: edge['from'], context: edge['context'], contextKind: edge['contextKind'], logicalPath: edge['logicalPath'],
    package: 'std', reference: 'std::invalid', line: 0 };
  for (const invalid of [external, { ...external, line: Number.MAX_SAFE_INTEGER + 1 }, { ...external, line: 1, invented: true }]) {
    assert.equal(checkRustModuleCandidate({ ...report, externalReferences: [invalid] }, profile).status, 'refused');
  }
  assert.equal(checkRustModuleCandidate({ ...report, modules: array(report['modules']).map(value => ({ ...object(value), invented: true })) }, profile).status, 'refused');
});
