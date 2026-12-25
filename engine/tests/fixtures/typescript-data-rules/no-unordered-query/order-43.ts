import { alias, index, integer, pgTable, pgTableCreator, primaryKey, text, unique, uniqueIndex } from 'drizzle-orm/pg-core';
import { sqliteTable } from 'drizzle-orm/sqlite-core';
import { and, eq, inArray, isNotNull, isNull, ne, not, or, sql } from 'drizzle-orm';
const seats1 = pgTable('seats1', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => ({ pair: unique("pair").on(t.team, t.slot) }));
export async function f1(db, id, n, other) { return db.select().from(seats1).where(and(eq(seats1.team, id), eq(seats1.slot, n))).limit(1); }
const seats2 = pgTable('seats2', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, ({ team, slot }) => [unique().on(team, slot)]);
export async function f2(db, id, n, other) { return db.select().from(seats2).where(and(eq(seats2.team, id), eq(seats2.slot, n))).limit(1); }
const seats3 = pgTable('seats3', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => { return [unique().on(t.team, t.slot).nullsNotDistinct()]; });
export async function f3(db, id, n, other) { return db.select().from(seats3).where(and(eq(seats3.team, id), eq(seats3.slot, n))).limit(1); }
const seats4 = pgTable('seats4', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [primaryKey({ columns: [t.team, t.slot] })]);
export async function f4(db, id, n, other) { return db.select().from(seats4).where(and(eq(seats4.team, id), eq(seats4.slot, n))).limit(1); }
const seats5 = pgTable('seats5', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [primaryKey(t.team, t.slot)]);
export async function f5(db, id, n, other) { return db.select().from(seats5).where(and(eq(seats5.team, id), eq(seats5.slot, n))).limit(1); }
const seats6 = pgTable('seats6', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => ({ pk: primaryKey({ name: "pk", columns: [t.slot, t.team] }) }));
export async function f6(db, id, n, other) { return db.select().from(seats6).where(and(eq(seats6.team, id), eq(seats6.slot, n))).limit(1); }
const seats7 = pgTable('seats7', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().using("btree", t.team.asc().nullsLast().op("text_ops"), t.slot.desc())]);
export async function f7(db, id, n, other) { return db.select().from(seats7).where(and(eq(seats7.team, id), eq(seats7.slot, n))).limit(1); }
const seats8 = sqliteTable('seats8', { team_code: text().unique() });
export async function f8(db, id, n, other) { return db.select().from(seats8).where(eq(seats8.team_code, id)).limit(1); }
const table9 = pgTableCreator((name) => name); const seats9 = table9('seats9', (c) => ({ code: c.text().unique() }));
export async function f9(db, id, n, other) { return db.select().from(seats9).where(eq(seats9.code, id)).limit(1); }
const teams = pgTable('teams', { id: text('id').primaryKey(), slug: text('slug').notNull().unique(), name: text('name') });
const invites = pgTable('invites', {
  key: integer('key').primaryKey(),
  code: text('code').notNull().unique('invites_code'),
  teamId: text('team_id').references(() => teams.id),
  slot: integer('slot'),
  email: text('email'),
}, (t) => [uniqueIndex('invites_team_slot').on(t.teamId, t.slot), index('invites_email').on(t.email)]);
const own10 = alias(invites, 'own10');
export async function f10(db, id, n, other) { return db.select().from(own10).where(and(eq(own10.teamId, id), eq(own10.slot, n))).limit(1); }
const seats11 = pgTable('seats11', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [index().on(t.team, t.slot)]);
export async function f11(db, id, n, other) { return db.select().from(seats11).where(and(eq(seats11.team, id), eq(seats11.slot, n))).limit(1); }
const seats12 = pgTable('seats12', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [unique().on(t.team, t.slot, t.status)]);
export async function f12(db, id, n, other) { return db.select().from(seats12).where(and(eq(seats12.team, id), eq(seats12.slot, n))).limit(1); }
const seats13 = pgTable('seats13', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(lower(t.team), t.slot)]);
export async function f13(db, id, n, other) { return db.select().from(seats13).where(and(eq(seats13.team, id), eq(seats13.slot, n))).limit(1); }
const seats14 = pgTable('seats14', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(sql`lower(${t.team})`, t.slot)]);
export async function f14(db, id, n, other) { return db.select().from(seats14).where(and(eq(seats14.team, id), eq(seats14.slot, n))).limit(1); }
const seats15 = pgTable('seats15', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex()]);
export async function f15(db, id, n, other) { return db.select().from(seats15).where(and(eq(seats15.team, id), eq(seats15.slot, n))).limit(1); }
const seats16 = pgTable('seats16', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [other]);
export async function f16(db, id, n, other) { return db.select().from(seats16).where(and(eq(seats16.team, id), eq(seats16.slot, n))).limit(1); }
const seats17 = pgTable('seats17', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [primaryKey({ name: "pk" })]);
export async function f17(db, id, n, other) { return db.select().from(seats17).where(and(eq(seats17.team, id), eq(seats17.slot, n))).limit(1); }
const seats18 = pgTable('seats18', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, other);
export async function f18(db, id, n, other) { return db.select().from(seats18).where(and(eq(seats18.team, id), eq(seats18.slot, n))).limit(1); }
const seats19 = pgTable('seats19', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => { const keys = [unique().on(t.team, t.slot)]; return keys; });
export async function f19(db, id, n, other) { return db.select().from(seats19).where(and(eq(seats19.team, id), eq(seats19.slot, n))).limit(1); }
const seats20 = pgTable('seats20', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => ({ ...other, slot: index().on(t.slot) }));
export async function f20(db, id, n, other) { return db.select().from(seats20).where(and(eq(seats20.team, id), eq(seats20.slot, n))).limit(1); }
const own21 = other(invites, 'own21');
export async function f21(db, id, n, other) { return db.select().from(own21).where(eq(own21.code, id)).limit(1); }
let own22 = pgTable('own22', { code: text().unique() });
export async function f22(db, id, n, other) { return db.select().from(own22).where(eq(own22.code, id)).limit(1); }
