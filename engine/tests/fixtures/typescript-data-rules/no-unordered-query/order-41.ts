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
export async function f1(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, id)).limit(1); }
export async function f2(db, id, n, other) { return db.select().from(invites).where(eq(id, invites.code)).limit(1); }
export async function f3(db, id, n, other) { return db.select().from(invites).where(eq(invites.key, n)).limit(1); }
export async function f4(db, id, n, other) { return db.select().from(invites).where(and(eq(invites.teamId, id), eq(invites.slot, n))).limit(1); }
export async function f5(db, id, n, other) { return db.select().from(invites).where(and(eq(invites.slot, n), isNull(invites.email), and(eq(invites.teamId, id)))).limit(1); }
export async function f6(db, id, n, other) { return db.select().from(invites).where(and(eq(invites.code, id), n ? eq(invites.email, n) : undefined)).limit(1); }
export async function f7(db, id, n, other) { return db.select().from(invites).where(inArray(invites.code, [id])).limit(1); }
export async function f8(db, id, n, other) { return db.select().from(invites).where(sql`${invites.code} = ${id}`).limit(1); }
export async function f9(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, sql`lower(${id})`)).limit(1); }
export async function f10(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, String(other.code))).limit(1); }
export async function f11(db, id, n, other) { return db.select().from(invites).where(sql`${invites.slot} between 1 and 3 and ${invites.code} = ${id}`).limit(1); }
export async function f12(db, id, n, other) { return db.select().from(invites).where(sql`${invites.email} = '(' and ${invites.code} = ${id}`).limit(1); }
export async function f13(db, id, n, other) { return db.select().from(invites).where(sql`${invites.code} = ${id} and (${invites.slot} > 1 and ${invites.slot} < 4)`).limit(1); }
export async function f14(db, id, n, other) { return db.select().from(invites).where(and(sql`${invites.teamId} = ${id} AND ${invites.slot} = 4`)).limit(1); }
export async function f15(db, id, n, other) { return db.select().from(teams).where(eq(teams.slug, id)).limit(1).for("update"); }
export async function f16(db, id, n, other) { return db.select().from(invites).where(eq(invites.teamId, id)).limit(1); }
export async function f17(db, id, n, other) { return db.select().from(invites).where(eq(invites.email, id)).limit(1); }
export async function f18(db, id, n, other) { return db.select().from(invites).where(eq(teams.slug, id)).limit(1); }
export async function f19(db, id, n, other) { return db.select().from(invites).where(eq(invites.email, 'code')).limit(1); }
export async function f20(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, invites.email)).limit(1); }
export async function f21(db, id, n, other) { return db.select().from(invites).where(or(eq(invites.code, id), eq(invites.slot, n))).limit(1); }
export async function f22(db, id, n, other) { return db.select().from(invites).where(not(eq(invites.code, id))).limit(1); }
export async function f23(db, id, n, other) { return db.select().from(invites).where(isNull(invites.code)).limit(1); }
export async function f24(db, id, n, other) { return db.select().from(invites).where(isNotNull(invites.code)).limit(1); }
export async function f25(db, id, n, other) { return db.select().from(invites).where(inArray(invites.code, [id, n])).limit(1); }
export async function f26(db, id, n, other) { return db.select().from(invites).where(inArray(invites.code, [...id])).limit(1); }
export async function f27(db, id, n, other) { return db.select().from(invites).where(inArray(invites.code, id)).limit(1); }
export async function f28(db, id, n, other) { return db.select().from(invites).where(inArray(other, [id])).limit(1); }
export async function f29(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, sql`any(${id})`)).limit(1); }
export async function f30(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, sql<string>`SOME(${id})`)).limit(1); }
export async function f31(db, id, n, other) { return db.select().from(invites).where(sql`${invites.code} = ${sql`any(${id})`}`).limit(1); }
export async function f32(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, any(id))).limit(1); }
export async function f33(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, sql`${invites.email}`)).limit(1); }
export async function f34(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, lower(invites.email))).limit(1); }
export async function f35(db, id, n, other) { return db.select().from(invites).where(sql`not (${invites.slot} = 1 and ${invites.code} = ${id} and ${invites.email} = 'x')`).limit(1); }
export async function f36(db, id, n, other) { return db.select().from(invites).where(sql`exists (select 1 from m where m.a = 1 and ${invites.code} = ${id} and m.b = 2)`).limit(1); }
export async function f37(db, id, n, other) { return db.select().from(invites).where(sql`(${invites.email} = 'x' and ${invites.code} = ${id} and ${invites.slot} = 1) is not true`).limit(1); }
export async function f38(db, id, n, other) { return db.select().from(invites).where(sql`case when ${n} and ${invites.code} = ${id} and ${n} then true end`).limit(1); }
const codes = sql`any(${other})`;
export async function f39(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, codes)).limit(1); }
export async function f40(db, id, n, other) { return db.select().from(invites).where(inArray(invites.code, [id, , n])).limit(1); }
export async function f41(db, id, n, other) { return db.select().from(invites).where(isNull(other)).limit(1); }
export async function f42(db, id, n, other) { return db.select().from(invites).where(sql`${invites.code} = ${invites.email}`).limit(1); }
export async function f43(db, id, n, other) { return db.select().from(invites).where(sql`${invites.code} = ${id} or ${invites.slot} = 4`).limit(1); }
export async function f44(db, id, n, other) { return db.select().from(invites).where(sql`${invites.code} in (${id}, ${n})`).limit(1); }
export async function f45(db, id, n, other) { return db.select().from(invites).where(sql`${invites.code} <> ${id}`).limit(1); }
export async function f46(db, id, n, other) { return db.select().from(invites).where(sql`${other.code} = ${id}`).limit(1); }
export async function f47(db, id, n, other) { return db.select().from(invites).where(other`${invites.code} = ${id}`).limit(1); }
export async function f48(db, id, n, other) { return db.select().from(invites).where(and(eq(invites.teamId, id), inArray(invites.slot, [1, 2]))).limit(1); }
export async function f49(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, id)).limit(2); }
