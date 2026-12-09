import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { nodeDocumentBinding } from '../consumer/signed-node.ts';
import { createRegistryFixture } from '../fixtures/ef/d1a711d8772c2c7498c1710d7837552ef3fc0975/registry-fixture.ts';
import { selectedTools } from '../fixtures/ef/d1a711d8772c2c7498c1710d7837552ef3fc0975/native-tools.ts';

const source = 'd1a711d8772c2c7498c1710d7837552ef3fc0975';
const archiveHash = '4731b6cdff8c33b2d133c9ffdb1b1f25d2ecb690a7daf11eecbc90416cb4e537';
const object = (value: unknown): Record<string, unknown> => {
  assert.ok(typeof value === 'object' && value !== null && !Array.isArray(value)); return Object.fromEntries(Object.entries(value));
};
export function retainedEfInput(project: string) {
  const root = join(project, 'fixtures/ef', source), archive = join(root, 'extension-foundation-node-artifact-0.0.0.tgz');
  const bytes = readFileSync(archive); assert.equal(createHash('sha256').update(bytes).digest('hex'), archiveHash);
  const record = object(JSON.parse(readFileSync(join(root, 'inputs.json'), 'utf8')));
  assert.equal(object(record['producer'])['sourceSha'], source);
  const inputs = record['borrowedSources']; assert.ok(Array.isArray(inputs) && inputs.length === 4);
  assert.deepEqual(inputs.map(row => object(row)['file']).sort(), ['LICENSE', 'install-native-tools.ts', 'native-tools.ts', 'registry-fixture.ts']);
  for (const row of inputs) {
    const expected = object(row), name = expected['file']; assert.ok(typeof name === 'string');
    const content = readFileSync(join(root, name));
    assert.equal(content.length, expected['bytes']); assert.equal(createHash('sha256').update(content).digest('hex'), expected['sha256']);
  }
  return { archive, record, sha256: archiveHash };
}

/** Borrow the pinned producer's original registry owner; never duplicate it. */
export async function prepareSignedNode(payload: string, directory: string, nativeTools: string) {
  mkdirSync(directory, { mode: 0o700 });
  const stagingRoot = join(directory, 'staging'); mkdirSync(stagingRoot, { mode: 0o700 });
  const tools = await selectedTools(nativeTools);
  const registry = await createRegistryFixture(directory, tools);
  try {
    const bytes = readFileSync(payload); assert.ok(bytes.length > 0 && bytes.length <= 4096);
    const source = bytes.toString('utf8'); assert.deepEqual(Buffer.from(source), bytes);
    const annotations = Object.fromEntries(Object.entries(nodeDocumentBinding).map(([key, value]) => ['dev.extension-foundation.' + key, String(value)]));
    const artifact = await registry.publish('native-node-document', source, annotations);
    const inputPath = join(directory, 'consumer-input.json');
    writeFileSync(inputPath, JSON.stringify({ tools: { oras: tools.oras, cosign: tools.cosign }, stagingRoot,
      artifact: { ...artifact, expected: nodeDocumentBinding } }), { flag: 'wx', mode: 0o600 });
    return { inputPath, close: registry.close, identity: { digest: artifact.digest, publisher: artifact.trustedPublisher,
      expected: nodeDocumentBinding, tools: registry.tools, moduleSha256: createHash('sha256').update(bytes).digest('hex') } };
  } catch (error) { await registry.close(); throw error; }
}

if (import.meta.main) retainedEfInput(fileURLToPath(new URL('../', import.meta.url)));
