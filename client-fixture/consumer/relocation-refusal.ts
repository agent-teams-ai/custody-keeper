import assert from 'node:assert/strict';
import { chmod, copyFile, readFile, readdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { openFixtureClient } from '@custody-fixture/client';
import { environment, options, prepare, save } from './support.js';

// This ordinary corrupted copy is never executed: the installed public selector
// must refuse its digest before returning an original bootstrap Child.
const fixture = await prepare('binary-refusal', 'node_document', {}, environment('CUSTODY_TS_NODE_ARTIFACT'));
const path = join(fixture.root, 'changed-keeper');
await copyFile(fixture.artifact.keeper.path, path);
await chmod(path, 0o700);
const bytes = await readFile(path); assert.ok(bytes.length > 0);
bytes[0] = (bytes[0] ?? 0) ^ 1;
await writeFile(path, bytes);
const before = (await readdir(fixture.root)).sort();
await assert.rejects(openFixtureClient({ ...options(fixture), artifact: { ...fixture.artifact,
  keeper: { ...fixture.artifact.keeper, path } } }), { message: 'executable_digest_mismatch' });
assert.deepEqual((await readdir(fixture.root)).sort(), before);
assert.deepEqual(before, ['changed-keeper', 'config.json']);
await save(join(fixture.root, 'refusal.json'), { refusal: 'executable_digest_mismatch', nativeAttemptAllocated: false });
