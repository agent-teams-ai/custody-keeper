/** Harmless self-contained guest. The host never imports this module. */
process.stdout.write('{"kind":"payload_evaluated"}\n');

type Read = (request: Readonly<Record<string, unknown>>) => Promise<unknown>;

export async function run(read: Read, scenario: 'positive' | 'revocation'): Promise<unknown> {
  const initial = await read({ operation: 'read_document', scope: 'fixture-document', incarnation: 1 });
  if (scenario === 'positive') return { initial };
  const wrongScope = await read({ operation: 'read_document', scope: 'foreign-document', incarnation: 1 });
  const stale = await read({ operation: 'read_document', scope: 'fixture-document', incarnation: 0 });
  const revoked = await read({ operation: 'read_document', scope: 'fixture-document', incarnation: 1 });
  return { initial, wrongScope, stale, revoked };
}
