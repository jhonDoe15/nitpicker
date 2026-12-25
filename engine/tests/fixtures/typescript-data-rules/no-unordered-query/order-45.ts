import { alias, index, integer, pgTable, pgTableCreator, primaryKey, text, unique, uniqueIndex } from 'drizzle-orm/pg-core';
import { sqliteTable } from 'drizzle-orm/sqlite-core';
import { and, eq, inArray, isNotNull, isNull, ne, not, or, sql } from 'drizzle-orm';
export async function f1(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, id)).limit(1); }
export async function f2(db, id, n, other) { return db.select().from(invites).where(and(eq(invites.teamId, id), eq(invites.slot, n))).limit(1); }
export async function f3(db, id, n, other) { return db.select().from(schema.invites).where(eq(schema.invites.code, id)).limit(1); }
export async function f4(db, id, n, other) { return db.select().from(places).where(eq(places.place, id)).limit(1); }
export async function f5(db, id, n, other) { return db.select().from(teams).where(eq(teams.slug, id)).limit(1); }
export async function f6(db, id, n, other) { return db.select().from(own).where(eq(own.slug, id)).limit(1); }
export async function f7(db, id, n, other) { return db.select().from(invites).where(eq(invites.email, id)).limit(1); }
export async function f8(db, id, n, other) { return db.select().from(invites).where(and(eq(invites.teamId, id), isNotNull(invites.slot))).limit(1); }
export async function f9(db, id, n, other) { return db.select().from(places).where(eq(places.room, id)).limit(1); }
export async function f10(db, id, n, other) { return db.select().from(missing).where(eq(missing.code, id)).limit(1); }
