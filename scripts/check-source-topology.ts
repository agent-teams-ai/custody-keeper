import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { projectQualitySourceTopology } from "@agent-teams/feature-module-standard/quality-topology";
import { digest, input, json, root, strings } from "./bootstrap-inputs.ts";

export function projectSourceTopology(sourceRoot = root): string {
  const profilePath = "architecture/feature-module-profile.json";
  const coveragePath = "architecture/foundation/source-coverage.yaml";
  const censusPath = "architecture/foundation/source-census.json";
  const policyPath = "architecture/foundation/source-dependencies.yaml";
  const profile = json(profilePath, sourceRoot);
  const census = json(censusPath, sourceRoot);
  const quality = json(coveragePath, sourceRoot);
  assert.equal(quality["sourcePolicyPath"], policyPath);
  assert.deepEqual(profile["excludedRoots"], [], "maintained and historical sources have no quality exclusion");
  const base = projectQualitySourceTopology(profile, policyPath);
  const extras = census["qualityTopology"];
  assert.ok(extras !== null && typeof extras === "object" && !Array.isArray(extras));
  const addition = Object.fromEntries(Object.entries(extras));
  const union = (a: readonly string[], b: unknown): string[] => [...new Set([...a, ...strings(b)])].sort();
  const topology = { ...base,
    censusRoots: union(base.censusRoots, addition["censusRoots"]),
    packageRoots: union(base.packageRoots, addition["packageRoots"]),
    sourceRoots: union(base.sourceRoots, addition["sourceRoots"]),
    testRoots: union(base.testRoots, addition["testRoots"]),
    toolingFiles: union(base.toolingFiles, addition["toolingFiles"]),
    derivedFrom: [profilePath, coveragePath, censusPath, policyPath].sort().map(path => ({ path, sha256: digest(input(path, sourceRoot)) })),
  };
  return JSON.stringify(topology, null, 2) + "\n";
}
export function checkSourceTopology(sourceRoot = root): void {
  assert.equal(readFileSync(join(sourceRoot, "architecture/foundation/source-topology.json"), "utf8"), projectSourceTopology(sourceRoot),
    "stale topology: use the explicit reviewed generation command");
}
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  assert.ok(process.argv.length === 2 || (process.argv.length === 3 && process.argv[2] === "--write"));
  if (process.argv[2] === "--write") writeFileSync(join(root, "architecture/foundation/source-topology.json"), projectSourceTopology());
  else checkSourceTopology();
}

