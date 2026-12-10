import assert from 'node:assert/strict';
import { checkFeatureModule, STANDARD, type FeatureModuleInput, type FeatureModuleReport, type ImportRecord } from '@agent-teams/feature-module-standard';

export const SOURCE_PROFILE = 'linux-x86_64-debug-all-targets-v1';
const HASH = /^[a-f0-9]{64}$/u;

/** An explicit consumer mapping. This tool ships no accepted Keeper mapping. */
export type RustFmsProfile = Readonly<Omit<FeatureModuleInput, 'imports' | 'fileGroups'> & {
  sourceProfile: typeof SOURCE_PROFILE;
  standardDigest: typeof STANDARD.digest;
}>;
export type ArchitectureResult = Readonly<{
  status: 'refused'; reason: 'incomplete-source' | 'invalid-source' | 'missing-owned-rust-fms-profile';
  detail: string; repositoryAdmission: false; coverage?: ContextCoverage;
}> | Readonly<{
  status: 'checked'; repositoryAdmission: false; standard: typeof STANDARD;
  sourceFiles: number; observedEdges: number; projectedImports: number; coverage: ContextCoverage;
  ok: boolean; production: FeatureModuleReport; tests: FeatureModuleReport;
}>;
export type ContextKind = 'production' | 'test';
export type Context = Readonly<{
  package: string; target: string; targetKind: 'lib' | 'bin' | 'test'; source: string; kind: ContextKind;
}>;
export type ContextCoverage = Readonly<{
  contexts: Readonly<Record<string, Context>>;
  productionFiles: readonly string[]; testFiles: readonly string[]; inactiveFiles: readonly string[];
  inactiveModules: readonly number[]; moduleDeclarations: readonly number[];
  productionEdges: readonly number[]; additionalTestEdges: readonly number[];
  testProductionLinks: readonly Readonly<{ testEdge: number; productionEdge: number }>[];
}>;
type ParsedEdge = Readonly<{
  index: number; context: string; kind: string; semantic: string; imported: ImportRecord;
}>;
export type RustSurface = Readonly<{ path: string; symbol: string; kind: 'reexport' | 'type-alias' }>;
export type RustEdge = Readonly<{
  from: string; to: string; line: number; kind: 'module-declaration' | 'use' | 'reference';
  mode: 'runtime' | 'type-only'; context: string; contextKind: ContextKind; logicalPath: string;
  reexport: boolean; reference: string; definition: string | null; externalPackage: string | null;
  via: readonly RustSurface[];
}>;
export type RustModule = Readonly<{
  context: string; contextKind: ContextKind; logicalPath: string; path: string; active: boolean; inline: boolean;
}>;
export type RustExternal = Readonly<{
  from: string; line: number; package: string; reference: string; context: string;
  contextKind: ContextKind; logicalPath: string;
}>;
export type ValidatedRustSourceFacts = Readonly<{
  files: readonly string[]; production: readonly ImportRecord[]; tests: readonly ImportRecord[];
  edges: number; coverage: ContextCoverage; rawEdges: readonly RustEdge[]; modules: readonly RustModule[];
  externalReferences: readonly RustExternal[]; snapshots: Readonly<Record<string, string>>;
  compiler: string; assets: readonly string[]; macroForms: readonly string[];
}>;
export type RustModuleView = Pick<ValidatedRustSourceFacts, 'files' | 'production' | 'tests'> &
  Readonly<{ productionFiles: readonly string[] }>;

export function object(value: unknown): Record<string, unknown> {
  assert.ok(value !== null && typeof value === 'object' && !Array.isArray(value), 'object required');
  return Object.fromEntries(Object.entries(value));
}
export function text(value: unknown): string {
  assert.ok(typeof value === 'string' && value.length > 0, 'nonempty string required');
  return value;
}
export function array(value: unknown): readonly unknown[] {
  assert.ok(Array.isArray(value), 'array required');
  return value;
}
export function path(value: unknown): string {
  const result = text(value);
  assert.ok(!result.startsWith('/') && !result.includes('\\') && !result.includes('\0')
    && result.split('/').every(part => part !== '' && part !== '.' && part !== '..'), 'portable source path required');
  return result;
}
function logical(value: unknown): string {
  assert.equal(typeof value, 'string', 'logical module path required');
  assert.ok(value === '' || (typeof value === 'string' && value.split('::').every(part => part.length > 0)));
  return String(value);
}
function kind(value: unknown): ContextKind {
  assert.ok(value === 'production' || value === 'test', 'typed Cargo context kind required');
  return value;
}
function peerKey(context: Context): string {
  return JSON.stringify([context.package, context.target, context.targetKind, context.source]);
}
export function exactFields(value: Record<string, unknown>, fields: readonly string[]): void {
  assert.deepEqual(Object.keys(value).sort(), [...fields].sort(), 'unknown or missing closed fact fields');
}
function imports(edges: readonly Readonly<{ imported: ImportRecord }>[]): readonly ImportRecord[] {
  return [...new Map(edges.map(edge => [JSON.stringify(edge.imported), edge.imported])).values()];
}
export function projectRustImports(edges: readonly RustEdge[]): readonly ImportRecord[] {
  return imports(edges.map(edge => ({
    imported: { from: edge.from, to: edge.to, mode: edge.mode, line: edge.line, reexport: edge.reexport } })));
}

