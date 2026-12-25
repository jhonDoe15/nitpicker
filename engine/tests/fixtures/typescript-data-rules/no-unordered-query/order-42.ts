import { alias, index, integer, pgTable, pgTableCreator, primaryKey, text, unique, uniqueIndex } from 'drizzle-orm/pg-core';
import { sqliteTable } from 'drizzle-orm/sqlite-core';
import { and, eq, inArray, isNotNull, isNull, ne, not, or, sql } from 'drizzle-orm';
const versions = pgTable('versions', { id: text('id'), version: integer('version') },
  (t) => [primaryKey({ columns: [t.id, t.version] })]);
const imports = pgTable('imports', { id: text('id'), source: text('source').primaryKey() }, (t) => [index().on(t.id)]);
const notes = pgTable('notes', { id: idColumn(), slug: text('slug').unique() });
const files = pgTable('files', { id: text('id').unique(), path: text('path').primaryKey() });
export async function f1(db, id, n, other) { return db.select().from(versions).where(and(eq(versions.id, id), eq(versions.version, n))).limit(1); }
export async function f2(db, id, n, other) { return db.select().from(notes).where(eq(notes.id, id)).limit(1); }
export async function f3(db, id, n, other) { return db.select().from(files).where(eq(files.id, id)).limit(1); }
export async function f4(db, id, n, other) { return db.select().from(unknown).where(eq(unknown.id, id)).limit(1); }
export async function f5(db, id, n, other) { return db.select().from(versions).where(eq(versions.id, id)).limit(1); }
export async function f6(db, id, n, other) { return db.select().from(imports).where(eq(imports.id, id)).limit(1); }
export async function f7(db, id, n, other) { return db.select().from(notes).innerJoin(imports, eq(imports.id, notes.slug)).where(eq(notes.id, id)).limit(1); }
