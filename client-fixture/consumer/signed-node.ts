import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdir, readFile, readdir, stat } from 'node:fs/promises';
import { join } from 'node:path';
import { createNodeArtifactVerifier, type ArtifactRequest, type Sha256 } from '@extension-foundation/node-artifact';

export const nodeDocumentBinding = Object.freeze({ target: 'node/linux/x64', scope: 'custody/node-document-test',
  contract: 'fixture/node-document', revision: 1, loader: 'custody-node-document-v1' });
const object = (value: unknown): Record<string, unknown> => {
  assert.ok(typeof value === 'object' && value !== null && !Array.isArray(value)); return Object.fromEntries(Object.entries(value));
};
const text = (value: unknown): string => { assert.ok(typeof value === 'string'); return value; };
const digest = (value: unknown): Sha256 => {
  const selected = text(value); assert.match(selected, /^sha256:[a-f0-9]{64}$/u); return `sha256:${selected.slice(7)}`;
};
const hash = (bytes: Uint8Array): Sha256 => `sha256:${createHash('sha256').update(bytes).digest('hex')}`;

/** Uses only the installed EF public root. This function never evaluates source. */
export async function captureNodePayload(inputPath: string, name: string, changedSignature: boolean) {
  const size = await stat(inputPath); assert.ok(size.isFile() && size.size <= 65536);
  const input = object(JSON.parse(await readFile(inputPath, 'utf8')));
  const tools = object(input['tools']), signed = object(input['artifact']);
  const select = (name: string) => { const tool = object(tools[name]); return { path: text(tool['path']), digest: digest(tool['digest']) }; };
  assert.deepEqual(signed['expected'], nodeDocumentBinding);
  assert.equal(signed['transport'], 'loopback-http');
  const publisher = object(signed['trustedPublisher']), signature = signed['signatureBytes'];
  assert.ok(Array.isArray(signature) && signature.length > 0 && signature.length <= 32768);
  assert.ok(signature.every((value: unknown) => typeof value === 'number' && Number.isInteger(value) && value >= 0 && value <= 255));
  let signatureBundle = Uint8Array.from(signature);
  if (changedSignature) {
    const bundle = object(JSON.parse(Buffer.from(signatureBundle).toString('utf8')));
    const message = object(bundle['messageSignature']), original = text(message['signature']);
    assert.ok(original.length > 1);
    signatureBundle = Buffer.from(JSON.stringify({ ...bundle, messageSignature: { ...message,
      signature: (original.startsWith('A') ? 'B' : 'A') + original.slice(1) } }));
  }
  const request: ArtifactRequest = { repository: text(signed['repository']), digest: digest(signed['digest']),
    transport: 'loopback-http', registryConfig: text(signed['registryConfig']), signatureBundle,
    trustedPublisher: { id: text(publisher['id']), publicKeyPem: text(publisher['publicKeyPem']), keyDigest: digest(publisher['keyDigest']) },
    expected: nodeDocumentBinding };
  assert.match(name, /^[a-z-]+$/u);
  const stagingRoot = join(text(input['stagingRoot']), name); await mkdir(stagingRoot, { mode: 0o700 });
  const verifier = createNodeArtifactVerifier({ tools: { oras: select('oras'), cosign: select('cosign') }, stagingRoot,
    commandTimeoutMs: 3000 });
  const verified = await verifier.verify(request);
  const copied = verified.copyContent();
  assert.deepEqual(await readdir(stagingRoot), [], 'EF verification has released its staging before native acquisition');
  assert.equal(copied.facts, verified.facts);
  assert.deepEqual(copied.files.map(file => file.path), copied.facts.files.map(file => file.path));
  for (const [index, file] of copied.files.entries()) {
    const fact = copied.facts.files[index]; assert.ok(fact);
    assert.equal(file.bytes.length, fact.size); assert.equal(hash(file.bytes), fact.digest);
  }
  const modules = copied.facts.files.filter(file => file.kind === 'module'); assert.equal(modules.length, 1);
  const module = modules[0]; assert.ok(module); assert.equal(module.path, copied.facts.entry);
  const entry = copied.files.find(file => file.path === module.path); assert.ok(entry && entry.bytes.length <= 4096);
  return { bytes: Buffer.from(entry.bytes), proof: { facts: copied.facts, moduleDigest: module.digest,
    copiedFiles: copied.files.map(file => file.path), transferredFiles: [module.path], inertAssetsTransferred: false,
    hostEvaluationRequested: false, publicCopyContentUsed: true } };
}