export function validateRustSourceFacts(value: unknown): ValidatedRustSourceFacts {
  const report = object(value);
  exactFields(report, ['schema', 'sourceProfile', 'scope', 'compiler', 'parser', 'complete', 'repositoryAdmission',
    'snapshots', 'sourceFiles', 'contexts', 'modules', 'edges', 'externalReferences', 'assets', 'macroForms', 'diagnostics']);
  assert.equal(report['schema'], 'keeper-rust-source-facts-v2');
  assert.equal(report['sourceProfile'], SOURCE_PROFILE);
  assert.equal(report['scope'], 'two-existing-native-roots-only');
  assert.equal(report['parser'], 'syn@3.0.3');
  assert.equal(report['repositoryAdmission'], false);
  assert.equal(report['complete'], true, 'complete closed source observation required');
  assert.equal(array(report['diagnostics']).length, 0);
  const files = array(report['sourceFiles']).map(path);
  const owned = new Set(files);
  assert.ok(files.length > 0 && files.length <= 512 && owned.size === files.length, 'nonempty exact source census required');
  const snapshots = Object.fromEntries(Object.entries(object(report['snapshots'])).map(([file, value]) => {
    const digest = text(value); assert.match(digest, HASH); return [path(file), digest] as const;
  }));
  for (const file of files) assert.match(text(snapshots[file]), HASH, 'each source needs an original digest');
  const assets = array(report['assets']).map(path); const macroForms = array(report['macroForms']).map(text);
  assert.equal(new Set(assets).size, assets.length); assert.equal(new Set(macroForms).size, macroForms.length);
  for (const asset of assets) assert.match(text(snapshots[asset]), HASH, 'asset requires its original digest');
  const contexts: Record<string, Context> = {};
  const peers = new Map<string, Partial<Record<ContextKind, string>>>();
  for (const [id, value] of Object.entries(object(report['contexts']))) {
    text(id); const context = object(value);
    exactFields(context, ['package', 'target', 'targetKind', 'source', 'kind']);
    const packagePath = path(context['package']); const source = path(context['source']);
    assert.match(text(snapshots[packagePath]), HASH, 'context manifest needs an original digest');
    assert.ok(owned.has(source), 'context target is outside the source census');
    const targetKind = context['targetKind'];
    assert.ok(targetKind === 'lib' || targetKind === 'bin' || targetKind === 'test');
    const selected: Context = { package: packagePath, target: text(context['target']), targetKind,
      source, kind: kind(context['kind']) };
    const key = peerKey(selected); const pair = peers.get(key) ?? {};
    assert.equal(pair[selected.kind], undefined, 'duplicate typed Cargo target context');
    pair[selected.kind] = id; peers.set(key, pair); contexts[id] = selected;
  }
  assert.ok(Object.keys(contexts).length > 0, 'Cargo contexts are required');
  for (const context of Object.values(contexts)) {
    const pair = peers.get(peerKey(context)); assert.ok(pair);
    assert.ok(pair.test, 'every selected target needs its test context');
    assert.equal(Boolean(pair.production), context.targetKind !== 'test', 'invalid or missing production peer');
  }
  const activeModules = new Set<string>(); const seen = new Set<string>();
  const roots = new Set<string>(); const productionFiles = new Set<string>(); const testFiles = new Set<string>();
  const inactiveModules: number[] = [];
  const modules: RustModule[] = array(report['modules']).map((value, index) => {
    const module = object(value);
    exactFields(module, ['context', 'contextKind', 'logicalPath', 'path', 'active', 'inline']);
    const source = path(module['path']); const id = text(module['context']); const context = contexts[id];
    assert.ok(owned.has(source) && context, 'module has no declared source/context');
    assert.equal(kind(module['contextKind']), context.kind);
    const active = module['active']; const inline = module['inline'];
    assert.ok(typeof active === 'boolean' && typeof inline === 'boolean');
    const origin = logical(module['logicalPath']); seen.add(source);
    if (source === context.source && origin === '' && module['inline'] === false) roots.add(id);
    if (module['active'] === true) {
      activeModules.add(JSON.stringify([source, id, origin]));
      (context.kind === 'production' ? productionFiles : testFiles).add(source);
    } else inactiveModules.push(index);
    return { context: id, contextKind: context.kind, logicalPath: origin, path: source, active, inline };
  });
  assert.equal(seen.size, owned.size, 'every source needs an active or explicitly inactive module observation');
  assert.equal(roots.size, Object.keys(contexts).length, 'each context needs its observed target root');
  const activeOrigin = (value: Record<string, unknown>): string => {
    const from = path(value['from']); const id = text(value['context']); const context = contexts[id];
    assert.ok(context, 'undeclared Cargo context'); assert.equal(kind(value['contextKind']), context.kind);
    assert.ok(activeModules.has(JSON.stringify([from, id, logical(value['logicalPath'])])), 'reference has no active logical source context');
    return id;
  };
  const externalReferences: RustExternal[] = array(report['externalReferences']).map(value => {
    const reference = object(value);
    exactFields(reference, ['from', 'line', 'package', 'reference', 'context', 'contextKind', 'logicalPath']);
    const context = activeOrigin(reference); const line = reference['line'];
    assert.ok(typeof line === 'number' && Number.isSafeInteger(line) && line > 0);
    return { from: path(reference['from']), line, package: text(reference['package']), reference: text(reference['reference']),
      context, contextKind: kind(reference['contextKind']), logicalPath: logical(reference['logicalPath']) };
  });
  const edges = array(report['edges']);
  const parsed: ParsedEdge[] = []; const moduleDeclarations: number[] = []; const rawEdges: RustEdge[] = [];
  edges.forEach((value, index) => {
    const edge = object(value);
    exactFields(edge, ['from', 'to', 'line', 'kind', 'mode', 'context', 'contextKind', 'logicalPath',
      'reexport', 'reference', 'definition', 'externalPackage', 'via']);
    const from = path(edge['from']); const to = path(edge['to']);
    assert.ok(owned.has(from) && owned.has(to), 'owned edge leaves the observed census');
    const context = activeOrigin(edge);
    assert.ok(edge['mode'] === 'runtime' || edge['mode'] === 'type-only');
    assert.ok(typeof edge['line'] === 'number' && Number.isSafeInteger(edge['line']) && edge['line'] > 0);
    const reexport = edge['reexport']; assert.ok(typeof reexport === 'boolean');
    const definition = edge['definition'] === null ? null : path(edge['definition']);
    assert.ok(definition === null || owned.has(definition), 'definition is outside the source census');
    const externalPackage = edge['externalPackage'] === null ? null : text(edge['externalPackage']);
    const via: RustSurface[] = array(edge['via']).map(value => {
      const surface = object(value); const file = path(surface['path']);
      exactFields(surface, ['path', 'symbol', 'kind']); assert.ok(owned.has(file));
      assert.ok(surface['kind'] === 'reexport' || surface['kind'] === 'type-alias');
      return { path: file, symbol: text(surface['symbol']), kind: surface['kind'] };
    });
    assert.equal(to, via[0]?.path ?? definition, 'import boundary differs from its observed public/alias surface');
    const reference = text(edge['reference']);
    assert.ok(edge['kind'] === 'module-declaration' || edge['kind'] === 'use' || edge['kind'] === 'reference');
    rawEdges.push({ from, to, line: edge['line'], kind: edge['kind'], mode: edge['mode'], context,
      contextKind: kind(edge['contextKind']), logicalPath: logical(edge['logicalPath']), reexport,
      reference, definition, externalPackage, via });
    // Declaring a source module is topology; it is not a Rust value/type use.
    if (edge['kind'] === 'module-declaration') { moduleDeclarations.push(index); return; }
    const imported: ImportRecord = { from, to, mode: edge['mode'], line: edge['line'], reexport: edge['reexport'] === true };
    const semantic = JSON.stringify([from, to, edge['line'], logical(edge['logicalPath']), edge['kind'], edge['mode'],
      edge['reexport'], reference, definition, edge['externalPackage'], via]);
    parsed.push({ index, context, kind: edge['kind'], semantic, imported });
  });
  assert.ok(parsed.length > 0, 'an empty imported graph cannot qualify this adapter');
  const production = parsed.filter(edge => contexts[edge.context]?.kind === 'production');
  const productionByIdentity = new Map(production.map(edge => [JSON.stringify([edge.context, edge.semantic]), edge]));
  assert.equal(productionByIdentity.size, production.length, 'duplicate production source edge');
  const additions: ParsedEdge[] = []; const testProductionLinks: { testEdge: number; productionEdge: number }[] = [];
  for (const edge of parsed.filter(edge => contexts[edge.context]?.kind === 'test')) {
    const context = contexts[edge.context]; assert.ok(context);
    const peer = peers.get(peerKey(context))?.production;
    const covered = peer === undefined ? undefined : productionByIdentity.get(JSON.stringify([peer, edge.semantic]));
    if (covered) testProductionLinks.push({ testEdge: edge.index, productionEdge: covered.index });
    else additions.push(edge);
  }
  assert.equal(moduleDeclarations.length + production.length + testProductionLinks.length + additions.length, edges.length);
  return { files, production: imports(production), tests: imports(additions), edges: edges.length,
    rawEdges, modules, externalReferences, snapshots, compiler: text(report['compiler']), assets, macroForms,
    coverage: { contexts, productionFiles: [...productionFiles].sort(), testFiles: [...testFiles].sort(),
      inactiveFiles: files.filter(file => !productionFiles.has(file) && !testFiles.has(file)).sort(), inactiveModules,
      moduleDeclarations, productionEdges: production.map(edge => edge.index), additionalTestEdges: additions.map(edge => edge.index), testProductionLinks } };
}

