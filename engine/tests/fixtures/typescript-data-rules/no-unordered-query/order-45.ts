import { alias, index, integer, pgTable, pgTableCreator, primaryKey, text, unique, uniqueIndex } from 'drizzle-orm/pg-core';
import { sqliteTable } from 'drizzle-orm/sqlite-core';
import { and, eq, inArray, isNotNull, isNull, ne, not, or, sql } from 'drizzle-orm';
const teams = pgTable('teams', { id: text('id').primaryKey(), slug: text('slug').notNull().unique(), name: text('name') });
const invites = pgTable('invites', {
  key: integer('key').primaryKey(),
  code: text('code').notNull().unique('invites_code'),
  teamId: text('team_id').references(() => teams.id),
  slot: integer('slot'),
  email: text('email'),
}, (t) => [uniqueIndex('invites_team_slot').on(t.teamId, t.slot), index('invites_email').on(t.email)]);
export async function f1(db, id, n, other) { return db.select().from(invites).innerJoin(teams, eq(teams.id, invites.teamId)).where(eq(invites.code, id)).limit(1); }
export async function f2(db, id, n, other) { return db.select().from(invites).leftJoin(teams, eq(teams.slug, invites.email)).where(eq(invites.code, id)).limit(1); }
export async function f3(db, id, n, other) { return db.select().from(invites).innerJoin(teams, eq(invites.teamId, teams.id)).where(and(eq(teams.slug, id), eq(invites.slot, n))).limit(1); }
export async function f4(db, id, n, other) { return db.select().from(teams).innerJoin(invites, eq(invites.teamId, teams.id)).where(eq(invites.code, id)).limit(1); }
export async function f5(db, id, n, other) { return db.select().from(invites).innerJoin(teams, eq(teams.name, invites.email)).where(eq(invites.code, id)).limit(1); }
export async function f6(db, id, n, other) { return db.select().from(invites).innerJoin(teams, eq(teams.id, invites.teamId)).where(eq(teams.slug, id)).limit(1); }
export async function f7(db, id, n, other) { return db.select().from(invites).leftJoin(teams, eq(teams.id, invites.teamId)).where(eq(teams.id, id)).limit(1); }
export async function f8(db, id, n, other) { return db.select().from(teams).leftJoin(invites, eq(invites.teamId, teams.id)).where(eq(invites.code, id)).limit(1); }
export async function f9(db, id, n, other) { return db.select().from(teams).innerJoin(invites, eq(invites.teamId, teams.id)).where(eq(teams.slug, id)).limit(1); }
export async function f10(db, id, n, other) { return db.select().from(teams).crossJoin(invites).where(eq(teams.slug, id)).limit(1); }
export async function f11(db, id, n, other) { return db.select().from(teams).innerJoin(invites, and(eq(teams.id, id), eq(invites.code, n))).rightJoin(other, eq(other.id, id)).limit(1); }
export async function f12(db, id, n, other) { return db.select().from(teams).innerJoin(invites, and(eq(teams.id, id), eq(invites.code, n))).fullJoin(other, eq(other.id, id)).limit(1); }
export async function f13(db, id, n, other) { return db.selectFrom("a").selectAll().innerJoin("b", "id", "a.b_id").where("a.id", "=", id).limit(1); }
