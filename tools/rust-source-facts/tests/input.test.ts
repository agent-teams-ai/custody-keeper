import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { regularBytes } from '../collect.ts';

test('regular input is bounded and lexical symlink traversal is refused before normalization', () => {
  const root = mkdtempSync(join(tmpdir(), 'keeper-rust-ts-input-'));
  try {
    mkdirSync(join(root, 'actual')); mkdirSync(join(root, 'other'));
    const bytes = Buffer.alloc(128, 97); writeFileSync(join(root, 'source.rs'), bytes);
    assert.deepEqual(regularBytes(root, 'source.rs', 128), bytes);
    assert.throws(() => regularBytes(root, 'source.rs', 127), /bounded/u);
    assert.throws(() => regularBytes(root, 'actual', 128), /regular/u);
    symlinkSync(join(root, 'other'), join(root, 'link'));
    assert.throws(() => regularBytes(root, 'link/../source.rs', 128), /traversal/u);
    assert.throws(() => regularBytes(root, '../source.rs', 128), /traversal/u);
    symlinkSync(join(root, 'source.rs'), join(root, 'source-link.rs'));
    assert.throws(() => regularBytes(root, 'source-link.rs', 128), /symlink/u);
  } finally { rmSync(root, { recursive: true }); }
});