export function checkMappedRustModule(facts: RustModuleView, profile: RustFmsProfile): Readonly<{
  ok: boolean; production: FeatureModuleReport; tests: FeatureModuleReport;
}> {
  assert.equal(profile.sourceProfile, SOURCE_PROFILE); assert.equal(profile.standardDigest, STANDARD.digest);
  const selected = [...profile.files, ...(profile.testFiles ?? [])];
  assert.equal(new Set(selected).size, selected.length, 'production/test file partition overlaps');
  assert.deepEqual([...selected].sort(), [...facts.files].sort(), 'every observed source requires explicit profile ownership');
  assert.ok(facts.productionFiles.every(file => profile.files.includes(file)), 'active production source cannot be classified only as a test');
  assert.ok(profile.featureRoots.length > 0 && profile.roleRoots.length > 0, 'empty FMS mapping refused');
  for (const edge of [...facts.production, ...facts.tests]) {
    assert.ok(selected.includes(edge.from) && selected.includes(edge.to), 'unowned import cannot reach a module kernel');
  }
  const { sourceProfile: _sourceProfile, standardDigest: _standardDigest, ...mapping } = profile;
  const production = checkFeatureModule({ ...mapping, imports: facts.production });
  // Only this marker is omitted: testEdge grants it no permission and never records production wiring.
  const { compositionSurface: _compositionSurface, ...testSurfaces } = mapping.surfaces ?? {};
  const testFiles = [...new Set([...(mapping.testFiles ?? []), ...facts.tests.map(edge => edge.from)])];
  const tests = checkFeatureModule({ ...mapping, surfaces: testSurfaces,
    files: mapping.files.filter(file => !testFiles.includes(file)), testFiles, imports: facts.tests });
  return { ok: production.ok && tests.ok, production, tests };
}

export function checkRustArchitecture(observed: unknown, profile?: RustFmsProfile): ArchitectureResult {
  try {
    if (object(observed)['complete'] !== true) return {
      status: 'refused', reason: 'incomplete-source', detail: 'Resolve every original source diagnostic first.', repositoryAdmission: false,
    };
    const facts = validateRustSourceFacts(observed);
    if (!profile) return {
      status: 'refused', reason: 'missing-owned-rust-fms-profile',
      detail: 'No accepted consumer-owned feature/role/surface mapping is supplied; source completeness grants no architecture or repository admission.',
      repositoryAdmission: false, coverage: facts.coverage,
    };
    const checked = checkMappedRustModule({ ...facts, productionFiles: facts.coverage.productionFiles }, profile);
    return { status: 'checked', repositoryAdmission: false, standard: STANDARD,
      sourceFiles: facts.files.length, observedEdges: facts.edges, projectedImports: facts.production.length + facts.tests.length,
      coverage: facts.coverage, ...checked };
  } catch (error) {
    return { status: 'refused', reason: 'invalid-source', detail: error instanceof Error ? error.message : 'invalid source facts', repositoryAdmission: false };
  }
}
