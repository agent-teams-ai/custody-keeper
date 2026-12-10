import assert from "node:assert/strict";
import { test } from "node:test";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { checkSourceCensus } from "../check-source-census.ts";
import { checkNativeProfile } from "../check-feature-modules.ts";
import { projectSourceTopology } from "../check-source-topology.ts";
import { executor, json, objects, root, strings, text } from "../bootstrap-inputs.ts";

async function fixture(): Promise<string> {
  const target = mkdtempSync(join(tmpdir(), "keeper-bootstrap-test-"));
  const census = json("architecture/foundation/source-census.json");
  const original = json("provenance/oracle-source.json");
  const files = [...objects(census["groups"]).flatMap(group => strings(group["files"])),
    ...objects(census["frozenInputs"]).map(item => text(item["path"])),
    ...objects(original["files"]).map(item => text(item["candidatePath"])),
    "architecture/foundation/source-census.json", "architecture/foundation/source-dependencies.yaml",
    "architecture/foundation/source-coverage.yaml", "architecture/feature-module-profile.json", "provenance/oracle-source.json", "package.json"];
  for (const file of new Set(files)) { mkdirSync(dirname(join(target, file)), { recursive: true }); copyFileSync(join(root, file), join(target, file)); }
  const result = await executor.run({ command: "git", args: ["init", "-q", target], cwd: target,
    timeoutMs: 10_000, maxCaptureBytesTotal: 65536, strictUtf8: true });
  assert.equal(result.exitCode, 0);
  return target;
}
test("a new maintained source and a removed native source cannot disappear from the quality census", async () => {
  const target = await fixture();
  try {
    await checkSourceCensus(target);
    const extra = join(target, "init-fixture/src/uncounted.rs"); writeFileSync(extra, "fn uncaptured() {}\n");
    await assert.rejects(checkSourceCensus(target), /source census drift/u); rmSync(extra);
    for (const file of ["new.js", "new.mjs", "new.cjs", "new.jsx", "new-command"]) {
      const path = join(target, "scripts", file); writeFileSync(path, "#!/usr/bin/env node\n");
      await assert.rejects(checkSourceCensus(target), /source census drift/u); rmSync(path);
    }
    const original = join(target, "tools/rust-source-facts/src/model.rs"); rmSync(original);
    await assert.rejects(checkSourceCensus(target), /source census drift/u);
  } finally { rmSync(target, { recursive: true, force: true }); }
});
test("historical compatibility does not authorize changed oracle bytes or an unreviewed native role", async () => {
  const target = await fixture();
  try {
    checkNativeProfile(target);
    const historical = join(target, "fixture-oracle/crates/atomic-state-file/src/lib.rs");
    writeFileSync(historical, readFileSync(historical, "utf8") + "\n");
    await assert.rejects(checkSourceCensus(target));
    const path = join(target, "architecture/feature-module-profile.json");
    const profile = json("architecture/feature-module-profile.json", target);
    const module = objects(profile["modules"]).find(item => item["id"] === "native-custody"); assert.ok(module);
    const feature = objects(module["features"])[0]; assert.ok(feature);
    const layer = objects(feature["layers"])[0]; assert.ok(layer);
    layer["role"] = "domain"; feature["layers"] = [layer, ...objects(feature["layers"]).slice(1)];
    module["features"] = [feature]; profile["modules"] = objects(profile["modules"]).map(item => item["id"] === module["id"] ? module : item);
    writeFileSync(path, JSON.stringify(profile));
    assert.throws(() => checkNativeProfile(target));
  } finally { rmSync(target, { recursive: true, force: true }); }
});
test("the broader quality join retains native tooling and binds each source authority", () => {
  const topology: unknown = JSON.parse(projectSourceTopology());
  const result = topology as { sourceRoots: string[]; excludedRoots: string[]; derivedFrom: { path: string }[] };
  assert.ok(result.sourceRoots.includes("tools/rust-source-facts/src"));
  assert.deepEqual(result.excludedRoots, []);
  assert.deepEqual(result.derivedFrom.map(entry => entry.path).sort(), [
    "architecture/feature-module-profile.json", "architecture/foundation/source-census.json",
    "architecture/foundation/source-coverage.yaml", "architecture/foundation/source-dependencies.yaml",
  ].sort());
});

