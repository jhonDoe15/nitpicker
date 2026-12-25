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
export async function f1(db, id, n, other) {
const own = (id) => ({ id });
const orNone = (value) => value ?? undefined;
return db.query.invites.findMany({ where: own(id), limit: 1 }); }
export async function f2(db, id, n, other) {
const own = (id) => ({ id });
const orNone = (value) => value ?? undefined;
return db.query.invites.findMany({ where: own(id ?? 1), limit: 1 }); }
export async function f3(db, id, n, other) { return db.query.invites.findMany({ where: { id: n ? id : 1 }, limit: 1 }); }
export async function f4(db, id, n, other) {
const own = (id) => ({ id });
const orNone = (value) => value ?? undefined;
return db.query.invites.findMany({ where: own(undefined), limit: 1 }); }
export async function f5(db, id, n, other) {
const own = (id) => ({ id });
const orNone = (value) => value ?? undefined;
return db.query.invites.findMany({ where: own(n ? id : null), limit: 1 }); }
export async function f6(db, id, n, other) {
const own = (id) => ({ id });
const orNone = (value) => value ?? undefined;
return db.query.invites.findMany({ where: { id: orNone(id) }, limit: 1 }); }
export async function f7(db, id, n, other) { return db.query.invites.findMany({ where: { id: null }, limit: 1 }); }
export async function f8(db, id, n, other) { return db.query.invites.findMany({ where: { id: n && undefined }, limit: 1 }); }
