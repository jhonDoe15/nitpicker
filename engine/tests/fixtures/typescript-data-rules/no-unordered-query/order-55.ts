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
export async function f1(db, id, n, other) { return db.select().from(invites).where(n ? eq(invites.code, id) : eq(invites.key, id)).limit(1); }
export async function f2(db, id, n, other) { return db.select().from(invites).where(n ? eq(invites.code, id) : and(eq(invites.code, id), isNull(invites.email))).limit(1); }
export async function f3(db, id, n, other) { return db.select().from(invites).where(and(eq(invites.code, id), n ? eq(invites.slot, n) : undefined)).limit(1); }
export async function f4(db, id, n, other) { return db.select().from(invites).where(and(eq(invites.code, id), n && eq(invites.slot, n))).limit(1); }
export async function f5(db, id, n, other) { return db.select().from(invites).where(and(eq(invites.teamId, id), n ? eq(invites.slot, n) : eq(invites.slot, 1))).limit(1); }
export async function f6(db, id, n, other) { return db.select().from(invites).where(n ? eq(invites.code, id) : other ? eq(invites.key, id) : inArray(invites.key, [1])).limit(1); }
export async function f7(db, id, n, other) { return db.select().from(invites).where(and(n ? eq(invites.teamId, id) : eq(invites.code, id), n ? eq(invites.slot, n) : undefined)).limit(1); }
export async function f8(db, id, n, other) { return db.select().from(invites).where(and(...(n ? [eq(invites.code, id)] : [eq(invites.key, id)]))).limit(1); }
export async function f9(db, id, n, other) { return db.select().from(invites).where(and(eq(invites.code, id), ...(n ? [eq(invites.slot, n)] : []))).limit(1); }
export async function f10(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, n ? id : other)).limit(1); }
export async function f11(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, id ?? other)).limit(1); }
export async function f12(db, id, n, other) { return db.select().from(invites).where(and(eq(invites.code, id), other.a0 && eq(invites.slot, 1),other.a1 && eq(invites.slot, 1),other.a2 && eq(invites.slot, 1),other.a3 && eq(invites.slot, 1),other.a4 && eq(invites.slot, 1),other.a5 && eq(invites.slot, 1))).limit(1); }
export async function f13(db, id, n, other) {
const either = (own, id) => (own ? eq(invites.code, id) : eq(invites.key, id));
return db.select().from(invites).where(either(n, id)).limit(1); }
export async function f14(db, id, n, other) {
const own = other ? eq(invites.code, 1) : eq(invites.key, 1);
return db.select().from(invites).where(own).limit(1); }
export async function f15(db, id, n, other) { return db.query.invites.findMany({ where: n ? { id } : { id: 4, n }, limit: 1 }); }
export async function f16(db, id, n, other) { return db.select().from(invites).where(n ? eq(invites.code, id) : undefined).limit(1); }
export async function f17(db, id, n, other) { return db.select().from(invites).where(n && eq(invites.code, id)).limit(1); }
export async function f18(db, id, n, other) { return db.select().from(invites).where(n || eq(invites.code, id)).limit(1); }
export async function f19(db, id, n, other) { return db.select().from(invites).where(n ? eq(invites.code, id) : eq(invites.teamId, id)).limit(1); }
export async function f20(db, id, n, other) { return db.select().from(invites).where(n ? eq(invites.teamId, id) : eq(invites.code, id)).limit(1); }
export async function f21(db, id, n, other) { return db.select().from(invites).where(and(eq(invites.teamId, id), n ? eq(invites.slot, n) : isNull(invites.slot))).limit(1); }
export async function f22(db, id, n, other) { return db.select().from(invites).where(and(eq(invites.teamId, id), n && eq(invites.slot, n))).limit(1); }
export async function f23(db, id, n, other) { return db.select().from(invites).where(and(n ? eq(invites.teamId, id) : eq(invites.code, id), n ? undefined : eq(invites.slot, n))).limit(1); }
export async function f24(db, id, n, other) { return db.select().from(invites).where(and(...(n ? [eq(invites.code, id)] : []))).limit(1); }
export async function f25(db, id, n, other) { return db.select().from(invites).where(and(...(n && [eq(invites.code, id)]))).limit(1); }
export async function f26(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, n ? id : invites.email)).limit(1); }
export async function f27(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, n ?? invites.email)).limit(1); }
export async function f28(db, id, n, other) { return db.select().from(invites).where(and(eq(invites.teamId, id), other.a0 ? eq(invites.slot, 1) : undefined,other.a1 ? eq(invites.slot, 1) : undefined,other.a2 ? eq(invites.slot, 1) : undefined,other.a3 ? eq(invites.slot, 1) : undefined,other.a4 ? eq(invites.slot, 1) : undefined,other.a5 ? eq(invites.slot, 1) : undefined)).limit(1); }
export async function f29(db, id, n, other) { return db.select().from(invites).where(and(other.a0 ? undefined : eq(invites.email, 1),other.a1 ? undefined : eq(invites.email, 1),other.a2 ? undefined : eq(invites.email, 1),other.a3 ? undefined : eq(invites.email, 1),other.a4 ? undefined : eq(invites.email, 1),other.a5 ? undefined : eq(invites.email, 1), n ? eq(invites.code, id) : eq(invites.key, n))).limit(1); }
export async function f30(db, id, n, other) {
const picked = (own, id) => (own ? eq(invites.code, id) : eq(invites.teamId, id));
return db.select().from(invites).where(picked(n, id)).limit(1); }
export async function f31(db, id, n, other) {
const picked = (own, id) => (own ? eq(invites.code, id) : eq(invites.teamId, id));
return db.select().from(invites).where(and(picked(true, id), picked(false, id))).limit(1); }
export async function f32(db, id, n, other) { return db.query.invites.findMany({ where: n ? { id } : { n }, limit: 1 }); }
