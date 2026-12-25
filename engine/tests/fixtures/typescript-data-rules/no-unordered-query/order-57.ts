import { alias, integer, pgTable, text, uniqueIndex } from 'drizzle-orm/pg-core';
import { and, eq, inArray, isNotNull, isNull, ne, notInArray, or, sql } from 'drizzle-orm';
const invites = pgTable('invites', {
  key: integer('key').primaryKey(),
  code: text('code').notNull().unique(),
  teamId: text('team_id'),
  slot: integer('slot'),
  email: text('email'),
}, (t) => [uniqueIndex('invites_team_slot').on(t.teamId, t.slot)]);
const teams = pgTable('teams', { id: text('id').primaryKey(), name: text('name') });
export async function f1(db, id, n, other) { return db.select({ id: teams.id }).from(teams).leftJoin(invites, eq(invites.teamId, teams.id)).where(eq(teams.id, id)).groupBy(teams.id).limit(1); }
export async function f2(db, id, n, other) { return db.select({ id: teams.id }).from(teams).leftJoin(invites, eq(invites.teamId, teams.id)).where(eq(teams.id, id)).groupBy(teams.id, teams.name).limit(1); }
export async function f3(db, id, n, other) { return db.select({ id: teams.id }).from(teams).leftJoin(invites, eq(invites.teamId, teams.id)).where(eq(invites.teamId, id)).groupBy(invites.teamId).limit(1); }
export async function f4(db, id, n, other) { return db.select({ id: teams.id }).from(invites).where(eq(invites.teamId, id)).groupBy(invites.teamId).limit(1); }
export async function f5(db, id, n, other) { return db.select({ id: teams.id }).from(teams).innerJoin(invites, eq(invites.email, id)).groupBy(invites.email).limit(1); }
export async function f6(db, id, n, other) { return db.select({ id: teams.id }).from(teams).innerJoin(invites, eq(invites.code, id)).groupBy(invites.code).limit(1); }
export async function f7(db, id, n, other) { return db.select({ id: teams.id }).from(teams).leftJoin(invites, eq(invites.teamId, teams.id)).where(eq(teams.id, id)).groupBy().limit(1); }
export async function f8(db, id, n, other) { return db.select({ id: teams.id }).from(teams).leftJoin(invites, eq(invites.teamId, teams.id)).where(eq(teams.id, id)).groupBy(teams.id, invites.slot).limit(1); }
export async function f9(db, id, n, other) { return db.select({ id: teams.id }).from(teams).leftJoin(invites, eq(invites.teamId, teams.id)).where(eq(teams.id, id)).groupBy(other.id).limit(1); }
export async function f10(db, id, n, other) { return db.select({ id: teams.id }).from(teams).leftJoin(invites, eq(invites.teamId, teams.id)).where(eq(teams.id, id)).groupBy(teams[n]).limit(1); }
export async function f11(db, id, n, other) { return db.select({ id: teams.id }).from(teams).leftJoin(invites, eq(invites.teamId, teams.id)).where(eq(teams.id, id)).groupBy(sql`1`).limit(1); }
export async function f12(db, id, n, other) { return db.select({ id: teams.id }).from(invites).where(eq(invites.teamId, id)).groupBy(invites.slot).limit(1); }
export async function f13(db, id, n, other) { return db.select({ id: teams.id }).from(invites).where(isNull(invites.slot)).groupBy(invites.slot).limit(1); }
export async function f14(db, id, n, other) { return db.select({ id: teams.id }).from(teams).leftJoin(invites, eq(invites.email, id)).groupBy(invites.email).limit(1); }
export async function f15(db, id, n, other) { return db.select({ id: teams.id }).from(teams).leftJoin(invites, eq(invites.code, id)).groupBy(invites.code).limit(1); }
export async function f16(db, id, n, other) { return db.select({ id: teams.id }).from(teams).leftJoin(invites, and(eq(invites.teamId, teams.id), eq(invites.slot, 1))).groupBy(invites.slot).limit(1); }
