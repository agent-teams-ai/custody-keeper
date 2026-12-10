import assert from "node:assert/strict";
import { mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, isAbsolute, join } from "node:path";
import { fileURLToPath } from "node:url";
import { isProcessRuntimeError } from "node-or-bun";
import { clientConfigurationPaths, digest, executor, input, object, root, sourcePaths } from "./bootstrap-inputs.ts";

export async function clientTools() {
  const node = process.env["KEEPER_CLIENT_NODE"];
  const pnpm = process.env["KEEPER_CLIENT_PNPM"];
  assert.ok(node !== undefined && pnpm !== undefined && isAbsolute(node) && isAbsolute(pnpm), "provision the original Node24 and pnpm11.25 executable paths");
  realpathSync(node); realpathSync(pnpm);
  const inherited = Object.fromEntries(Object.entries(process.env).filter((entry): entry is [string, string] => entry[1] !== undefined));
  const environment = { ...inherited, PATH: [dirname(node), dirname(pnpm), inherited["PATH"] ?? ""].join(":") };
  const identity = async (command: string, args: string[]) => {
    const result = await executor.run({ command, args, cwd: root, environment, timeoutMs: 10_000, maxCaptureBytesTotal: 65536, strictUtf8: true });
    assert.equal(result.exitCode, 0); assert.equal(result.signal, null);
    assert.equal(result.facts.incompleteCustody, false); assert.equal(result.facts.outputBounded, true);
    assert.deepEqual(result.facts.lateFailureCodes, []);
    return result.stdout.trim();
  };
  assert.equal(await identity(node, ["--version"]), "v24.22.3");
  assert.equal(await identity(pnpm, ["--dir", "client-fixture", "--version"]), "11.25.0");
  assert.equal(await identity("node", ["-p", "process.execPath"]), realpathSync(node), "the existing shell must resolve the same native-consumer Node");
  assert.equal(await identity("pnpm", ["--dir", "client-fixture", "--version"]), "11.25.0", "the existing shell must resolve the same native-consumer pnpm");
  return { node, pnpm, environment };
}
async function clientSources() {
  const files = (await sourcePaths()).filter(file => file.startsWith("client-fixture/"));
  return Object.fromEntries([...files, ...clientConfigurationPaths].sort().map(file => [file, digest(input(file))]));
}
export async function checkClientTooling(): Promise<void> {
  const tools = await clientTools();
  const before = await clientSources();
  const directory = join(root, "evidence/bootstrap-client");
  mkdirSync(directory, { recursive: true });
  const resultPath = join(directory, "client-result.json");
  const attempt = Date.now().toString();
  try {
    const result = await executor.run({ command: tools.pnpm, args: ["--dir", "client-fixture", "check"], cwd: root,
      environment: tools.environment, timeoutMs: 300_000, maxCaptureBytesTotal: 4 * 1024 * 1024, strictUtf8: true });
    writeFileSync(join(directory, attempt + ".stdout"), result.stdout, { flag: "wx" });
    writeFileSync(join(directory, attempt + ".stderr"), result.stderr, { flag: "wx" });
    assert.equal(result.exitCode, 0); assert.equal(result.signal, null); assert.equal(result.facts.incompleteCustody, false);
    assert.equal(result.facts.outputBounded, true); assert.deepEqual(result.facts.lateFailureCodes, []);
    assert.deepEqual(await clientSources(), before);
    writeFileSync(resultPath, JSON.stringify({ status: "original-client-check-passed", node: "24.22.3", pnpm: "11.25.0",
      sources: before, command: tools.pnpm, facts: result.facts, originalStreams: attempt }, null, 2) + "\n");
    process.stdout.write("Original Node24 client strict builds and tests: PASS\n");
  } catch (error) {
    if (isProcessRuntimeError(error)) writeFileSync(join(directory, attempt + ".failure.json"), JSON.stringify({ code: error.code, facts: error.facts, output: error.output }) + "\n", { flag: "wx" });
    throw error;
  }
}
export async function verifyClientTooling(): Promise<void> {
  const raw: unknown = JSON.parse(readFileSync(join(root, "evidence/bootstrap-client/client-result.json"), "utf8"));
  const result = object(raw);
  assert.equal(result["status"], "original-client-check-passed"); assert.equal(result["node"], "24.22.3"); assert.equal(result["pnpm"], "11.25.0");
  assert.deepEqual(result["sources"], await clientSources(), "the original client must be built and checked on these bytes first");
}
if (process.argv[1] === fileURLToPath(import.meta.url)) await checkClientTooling();

