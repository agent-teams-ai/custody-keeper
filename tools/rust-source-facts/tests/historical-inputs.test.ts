import assert from 'node:assert/strict';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import { HISTORICAL_MANIFEST_SHA256, verifyKeeperHistoricalInputs } from '../keeper-module-candidate.ts';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
test('all 33 real historical entries, including 15 Rust files and non-Rust custody inputs, match their fixed authority', () => {
  const result = verifyKeeperHistoricalInputs(root);
  assert.equal(result.status, 'verified'); assert.equal(result.manifestSha256, HISTORICAL_MANIFEST_SHA256);
  assert.equal(result.files.length, 33); assert.equal(result.rustFiles.length, 15);
  for (const file of ['LICENSE', 'fixture-oracle/Cargo.lock', 'fixture-oracle/rust-toolchain.toml']) {
    assert.ok(result.files.some(entry => entry.candidatePath === file));
  }
});
test('changed non-Rust bytes, missing inputs, symlinks and extra historical claims refuse without replacement pins', () => {
  const original = verifyKeeperHistoricalInputs(root); const temporary = mkdtempSync(join(tmpdir(), 'keeper-historical-inputs-'));
  const manifest = 'provenance/oracle-source.json';
  const restore = (file: string): void => {
    const target = join(temporary, file); rmSync(target, { force: true }); mkdirSync(dirname(target), { recursive: true });
    copyFileSync(join(root, file), target);
  };
  try {
    for (const file of [manifest, ...original.files.map(entry => entry.candidatePath)]) restore(file);
    assert.equal(verifyKeeperHistoricalInputs(temporary).status, 'verified');
    for (const file of ['LICENSE', 'fixture-oracle/Cargo.lock', 'fixture-oracle/rust-toolchain.toml']) {
      writeFileSync(join(temporary, file), Buffer.concat([readFileSync(join(temporary, file)), Buffer.from('\n')]));
      assert.throws(() => verifyKeeperHistoricalInputs(temporary)); restore(file);
    }
    const rust = 'fixture-oracle/crates/atomic-state-file/src/lib.rs';
    rmSync(join(temporary, rust)); assert.throws(() => verifyKeeperHistoricalInputs(temporary)); restore(rust);
    rmSync(join(temporary, rust)); symlinkSync(join(root, rust), join(temporary, rust));
    assert.throws(() => verifyKeeperHistoricalInputs(temporary), /symlink/u); restore(rust);
    const changed = JSON.parse(readFileSync(join(temporary, manifest), 'utf8')) as { files: unknown[] };
    changed.files.push({ candidatePath: 'new.rs', change: 'unchanged historical oracle' });
    writeFileSync(join(temporary, manifest), JSON.stringify(changed));
    assert.throws(() => verifyKeeperHistoricalInputs(temporary), /historical authority manifest changed/u);
  } finally { rmSync(temporary, { recursive: true, force: true }); }
});
