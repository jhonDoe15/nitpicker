import { alias, index, integer, pgTable, primaryKey, text, unique, uniqueIndex } from 'drizzle-orm/pg-core';
import { and, eq, inArray, isNotNull, isNull, not, or, sql } from 'drizzle-orm';
const invites = pgTable('invites', { code: text('code').primaryKey(), email: text('email') });
const slots = pgTable('slots', { org: text('org'), slug: text('slug'), gone: integer('gone') },
  (t) => [unique('one').on(t.org, t.slug, t.gone).nullsNotDistinct()]);
const spots = pgTable('spots', { org: text('org'), gone: integer('gone') }, (t) => [unique('one').on(t.org, t.gone)]);
const schema = { invites, places: slots, made: pgTable('made', { code: text('code').unique() }) } as const;
const more = { ...schema, invites, ...other };
export async function f1(db, id, n, other) { return db.select().from(slots).where(and(eq(slots.org, id), eq(slots.slug, n), isNull(slots.gone))).limit(1); }
export async function f2(db, id, n, other) { return db.select().from(slots).where(and(eq(slots.org, id), eq(slots.slug, n), eq(slots.gone, 1))).limit(1); }
export async function f3(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, id)).limit(2); }
export async function f4(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, id)).limit(n); }
export async function f5(db, id, n, other) { return db.query.invites.findMany({ where: { id }, limit: 101 }); }
export async function f6(db, id, n, other) { return db.select().from(schema.invites).where(eq(schema.invites.code, id)).limit(1); }
export async function f7(db, id, n, other) { return db.select().from(schema.invites).where(eq(invites.code, id)).limit(1); }
export async function f8(db, id, n, other) { return db.select().from(schema.places).where(and(eq(slots.org, id), eq(slots.slug, n), isNull(slots.gone))).limit(1); }
export async function f9(db, id, n, other) { return db.select().from(slots).where(and(eq(slots.org, id), isNull(slots.gone))).limit(1); }
export async function f10(db, id, n, other) { return db.select().from(slots).where(and(eq(slots.org, id), eq(slots.slug, n))).limit(2); }
export async function f11(db, id, n, other) { return db.select().from(slots).where(and(eq(slots.org, id), eq(slots.slug, n), isNotNull(slots.gone))).limit(1); }
export async function f12(db, id, n, other) { return db.select().from(spots).where(and(eq(spots.org, id), isNull(spots.gone))).limit(1); }
export async function f13(db, id, n, other) { return db.select().from(invites).where(eq(invites.code, id)).limit(2).offset(1); }
export async function f14(db, id, n, other) { return db.select().from(schema.invites).where(eq(schema.invites.email, id)).limit(1); }
export async function f15(db, id, n, other) { return db.select().from(schema.invites).where(eq(schema.places.code, id)).limit(1); }
export async function f16(db, id, n, other) { return db.select().from(schema.places).where(eq(schema.places.org, id)).limit(1); }
export async function f17(db, id, n, other) { return db.select().from(schema.made).where(eq(schema.made.code, id)).limit(1); }
export async function f18(db, id, n, other) { return db.select().from(schema.none).where(eq(schema.none.code, id)).limit(1); }
export async function f19(db, id, n, other) { return db.select().from(more.invites).where(eq(more.invites.code, id)).limit(1); }
