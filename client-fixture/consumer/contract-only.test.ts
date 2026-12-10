import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as contract from '@custody-fixture/contract';
import type { FixtureArtifact } from '@custody-fixture/contract';

test('the isolated contract-only package has inert public constants and rejects its private implementation path', async () => {
  assert.deepEqual(Object.keys(contract).sort(), ['FIXTURE_PROFILE', 'FIXTURE_PROTOCOL', 'FIXTURE_SCHEMA']);
  assert.equal(contract.FIXTURE_PROTOCOL, 1);
  assert.equal(contract.FIXTURE_SCHEMA, 'custody-keeper-client-fixture');
  const fixture: Pick<FixtureArtifact, 'kind' | 'protocolVersion'> = { kind: 'native-development-fixture', protocolVersion: 1 };
  assert.equal(fixture.kind, 'native-development-fixture');
  const privateImport = '@custody-fixture/contract/dist/index.js';
  await assert.rejects(import(privateImport), { code: 'ERR_PACKAGE_PATH_NOT_EXPORTED' });
  const implementation = '@custody-fixture/client';
  await assert.rejects(import(implementation), { code: 'ERR_MODULE_NOT_FOUND' });
});
