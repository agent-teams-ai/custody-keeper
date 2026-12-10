import assert from "node:assert/strict";
import { mkdirSync, realpathSync, writeFileSync } from "node:fs";
import { isAbsolute, join } from "node:path";
import { homedir } from "node:os";
import { clientTools, verifyClientTooling } from "./check-client-tooling.ts";
import { fileURLToPath } from "node:url";
import { isProcessRuntimeError } from "node-or-bun";
import { collect } from "keeper-rust-source-facts-development/collect";
import { checkKeeperModuleCandidate } from "keeper-rust-source-facts-development/keeper-module-candidate";
import { configurationHashes, digest, executor, externalEvidence, input, root, sourcePaths } from "./bootstrap-inputs.ts";

const evidence = externalEvidence();
const environment = Object.fromEntries(Object.entries(process.env).filter((entry): entry is [string, string] => entry[1] !== undefined));
const receipts: { label: string; exitCode: number | null; sha256: string }[] = [];
function save(name: string, value: unknown): void {
  writeFileSync(join(evidence, name), JSON.stringify(value, null, 2) + "\n", { flag: "wx", mode: 0o600 });
}
async function run(label: string, command: string, args: readonly string[], selected = environment, timeoutMs = 300_000): Promise<string> {
  const request = { command, args, cwd: root, environment: selected, timeoutMs, maxCaptureBytesTotal: 4 * 1024 * 1024, strictUtf8: true };
  try {
    const result = await executor.run(request);
    writeFileSync(join(evidence, label + ".stdout"), result.stdout, { flag: "wx" });
    writeFileSync(join(evidence, label + ".stderr"), result.stderr, { flag: "wx" });
    save(label + ".json", { command, args, timeoutMs, exitCode: result.exitCode, signal: result.signal, facts: result.facts });
    assert.equal(result.exitCode, 0, label + " failed; original streams are retained");
    assert.equal(result.signal, null, label + " terminated by signal");
    assert.equal(result.facts.incompleteCustody, false, label + " retained incomplete process custody");
    assert.equal(result.facts.outputBounded, true, label + " did not retain bounded complete capture");
    assert.deepEqual(result.facts.lateFailureCodes, [], label + " retained late process failure");
    receipts.push({ label, exitCode: result.exitCode, sha256: digest(result.stdout + result.stderr) });
    process.stdout.write(label + ": PASS\n");
    return result.stdout;
  } catch (error) {
    if (isProcessRuntimeError(error)) {
      save(label + ".failure.json", { code: error.code, facts: error.facts, output: error.output });
    }
    throw error;
  }
}
async function toolEnvironment() {
  assert.equal(process.version, "v26.12.1", "root and Rust source adapter retain their qualified Node");
  assert.equal((await run("root-pnpm", "pnpm", ["--version"])).trim(), "11.28.10");
  const selectedClient = await clientTools();
  await verifyClientTooling();
  const clientNode = selectedClient.node;
  const client = selectedClient.environment;
  const rustc = (await run("rustc-path", "rustup", ["which", "--toolchain", "1.97.1", "rustc"])).trim();
  const cargo = (await run("cargo-path", "rustup", ["which", "--toolchain", "1.97.1", "cargo"])).trim();
  assert.ok(isAbsolute(rustc) && isAbsolute(cargo));
  const rustVersion = await run("rustc-version", rustc, ["--version", "--verbose"]);
  assert.ok(rustVersion.split("\n").includes("release: 1.97.1"));
  assert.ok(rustVersion.split("\n").includes("host: x86_64-unknown-linux-gnu"));
  const cargoHome = realpathSync(environment["CARGO_HOME"] ?? join(homedir(), ".cargo"));
  environment["CARGO_TARGET_DIR"] = join(evidence, "cargo-target");
  environment["CARGO_TERM_COLOR"] = "never";
  environment["NATIVE_FIXTURE_DEBT_ROOT"] = join(evidence, "original-native-debt");
  mkdirSync(environment["NATIVE_FIXTURE_DEBT_ROOT"], { mode: 0o700 });
  return { clientNode, client, rustc, cargo, cargoHome };
}
async function oracle() {
  const manifest = ["--manifest-path", "fixture-oracle/Cargo.toml"];
  const packages = ["-p", "atomic-state-file", "-p", "boundary-protocol", "-p", "execution-guardian", "-p", "boundary-supervisor"];
  await run("oracle-format", "cargo", ["+1.97.1", "fmt", ...manifest, "--all", "--", "--check"]);
  await run("oracle-clippy", "cargo", ["+1.97.1", "clippy", "--locked", "--jobs", "1", ...manifest, ...packages, "--all-targets", "--", "-D", "warnings"]);
  await run("oracle-library-binaries", "cargo", ["+1.97.1", "test", "--locked", "--jobs", "1", ...manifest, ...packages, "--lib", "--bins"]);
  for (const [pkg, target] of [
    ["execution-guardian", "guardian_evidence"], ["boundary-supervisor", "supervisor_evidence"],
    ["boundary-supervisor", "supervisor_host_evidence"], ["execution-guardian", "unix_containment_evidence"],
    ["execution-guardian", "negotiated_fixture"],
  ] as const) {
    await run(target, "cargo", ["+1.97.1", "test", "--locked", "--jobs", "1", ...manifest, "-p", pkg, "--test", target, "--", "--test-threads=1", "--nocapture"]);
  }
}
async function rustSources(tools: Awaited<ReturnType<typeof toolEnvironment>>) {
  const exportDirectory = join(evidence, "parsed-fixtures");
  mkdirSync(exportDirectory, { mode: 0o700 });
  const factsEnvironment = { ...environment, KEEPER_RUST_FACTS_TEST_EXPORT_DIR: exportDirectory };
  for (const [name, manifest] of [["init", "init-fixture/Cargo.toml"], ["facts", "tools/rust-source-facts/Cargo.toml"]] as const) {
    await run(name + "-format", "cargo", ["+1.97.1", "fmt", "--manifest-path", manifest, "--all", "--", "--check"]);
    await run(name + "-clippy", "cargo", ["+1.97.1", "clippy", "--locked", "--jobs", "1", "--manifest-path", manifest, "--all-targets", "--", "-D", "warnings"]);
    await run(name + "-tests", "cargo", ["+1.97.1", "test", "--locked", "--jobs", "1", "--manifest-path", manifest, ...(name === "init" ? ["--bins"] : []), "--", "--test-threads=1"],
      name === "facts" ? factsEnvironment : environment);
  }
  await run("facts-build", "cargo", ["+1.97.1", "build", "--locked", "--jobs", "1", "--manifest-path", "tools/rust-source-facts/Cargo.toml"]);
  await run("facts-typescript-tests", "pnpm", ["--filter", "keeper-rust-source-facts-development", "--fail-if-no-match", "run", "check"], factsEnvironment);
  await collect({ root, evidence: join(evidence, "observed"), rustc: tools.rustc, cargo: tools.cargo,
    producer: join(evidence, "cargo-target/debug/keeper-rust-source-facts"), cargoHome: tools.cargoHome });
  const mapped = checkKeeperModuleCandidate({ root, observed: join(evidence, "observed") });
  save("native-module-candidate.json", mapped);
  assert.equal(mapped.candidateOk, true, "original native candidate gate failed");
}
async function helpersAndClient(tools: Awaited<ReturnType<typeof toolEnvironment>>) {
  const files = (await sourcePaths()).filter(file => file.endsWith(".py"));
  await run("python-helpers", "python3", ["-c", "import pathlib,sys; [compile(pathlib.Path(p).read_bytes(),p,'exec') for p in sys.argv[1:]]", ...files]);
  await run("shell-helper", "bash", ["-n", "scripts/run-init-container.sh"]);
  await run("signed-node-inputs", tools.clientNode, ["client-fixture/tools/signed-node.ts"], tools.client);
  const artifactTools = join(evidence, "borrowed-ef-tools");
  await run("borrowed-ef-tools", tools.clientNode, ["client-fixture/fixtures/ef/d1a711d8772c2c7498c1710d7837552ef3fc0975/install-native-tools.ts", artifactTools], tools.client);
  await run("native-container", "bash", ["scripts/run-init-container.sh"], {
    ...tools.client, EF_ARTIFACT_TOOLS_DIR: artifactTools, NATIVE_FIXTURE_DEBT_ROOT: environment["NATIVE_FIXTURE_DEBT_ROOT"] ?? "",
    KEEPER_INIT_EVIDENCE: join(evidence, "original-init"),
  }, 900_000);
}
export async function checkNativeFixtures(): Promise<void> {
  assert.equal(process.platform, "linux");
  mkdirSync(evidence, { mode: 0o700 });
  const before = Object.fromEntries((await sourcePaths()).map(file => [file, digest(input(file))]));
  const configuration = configurationHashes();
  save("source-before.json", before);
  const tools = await toolEnvironment();
  await oracle();
  await rustSources(tools);
  await helpersAndClient(tools);
  const after = Object.fromEntries((await sourcePaths()).map(file => [file, digest(input(file))]));
  assert.deepEqual(after, before, "source changed during actual native qualification");
  assert.deepEqual(configurationHashes(), configuration, "source configuration changed during actual native qualification");
  save("native-complete.json", { schemaVersion: 1, status: "closed-test-native-checks-passed", sources: after, configuration, receipts,
    privilegedCgroupQualification: false, repositoryAdmission: false, productionAdmission: false });
}
if (process.argv[1] === fileURLToPath(import.meta.url)) await checkNativeFixtures();

