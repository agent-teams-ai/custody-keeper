import assert from "node:assert/strict";
import { closeSync, constants, lstatSync, openSync, readFileSync, readSync, realpathSync } from "node:fs";
import { dirname, extname, isAbsolute, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { createHash } from "node:crypto";
import { createProcessExecutor } from "node-or-bun";
import { createNodeProcessAdapter } from "node-or-bun/node";

export const root = fileURLToPath(new URL("../", import.meta.url));
export const executor = createProcessExecutor(createNodeProcessAdapter());
export const digest = (value: Uint8Array | string): string => createHash("sha256").update(value).digest("hex");
export const inside = (file: string, directory: string): boolean => directory === "." || file === directory || file.startsWith(directory + "/");
export function object(value: unknown): Record<string, unknown> {
  assert.ok(value !== null && typeof value === "object" && !Array.isArray(value), "expected an object");
  return Object.fromEntries(Object.entries(value));
}
export function strings(value: unknown): string[] {
  assert.ok(Array.isArray(value), "expected a path list");
  return value.map((item: unknown) => { assert.equal(typeof item, "string"); return item as string; });
}
export function objects(value: unknown): Record<string, unknown>[] {
  assert.ok(Array.isArray(value), "expected an object list");
  return value.map((item: unknown) => object(item));
}
export function text(value: unknown): string { assert.equal(typeof value, "string"); return value as string; }
export function input(file: string, sourceRoot = root): Buffer {
  assert.ok(!isAbsolute(file) && !file.split("/").some(part => part === ".." || part === "" || part === "."));
  let current = sourceRoot;
  for (const part of file.split("/")) { current = join(current, part); assert.equal(lstatSync(current).isSymbolicLink(), false); }
  const stat = lstatSync(current); assert.ok(stat.isFile() && stat.size <= 2 * 1024 * 1024);
  return readFileSync(current);
}
export function json(file: string, sourceRoot = root): Record<string, unknown> {
  const raw: unknown = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(input(file, sourceRoot)));
  return object(raw);
}
export function externalEvidence(): string {
  const evidence = process.env["KEEPER_BOOTSTRAP_EVIDENCE"];
  assert.ok(evidence !== undefined && isAbsolute(evidence), "KEEPER_BOOTSTRAP_EVIDENCE must name a fresh absolute directory outside source");
  const local = relative(root, evidence);
  assert.ok(local === ".." || local.startsWith(".." + sep) || isAbsolute(local), "evidence cannot overlap source");
  assert.equal(lstatSync(dirname(evidence)).isSymbolicLink(), false);
  assert.equal(realpathSync(dirname(evidence)), dirname(evidence), "evidence parent must be canonical, without ancestor links");
  return evidence;
}
function sourceFile(file: string, sourceRoot: string): boolean {
  if (/\.(?:ts|mts|cts|tsx|js|mjs|cjs|jsx|rs|py|sh|c|h)$/u.test(file)) return true;
  if (extname(file) !== "") return false;
  const path = join(sourceRoot, file);
  const stat = lstatSync(path);
  if (!stat.isFile()) return false;
  if ((stat.mode & 0o111) !== 0) return true;
  const fd = openSync(path, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK);
  try {
    const header = Buffer.alloc(2);
    return readSync(fd, header, 0, 2, 0) === 2 && header.toString() === "#!";
  } finally { closeSync(fd); }
}
export async function sourcePaths(sourceRoot = root): Promise<string[]> {
  const result = await executor.run({ command: "git", args: ["ls-files", "-z", "--cached", "--others", "--exclude-standard"],
    cwd: sourceRoot, timeoutMs: 10_000, maxCaptureBytesTotal: 1024 * 1024, strictUtf8: true });
  assert.equal(result.exitCode, 0); assert.equal(result.signal, null);
  assert.equal(result.facts.incompleteCustody, false); assert.equal(result.facts.outputBounded, true);
  assert.deepEqual(result.facts.lateFailureCodes, []);
  return [...new Set(result.stdout.split("\0").filter(file => file !== "" && sourceFile(file, sourceRoot)))].sort();
}

export const clientConfigurationPaths = ["client-fixture/package.json", "client-fixture/pnpm-lock.yaml", "client-fixture/pnpm-workspace.yaml",
  "client-fixture/tsconfig.json", "client-fixture/tsconfig.base.json", "client-fixture/tsconfig.node-payload.json",
  "client-fixture/packages/client/package.json", "client-fixture/packages/client/tsconfig.json",
  "client-fixture/packages/contract/package.json", "client-fixture/packages/contract/tsconfig.json"] as const;

export function configurationHashes(sourceRoot = root): Record<string, string> {
  const paths = ["package.json", "pnpm-lock.yaml", "pnpm-workspace.yaml", "foundation.config.yaml", "toolchain.config.json", "tsconfig.json", ".oxlintrc.json",
    "architecture/feature-module-profile.json", "architecture/foundation/source-census.json", "architecture/foundation/source-topology.json",
    "architecture/foundation/source-dependencies.yaml", "architecture/foundation/source-coverage.yaml", "architecture/foundation/suppression-governance.yaml",
    "tools/rust-source-facts/package.json", "tools/rust-source-facts/pnpm-lock.yaml", "tools/rust-source-facts/pnpm-workspace.yaml", "tools/rust-source-facts/tsconfig.json",
    ...clientConfigurationPaths, "fixture-oracle/Cargo.toml", "fixture-oracle/Cargo.lock", "fixture-oracle/rust-toolchain.toml",
    "fixture-oracle/crates/atomic-state-file/Cargo.toml", "fixture-oracle/crates/boundary-protocol/Cargo.toml",
    "fixture-oracle/crates/guardian/Cargo.toml", "fixture-oracle/crates/supervisor/Cargo.toml", "init-fixture/Cargo.toml", "init-fixture/Cargo.lock",
    "tools/rust-source-facts/Cargo.toml", "tools/rust-source-facts/Cargo.lock", "init-fixture/Dockerfile", "init-fixture/NodeDockerfile"];
  return Object.fromEntries(paths.sort().map(file => [file, digest(input(file, sourceRoot))]));
}

