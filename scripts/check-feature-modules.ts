import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { observeSourceGraph } from "@agent-teams/engineering-foundation/source-graph";
import { checkFeatureModule, STANDARD, type LayerRole, type RoleRoot } from "@agent-teams/feature-module-standard";
import { checkKeeperModuleCandidate } from "keeper-rust-source-facts-development/keeper-module-candidate";
import { KEEPER_MODULE_CANDIDATE } from "keeper-rust-source-facts-development/keeper-module-profile";
import { configurationHashes, digest, externalEvidence, input, inside, json, object, objects, root, sourcePaths, strings, text } from "./bootstrap-inputs.ts";
import { checkSourceCensus } from "./check-source-census.ts";
import { checkSourceTopology } from "./check-source-topology.ts";

function layers(module: Record<string, unknown>): RoleRoot[] {
  return objects(module["features"]).flatMap(feature => objects(feature["layers"]).map(layer => {
    const role = text(layer["role"]);
    assert.ok(["domain", "application", "contracts", "adapters", "composition", "testing"].includes(role));
    return { root: text(layer["root"]), role: role as LayerRole };
  }));
}
function profileModules(sourceRoot: string) {
  const profile = json("architecture/feature-module-profile.json", sourceRoot);
  const standard = object(profile["standard"]);
  assert.deepEqual({ id: standard["id"], version: standard["version"], digest: standard["digest"] }, STANDARD);
  assert.equal(profile["status"], "adopted");
  assert.deepEqual(profile["applicationRoots"], []);
  assert.deepEqual(profile["excludedRoots"], []);
  const modules = objects(profile["modules"]);
  assert.deepEqual(modules.map(module => module["id"]).sort(),
    ["guardian-negotiation", "native-client-sdk", "native-contract-sdk", "native-custody"]);
  for (const module of modules) {
    assert.equal(module["role"], text(module["id"]).endsWith("-sdk") ? "sdk" : "testing");
    for (const field of ["moduleComposition", "useEdges", "republications", "ownershipExceptions"]) {
      assert.deepEqual(module[field], [], "the selected profile does not interpret additional " + field + " declarations");
    }
  }
  return { profile, modules };
}
export async function checkTypedModules(sourceRoot = root) {
  const { modules } = profileModules(sourceRoot);
  const typed = modules.filter(module => text(module["id"]).endsWith("-sdk"));
  const graph = await observeSourceGraph({ consumerRoot: sourceRoot, roots: typed.map(module => text(module["sourceRoot"])) });
  assert.deepEqual(graph.parseFailures, []);
  assert.deepEqual(graph.unresolved, []);
  assert.deepEqual(graph.unresolvedRuntimeReferences, []);
  const allFiles = (await sourcePaths(sourceRoot)).filter(file => typed.some(module => inside(file, text(module["sourceRoot"]))));
  assert.deepEqual([...graph.files].sort(), allFiles.sort(), "TypeScript source graph lost an SDK source");
  return typed.map(module => {
    const sourceRoot = text(module["sourceRoot"]);
    const files = allFiles.filter(file => inside(file, sourceRoot));
    const surfaces = object(module["surfaces"]);
    const imports = graph.edges.filter(edge => files.includes(edge.from));
    for (const edge of imports.filter(edge => !files.includes(edge.to))) {
      const destination = typed.find(peer => inside(edge.to, text(peer["sourceRoot"])));
      assert.ok(destination && strings(object(destination["surfaces"])["public"]).includes(edge.to), "SDK dependency bypasses its actual public surface");
    }
    const result = checkFeatureModule({ featuresRoots: [text(module["featuresRoot"])],
      featureRoots: objects(module["features"]).map(feature => text(feature["root"])),
      roleRoots: layers(module), files, testFiles: [], moduleComposition: strings(module["moduleComposition"]),
      surfaces: { public: strings(surfaces["public"] ?? []) }, useEdges: [],
      imports: imports.filter(edge => files.includes(edge.to)).map(edge => ({ from: edge.from, to: edge.to, mode: edge.mode, line: edge.line,
        reexport: edge.kind === "export" || edge.kind === "export-type" })) });
    assert.equal(result.ok, true, JSON.stringify(result.diagnostics));
    return { id: text(module["id"]), files: files.length, ok: result.ok };
  });
}
export function checkNativeProfile(sourceRoot = root): void {
  const { profile, modules } = profileModules(sourceRoot);
  for (const selected of KEEPER_MODULE_CANDIDATE.modules) {
    if (selected.mode !== "kernel") continue;
    const declared = modules.find(module => module["id"] === selected.id);
    assert.ok(declared);
    assert.equal(declared["root"], dirname(selected.manifest));
    assert.equal(declared["sourceRoot"], dirname(selected.manifest) + "/src");
    assert.equal(Object.hasOwn(declared, "featuresRoot"), false, "the finite native profile declares literal feature roots without an invented container");
    assert.deepEqual(layers(declared), selected.profile.roleRoots?.filter(layer => layer.role !== "testing"));
    assert.deepEqual(objects(declared["features"]).map(feature => text(feature["root"])), selected.profile.featureRoots);
    assert.deepEqual(declared["surfaces"], selected.profile.surfaces ?? {});
  }
  const deviations = objects(profile["deviations"]);
  assert.equal(deviations.length, 1);
  const deviation = deviations[0]; assert.ok(deviation);
  const scope = object(deviation["scope"]);
  assert.equal(scope["manifest"], "provenance/oracle-source.json");
  assert.equal(scope["manifestSha256"], digest(input("provenance/oracle-source.json", sourceRoot)));
  assert.deepEqual(scope["packages"], KEEPER_MODULE_CANDIDATE.modules.filter(module => module.mode === "historical-compatibility").map(module => module.id));
  for (const field of ["rationale", "owner", "reviewTrigger"]) assert.ok(text(deviation[field]).length > 0);
}
export async function checkFeatureModules(): Promise<void> {
  await checkSourceCensus(); checkSourceTopology(); checkNativeProfile();
  const typed = await checkTypedModules();
  const evidence = externalEvidence();
  const raw: unknown = JSON.parse(readFileSync(join(evidence, "native-complete.json"), "utf8"));
  const native = object(raw);
  assert.equal(native["status"], "closed-test-native-checks-passed");
  assert.equal(native["repositoryAdmission"], false); assert.equal(native["productionAdmission"], false);
  const current = Object.fromEntries((await sourcePaths()).map(file => [file, digest(input(file))]));
  assert.deepEqual(native["sources"], current, "native gate receipts belong to changed source");
  assert.deepEqual(native["configuration"], configurationHashes(), "native gate receipts belong to changed source configuration");
  const result = checkKeeperModuleCandidate({ root, observed: join(evidence, "observed") });
  assert.equal(result.candidateOk, true);
  process.stdout.write(JSON.stringify({ status: "source-adoption-configured_TEST", typed,
    nativeKernel: result.candidateOk, historicalCompatibility: "exact-provenance-and-boundaries-checked",
    repositoryAdmission: false, productionAdmission: false }) + "\n");
}
if (process.argv[1] === fileURLToPath(import.meta.url)) await checkFeatureModules();

