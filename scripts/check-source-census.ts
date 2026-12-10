import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { verifyKeeperHistoricalInputs } from "keeper-rust-source-facts-development/keeper-module-candidate";
import { digest, input, json, objects, root, sourcePaths, strings, text } from "./bootstrap-inputs.ts";

export async function checkSourceCensus(sourceRoot = root) {
  const census = json("architecture/foundation/source-census.json", sourceRoot);
  assert.equal(census["schemaVersion"], 1);
  const groups = objects(census["groups"]);
  const declared = groups.flatMap(group => strings(group["files"]));
  assert.equal(new Set(declared).size, declared.length, "every maintained source has exactly one quality owner");
  assert.deepEqual([...declared].sort(), await sourcePaths(sourceRoot), "source census drift: review a new, removed or renamed maintained source");
  const policy = json("architecture/foundation/source-dependencies.yaml", sourceRoot);
  const boundaries = objects(policy["boundaries"]);
  const scripts = json("package.json", sourceRoot)["scripts"];
  assert.ok(scripts !== null && typeof scripts === "object" && !Array.isArray(scripts));
  const routes = Object.fromEntries(Object.entries(scripts));
  const reached = new Set<string>();
  for (const aggregate of ["check", "check:fast"]) {
    for (const command of text(routes[aggregate]).split(" && ")) {
      const name = /^pnpm run ([a-z0-9:-]+)$/u.exec(command)?.[1];
      assert.ok(name !== undefined && text(routes[name]).length > 0, "root aggregate must invoke an existing direct package route");
      reached.add(name);
    }
  }
  assert.ok(text(routes["check"]).split(" && ").includes("pnpm run check:fast"));
  const coverage = json("architecture/foundation/source-coverage.yaml", sourceRoot);
  for (const group of groups) {
    const owner = boundaries.find(boundary => boundary["id"] === group["boundaryId"]);
    assert.ok(owner, "census names a missing semantic owner");
    for (const file of strings(group["files"])) {
      assert.ok(strings(owner["roots"]).some(directory => file === directory || file.startsWith(directory + "/")), "source is outside its quality owner");
      input(file, sourceRoot);
    }
    const gates = strings(group["gates"]);
    assert.ok(gates.length > 0 && gates.every(gate => reached.has(gate)), "source gate is missing from the full root route");
    if (strings(group["files"]).some(file => file.endsWith(".rs"))) {
      assert.ok(objects(coverage["nativeChecks"]).some(mapping => mapping["boundaryId"] === group["boundaryId"] && gates.includes(text(mapping["script"]))),
        "native source requires its boundary's real full-check mapping");
    }
  }
  const historical = verifyKeeperHistoricalInputs(sourceRoot);
  const frozen = objects(census["frozenInputs"]);
  for (const item of frozen) assert.equal(digest(input(text(item["path"]), sourceRoot)), item["sha256"], "an existing qualified closure changed");
  return { status: "source-census-checked", files: declared.length, owners: groups.length, historicalFiles: historical.files.length,
    repositoryAdmission: false, productionAdmission: false };
}
if (process.argv[1] === fileURLToPath(import.meta.url)) process.stdout.write(JSON.stringify(await checkSourceCensus()) + "\n");

