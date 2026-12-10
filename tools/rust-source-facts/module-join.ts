import assert from 'node:assert/strict';
import { STANDARD } from '@agent-teams/feature-module-standard';
import { checkMappedRustModule, exactFields, object, path, projectRustImports, text,
  validateRustSourceFacts, type RustEdge, type RustFmsProfile, type RustSurface } from './fms.ts';

type Owner = Readonly<{ id: string; manifest: string; files: readonly string[] }>;
export type ModuleSpec = Owner & (Readonly<{ mode: 'kernel'; profile: RustFmsProfile }> |
  Readonly<{ mode: 'historical-compatibility' }>);
export type BoundaryRule = Readonly<{
  id: string; fromOwner: string; from: string; toOwner: string;
  to: string; definition: string | null; via: readonly RustSurface[]; reexport: boolean; externalPackage: string | null;
  forms: readonly Readonly<{ kind: 'use' | 'reference'; mode: 'runtime' | 'type-only'; reference: string }>[];
}>;
export type ModuleCandidate = Readonly<{ modules: readonly ModuleSpec[]; boundaries: readonly BoundaryRule[] }>;
export type EdgeDisposition = Readonly<{
  index: number; context: string; fromOwner: string; toOwner: string;
  phase: 'production' | 'additional-test' | 'topology' | 'production-link';
  route: 'module-kernel' | 'cross-owner' | 'historical-compatibility' | 'topology' | 'production-link';
  productionEdge?: number; rule?: string;
}>;
const LIMITS = { profileStatus: 'candidate-not-adopted', repositoryAdmission: false, productionAdmission: false } as const;

