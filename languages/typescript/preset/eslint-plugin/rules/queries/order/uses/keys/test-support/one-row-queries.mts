import path from 'node:path';

const FIXTURES = path.resolve(
  import.meta.dirname,
  '../../../../../../../../../../engine/tests/fixtures/typescript-data-rules/no-unordered-query',
);

export function query(tables: string, body: string): string {
  return `${tables}\nexport async function f(db, id, n, other) { return ${body}; }`;
}

export function on(table: string, filter: string): string {
  return `db.select().from(${table}).where(${filter}).limit(1)`;
}

export function importedQueries(
  head: string,
  bodies: readonly string[],
): { filename: string; code: string }[] {
  const filename = path.join(FIXTURES, 'query.ts');
  return bodies.map((body) => ({ filename, code: query(head, body) }));
}
