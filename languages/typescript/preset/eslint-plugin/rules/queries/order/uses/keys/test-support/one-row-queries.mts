import path from 'node:path';

const FIXTURES = path.resolve(
  import.meta.dirname,
  '../../../../../../../../../../engine/tests/fixtures/typescript-data-rules/no-unordered-query',
);

export const TABLES = `import { alias, integer, pgTable, text, uniqueIndex } from 'drizzle-orm/pg-core';
import { and, eq, inArray, isNotNull, isNull, ne, notInArray, or, sql } from 'drizzle-orm';
const invites = pgTable('invites', {
  key: integer('key').primaryKey(),
  code: text('code').notNull().unique(),
  teamId: text('team_id'),
  slot: integer('slot'),
  email: text('email'),
}, (t) => [uniqueIndex('invites_team_slot').on(t.teamId, t.slot)]);
const teams = pgTable('teams', { id: text('id').primaryKey(), name: text('name') });`;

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