export function checkRustModuleCandidate(observed: unknown, candidate: ModuleCandidate) {
  try {
    const facts = validateRustSourceFacts(observed);
    exactFields(object(candidate), ['modules', 'boundaries']);
    assert.ok(candidate.modules.length > 0 && candidate.modules.some(module => module.mode === 'kernel'));
    const owners = new Map<string, ModuleSpec>(); const files = new Map<string, ModuleSpec>();
    for (const module of candidate.modules) {
      exactFields(object(module), module.mode === 'kernel' ? ['id', 'manifest', 'files', 'mode', 'profile'] : ['id', 'manifest', 'files', 'mode']);
      text(module.id); path(module.manifest); assert.ok(module.manifest.endsWith('/Cargo.toml'));
      assert.ok(module.mode === 'kernel' || module.mode === 'historical-compatibility');
      assert.ok(!owners.has(module.id) && module.files.length > 0, 'duplicate or empty module owner');
      owners.set(module.id, module);
      for (const file of module.files) { path(file); assert.ok(!files.has(file), 'overlapping module ownership'); files.set(file, module); }
    }
    assert.deepEqual([...files.keys()].sort(), [...facts.files].sort(), 'exact module/source census required');
    const ownerOf = (file: string): ModuleSpec => {
      const owner = files.get(file); assert.ok(owner, `unowned source: ${file}`); return owner;
    };
    const contextOwners = Object.fromEntries(Object.entries(facts.coverage.contexts).map(([id, context]) => {
      const owner = ownerOf(context.source); assert.equal(owner.manifest, context.package, 'context package/owner mismatch');
      return [id, owner.id] as const;
    }));
    for (const module of facts.modules) assert.equal(ownerOf(module.path).id, contextOwners[module.context],
      'module inclusion crosses its exact Cargo target owner');
    for (const external of facts.externalReferences) assert.equal(ownerOf(external.from).id, contextOwners[external.context]);
    const ruleIds = new Set<string>();
    for (const rule of candidate.boundaries) {
      exactFields(object(rule), ['id', 'fromOwner', 'from', 'toOwner', 'to', 'definition', 'via', 'reexport', 'externalPackage', 'forms']);
      text(rule.id); assert.ok(!ruleIds.has(rule.id), 'duplicate boundary rule'); ruleIds.add(rule.id);
      assert.ok(owners.has(rule.fromOwner) && owners.has(rule.toOwner) && rule.fromOwner !== rule.toOwner);
      assert.equal(ownerOf(rule.from).id, rule.fromOwner);
      assert.equal(ownerOf(rule.to).id, rule.toOwner);
      if (rule.definition !== null) assert.equal(ownerOf(rule.definition).id, rule.toOwner);
      for (const surface of rule.via) {
        exactFields(object(surface), ['path', 'symbol', 'kind']); text(surface.symbol);
        assert.ok(surface.kind === 'reexport' || surface.kind === 'type-alias'); assert.equal(ownerOf(surface.path).id, rule.toOwner);
      }
      assert.ok(typeof rule.reexport === 'boolean'); if (rule.externalPackage !== null) text(rule.externalPackage);
      assert.ok(rule.forms.length > 0 && new Set(rule.forms.map(form => JSON.stringify(form))).size === rule.forms.length);
      for (const form of rule.forms) {
        exactFields(object(form), ['kind', 'mode', 'reference']); text(form.reference);
        assert.ok(form.kind === 'use' || form.kind === 'reference'); assert.ok(form.mode === 'runtime' || form.mode === 'type-only');
      }
    }
    const production = new Set(facts.coverage.productionEdges); const additions = new Set(facts.coverage.additionalTestEdges);
    const links = new Map(facts.coverage.testProductionLinks.map(link => [link.testEdge, link.productionEdge]));
    const dispositions: EdgeDisposition[] = facts.rawEdges.map((edge, index): EdgeDisposition => {
      const from = ownerOf(edge.from); const to = ownerOf(edge.to);
      assert.equal(from.id, contextOwners[edge.context], 'edge source differs from its target owner');
      for (const file of [...(edge.definition === null ? [] : [edge.definition]), ...edge.via.map(surface => surface.path)]) {
        assert.equal(ownerOf(file).id, to.id, 'unsupported cross-owner surface/definition chain');
      }
      const base = { index, context: edge.context, fromOwner: from.id, toOwner: to.id };
      if (edge.kind === 'module-declaration') {
        assert.equal(from.id, to.id, 'module topology cannot cross owners');
        return { ...base, phase: 'topology', route: 'topology' };
      }
      const linked = links.get(index);
      if (linked !== undefined) return { ...base, phase: 'production-link', route: 'production-link', productionEdge: linked };
      assert.ok(production.has(index) !== additions.has(index), 'source edge needs exactly one original phase');
      const phase = production.has(index) ? 'production' : 'additional-test';
      if (from.id === to.id) return { ...base, phase, route: from.mode === 'kernel' ? 'module-kernel' : 'historical-compatibility' };
      const matched = candidate.boundaries.filter(rule => rule.fromOwner === from.id && rule.toOwner === to.id
        && rule.from === edge.from && rule.to === edge.to && rule.definition === edge.definition
        && rule.reexport === edge.reexport && rule.externalPackage === edge.externalPackage
        && JSON.stringify(rule.via) === JSON.stringify(edge.via)
        && rule.forms.some(form => form.kind === edge.kind && form.mode === edge.mode && form.reference === edge.reference));
      assert.equal(matched.length, 1, `unreviewed or ambiguous module boundary at edge ${index}: ${edge.reference}`);
      const selected = matched[0]; assert.ok(selected);
      return { ...base, phase, route: 'cross-owner', rule: selected.id };
    });
    assert.equal(dispositions.length, facts.edges);
    for (const row of dispositions.filter(row => row.route === 'production-link')) {
      assert.ok(row.productionEdge !== undefined); const original = dispositions[row.productionEdge];
      assert.ok(original?.phase === 'production' && original.fromOwner === row.fromOwner && original.toOwner === row.toOwner,
        'test link must retain its checked production disposition');
    }
    const kernel = candidate.modules.filter(module => module.mode === 'kernel').map(module => {
      assert.ok(module.mode === 'kernel');
      const selected = (phase: 'production' | 'additional-test'): readonly RustEdge[] => dispositions
        .filter(row => row.route === 'module-kernel' && row.fromOwner === module.id && row.phase === phase)
        .map(row => { const edge = facts.rawEdges[row.index]; assert.ok(edge); return edge; });
      const reports = checkMappedRustModule({ files: module.files,
        productionFiles: facts.coverage.productionFiles.filter(file => ownerOf(file).id === module.id),
        production: projectRustImports(selected('production')), tests: projectRustImports(selected('additional-test')) }, module.profile);
      return { owner: module.id, ...reports };
    });
    return { ...LIMITS, status: 'checked' as const, standard: STANDARD,
      moduleChecksOk: kernel.every(result => result.ok), kernel, dispositions, contextOwners,
      ownership: Object.fromEntries([...files].map(([file, owner]) => [file, owner.id])),
      historicalIdentity: { status: candidate.modules.some(module => module.mode === 'historical-compatibility')
        ? 'pending-concrete-proof' as const : 'not-applicable' as const },
      source: facts };
  } catch (error) {
    return { ...LIMITS, status: 'refused' as const, moduleChecksOk: false,
      detail: error instanceof Error ? error.message : 'invalid module candidate' };
  }
}
export type ModuleCandidateResult = ReturnType<typeof checkRustModuleCandidate>;
