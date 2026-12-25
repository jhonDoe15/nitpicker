import { alias, index, integer, pgTable, pgTableCreator, primaryKey, text, unique, uniqueIndex } from 'drizzle-orm/pg-core';
import { sqliteTable } from 'drizzle-orm/sqlite-core';
import { and, eq, inArray, isNotNull, isNull, ne, not, or, sql } from 'drizzle-orm';
const seats1 = pgTable('seats1', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(isNull(t.deletedAt))]);
export async function f1(db, id, n, other) { return db.select().from(seats1).where(and(eq(seats1.team, id), isNull(seats1.deletedAt))).limit(1); }
const seats2 = pgTable('seats2', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`${t.deletedAt} IS NULL`)]);
export async function f2(db, id, n, other) { return db.select().from(seats2).where(and(eq(seats2.team, id), isNull(seats2.deletedAt))).limit(1); }
const seats3 = pgTable('seats3', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`deleted_at is null`)]);
export async function f3(db, id, n, other) { return db.select().from(seats3).where(and(eq(seats3.team, id), isNull(seats3.deletedAt))).limit(1); }
const seats4 = pgTable('seats4', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`("deleted_at" is null)`)]);
export async function f4(db, id, n, other) { return db.select().from(seats4).where(and(eq(seats4.team, id), sql`${seats4.deletedAt} is null`)).limit(1); }
const seats5 = pgTable('seats5', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(isNotNull(t.team))]);
export async function f5(db, id, n, other) { return db.select().from(seats5).where(and(eq(seats5.team, id), eq(seats5.slot, n))).limit(1); }
const seats6 = pgTable('seats6', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`${t.team} is not null`)]);
export async function f6(db, id, n, other) { return db.select().from(seats6).where(and(eq(seats6.team, id), eq(seats6.slot, n))).limit(1); }
const seats7 = pgTable('seats7', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(isNotNull(t.slot))]);
export async function f7(db, id, n, other) { return db.select().from(seats7).where(and(eq(seats7.team, id), isNotNull(seats7.slot))).limit(1); }
const seats8 = pgTable('seats8', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(isNotNull(t.status))]);
export async function f8(db, id, n, other) { return db.select().from(seats8).where(and(eq(seats8.team, id), inArray(seats8.status, ['a', 'b']))).limit(1); }
const seats9 = pgTable('seats9', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(eq(t.status, 'active'))]);
export async function f9(db, id, n, other) { return db.select().from(seats9).where(and(eq(seats9.team, id), eq(seats9.status, 'active'))).limit(1); }
const seats10 = pgTable('seats10', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`${t.status} = 'active'`)]);
export async function f10(db, id, n, other) { return db.select().from(seats10).where(and(eq(seats10.team, id), eq(seats10.status, 'active'))).limit(1); }
const seats11 = pgTable('seats11', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`(status = 'active'::text)`)]);
export async function f11(db, id, n, other) { return db.select().from(seats11).where(and(eq(seats11.team, id), eq(seats11.status, 'active'))).limit(1); }
const seats12 = pgTable('seats12', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`${t.status} = ${'active'}`)]);
export async function f12(db, id, n, other) { return db.select().from(seats12).where(and(eq(seats12.team, id), eq(seats12.status, 'active'))).limit(1); }
const seats13 = pgTable('seats13', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`${t.status} in ('open', 'active')`)]);
export async function f13(db, id, n, other) { return db.select().from(seats13).where(and(eq(seats13.team, id), eq(seats13.status, 'active'))).limit(1); }
const seats14 = pgTable('seats14', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`${t.status} in ('open', 'active')`)]);
export async function f14(db, id, n, other) { return db.select().from(seats14).where(and(eq(seats14.team, id), inArray(seats14.status, ['active', 'open']))).limit(1); }
const seats15 = pgTable('seats15', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(inArray(t.status, ['open', 'active']))]);
export async function f15(db, id, n, other) { return db.select().from(seats15).where(and(eq(seats15.team, id), eq(seats15.status, 'open'))).limit(1); }
const seats16 = pgTable('seats16', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`${t.on} = TRUE`)]);
export async function f16(db, id, n, other) { return db.select().from(seats16).where(and(eq(seats16.team, id), eq(seats16.on, true))).limit(1); }
const seats17 = pgTable('seats17', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`${t.on}`)]);
export async function f17(db, id, n, other) { return db.select().from(seats17).where(and(eq(seats17.team, id), eq(seats17.on, true))).limit(1); }
const seats18 = pgTable('seats18', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`${t.slot} = 1`)]);
export async function f18(db, id, n, other) { return db.select().from(seats18).where(and(eq(seats18.team, id), eq(seats18.slot, 1))).limit(1); }
const seats19 = pgTable('seats19', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(and(isNull(t.deletedAt), eq(t.status, 'active')))]);
export async function f19(db, id, n, other) { return db.select().from(seats19).where(and(eq(seats19.team, id), isNull(seats19.deletedAt), eq(seats19.status, 'active'))).limit(1); }
const seats20 = pgTable('seats20', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`${t.status} = 'active' AND ${t.deletedAt} IS NULL`)]);
export async function f20(db, id, n, other) { return db.select().from(seats20).where(and(eq(seats20.team, id), isNull(seats20.deletedAt), eq(seats20.status, 'active'))).limit(1); }
const seats21 = pgTable('seats21', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(isNull(t.deletedAt))]);
export async function f21(db, id, n, other) { return db.select().from(seats21).where(and(eq(seats21.team, id), eq(seats21.slot, n))).limit(1); }
const seats22 = pgTable('seats22', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(isNull(t.deletedAt))]);
export async function f22(db, id, n, other) { return db.select().from(seats22).where(and(eq(seats22.team, id), isNotNull(seats22.deletedAt))).limit(1); }
const seats23 = pgTable('seats23', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(isNull(t.deletedAt))]);
export async function f23(db, id, n, other) { return db.select().from(seats23).where(and(eq(seats23.team, id), eq(seats23.deletedAt, n))).limit(1); }
const seats24 = pgTable('seats24', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(isNotNull(t.deletedAt))]);
export async function f24(db, id, n, other) { return db.select().from(seats24).where(and(eq(seats24.team, id), isNull(seats24.deletedAt))).limit(1); }
const seats25 = pgTable('seats25', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(eq(t.status, 'active'))]);
export async function f25(db, id, n, other) { return db.select().from(seats25).where(and(eq(seats25.team, id), eq(seats25.status, 'open'))).limit(1); }
const seats26 = pgTable('seats26', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(eq(t.status, 'active'))]);
export async function f26(db, id, n, other) { return db.select().from(seats26).where(and(eq(seats26.team, id), eq(seats26.status, n))).limit(1); }
const seats27 = pgTable('seats27', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(eq(t.status, 'active'))]);
export async function f27(db, id, n, other) { return db.select().from(seats27).where(and(eq(seats27.team, id), isNotNull(seats27.status))).limit(1); }
const seats28 = pgTable('seats28', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(eq(t.status, 'active'))]);
export async function f28(db, id, n, other) { return db.select().from(seats28).where(and(eq(seats28.team, id), inArray(seats28.status, ['active', 'open']))).limit(1); }
const seats29 = pgTable('seats29', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(eq(t.status, 'active'))]);
export async function f29(db, id, n, other) { return db.select().from(seats29).where(and(eq(seats29.team, id), inArray(seats29.status, ['active', n]))).limit(1); }
const seats30 = pgTable('seats30', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(eq(t.status, ACTIVE))]);
export async function f30(db, id, n, other) { return db.select().from(seats30).where(and(eq(seats30.team, id), eq(seats30.status, 'active'))).limit(1); }
const seats31 = pgTable('seats31', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(ne(t.status, 'open'))]);
export async function f31(db, id, n, other) { return db.select().from(seats31).where(and(eq(seats31.team, id), eq(seats31.status, 'active'))).limit(1); }
const seats32 = pgTable('seats32', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`${t.status} != 'open'`)]);
export async function f32(db, id, n, other) { return db.select().from(seats32).where(and(eq(seats32.team, id), eq(seats32.status, 'active'))).limit(1); }
const seats33 = pgTable('seats33', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`${t.status} like 'a%'`)]);
export async function f33(db, id, n, other) { return db.select().from(seats33).where(and(eq(seats33.team, id), eq(seats33.status, 'active'))).limit(1); }
const seats34 = pgTable('seats34', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`${t.status} = 'active' or ${t.slot} = 1`)]);
export async function f34(db, id, n, other) { return db.select().from(seats34).where(and(eq(seats34.team, id), eq(seats34.status, 'active'))).limit(1); }
const seats35 = pgTable('seats35', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`${t.status} in ('open', upper)`)]);
export async function f35(db, id, n, other) { return db.select().from(seats35).where(and(eq(seats35.team, id), eq(seats35.status, 'open'))).limit(1); }
const seats36 = pgTable('seats36', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`${t.status} = ${t.slot}`)]);
export async function f36(db, id, n, other) { return db.select().from(seats36).where(and(eq(seats36.team, id), eq(seats36.status, 'open'))).limit(1); }
const seats37 = pgTable('seats37', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(sql`${t.status} = 'active' and ${t.slot} > 1`)]);
export async function f37(db, id, n, other) { return db.select().from(seats37).where(and(eq(seats37.team, id), eq(seats37.status, 'active'))).limit(1); }
const seats38 = pgTable('seats38', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(and(eq(t.status, 'active'), other(t.slot)))]);
export async function f38(db, id, n, other) { return db.select().from(seats38).where(and(eq(seats38.team, id), eq(seats38.status, 'active'))).limit(1); }
const seats39 = pgTable('seats39', { key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }, (t) => [uniqueIndex().on(t.team).where(or(eq(t.status, 'active'), isNull(t.slot)))]);
export async function f39(db, id, n, other) { return db.select().from(seats39).where(and(eq(seats39.team, id), eq(seats39.status, 'active'))).limit(1); }
