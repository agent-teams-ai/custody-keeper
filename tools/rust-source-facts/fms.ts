import assert from 'node:assert/strict';
import { checkFeatureModule, STANDARD, type FeatureModuleInput, type FeatureModuleReport, type ImportRecord } from '@agent-teams/feature-module-standard';

const SOURCE_PROFILE = 'linux-x86_64-debug-all-targets-v1';
const HASH = /^[a-f0-9]{64}$/u;

/** An explicit consumer mapping. This tool ships no accepted Keeper mapping. */
export type RustFmsProfile = Readonly<Omit<FeatureModuleInput, 'imports' | 'fileGroups'> & {
  sourceProfile: typeof SOURCE_PROFILE;
  standardDigest: typeof STANDARD.digest;
}>;
export type ArchitectureResult = Readonly<{
  status: 'refused'; reason: 'incomplete-source' | 'invalid-source' | 'missing-owned-rust-fms-profile';
  detail: string; repositoryAdmission: false;
}> | Readonly<{
  status: 'checked'; repositoryAdmission: false; standard: typeof STANDARD;
  sourceFiles: number; observedEdges: number; projectedImports: number; kernel: FeatureModuleReport;
}>;

function object(value: unknown): Record<string, unknown> {
  assert.ok(value !== null && typeof value === 'object' && !Array.isArray(value), 'object required');
  return Object.fromEntries(Object.entries(value));
}
function text(value: unknown): string {
  assert.ok(typeof value === 'string' && value.length > 0, 'nonempty string required');
  return value;
}
function array(value: unknown): readonly unknown[] {
  assert.ok(Array.isArray(value), 'array required');
  return value;
}
function path(value: unknown): string {
  const result = text(value);
  assert.ok(!result.startsWith('/') && !result.includes('\\') && !result.includes('\0')
    && result.split('/').every(part => part !== '' && part !== '.' && part !== '..'), 'portable source path required');
  return result;
}

function sourceFacts(value: unknown): Readonly<{ files: readonly string[]; imports: readonly ImportRecord[]; edges: number }> {
  const report = object(value);
  assert.equal(report['schema'], 'keeper-rust-source-facts-v1');
  assert.equal(report['sourceProfile'], SOURCE_PROFILE);
  assert.equal(report['scope'], 'two-existing-native-roots-only');
  assert.equal(report['parser'], 'syn@3.0.3');
  assert.equal(report['repositoryAdmission'], false);
  assert.equal(report['complete'], true, 'complete closed source observation required');
  assert.equal(array(report['diagnostics']).length, 0);
  const files = array(report['sourceFiles']).map(path);
  const owned = new Set(files);
  assert.ok(files.length > 0 && files.length <= 512 && owned.size === files.length, 'nonempty exact source census required');
  const snapshots = object(report['snapshots']);
  for (const file of files) assert.match(text(snapshots[file]), HASH, 'each source needs an original digest');
  const contexts = new Set(array(report['modules']).flatMap(value => {
    const module = object(value);
    const source = path(module['path']);
    assert.ok(owned.has(source));
    assert.equal(typeof module['active'], 'boolean');
    return module['active'] === true ? [`${source}\0${text(module['context'])}`] : [];
  }));
  const edges = array(report['edges']);
  const unique = new Map<string, ImportRecord>();
  for (const value of edges) {
    const edge = object(value);
    const from = path(edge['from']); const to = path(edge['to']);
    assert.ok(owned.has(from) && owned.has(to), 'owned edge leaves the observed census');
    assert.ok(contexts.has(`${from}\0${text(edge['context'])}`), 'edge has no active source context');
    assert.ok(edge['mode'] === 'runtime' || edge['mode'] === 'type-only');
    assert.ok(typeof edge['line'] === 'number' && Number.isSafeInteger(edge['line']) && edge['line'] > 0);
    assert.equal(typeof edge['reexport'], 'boolean');
    const definition = edge['definition'] === null ? null : path(edge['definition']);
    assert.ok(definition === null || owned.has(definition), 'definition is outside the source census');
    assert.ok(edge['externalPackage'] === null || typeof edge['externalPackage'] === 'string');
    const via = array(edge['via']).map(value => {
      const surface = object(value); const file = path(surface['path']);
      assert.ok(owned.has(file)); text(surface['symbol']);
      assert.ok(surface['kind'] === 'reexport' || surface['kind'] === 'type-alias');
      return file;
    });
    assert.equal(to, via[0] ?? definition, 'import boundary differs from its observed public/alias surface');
    text(edge['reference']);
    assert.ok(edge['kind'] === 'module-declaration' || edge['kind'] === 'use' || edge['kind'] === 'reference');
    // Declaring a source module is topology; it is not a Rust value/type use.
    if (edge['kind'] === 'module-declaration') continue;
    const imported: ImportRecord = { from, to, mode: edge['mode'], line: edge['line'], reexport: edge['reexport'] === true };
    unique.set(JSON.stringify(imported), imported);
  }
  assert.ok(unique.size > 0, 'an empty imported graph cannot qualify this adapter');
  return { files, imports: [...unique.values()], edges: edges.length };
}

export function checkRustArchitecture(observed: unknown, profile?: RustFmsProfile): ArchitectureResult {
  try {
    if (object(observed)['complete'] !== true) return {
      status: 'refused', reason: 'incomplete-source', detail: 'Resolve every original source diagnostic first.', repositoryAdmission: false,
    };
    const facts = sourceFacts(observed);
    if (!profile) return {
      status: 'refused', reason: 'missing-owned-rust-fms-profile',
      detail: 'No accepted consumer-owned feature/role/surface mapping is supplied; source completeness grants no architecture or repository admission.',
      repositoryAdmission: false,
    };
    assert.equal(profile.sourceProfile, SOURCE_PROFILE);
    assert.equal(profile.standardDigest, STANDARD.digest);
    const selected = [...profile.files, ...(profile.testFiles ?? [])];
    assert.equal(new Set(selected).size, selected.length, 'production/test file partition overlaps');
    assert.deepEqual([...selected].sort(), [...facts.files].sort(), 'every observed source requires explicit profile ownership');
    assert.ok(profile.featureRoots.length > 0 && profile.roleRoots.length > 0, 'empty FMS mapping refused');
    const { sourceProfile: _sourceProfile, standardDigest: _standardDigest, ...mapping } = profile;
    const kernel = checkFeatureModule({ ...mapping, imports: facts.imports });
    return { status: 'checked', repositoryAdmission: false, standard: STANDARD,
      sourceFiles: facts.files.length, observedEdges: facts.edges, projectedImports: facts.imports.length, kernel };
  } catch (error) {
    return { status: 'refused', reason: 'invalid-source', detail: error instanceof Error ? error.message : 'invalid source facts', repositoryAdmission: false };
  }
}
