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
const { code } = invites;
return db.select().from(invites).where(eq(code, id)).limit(1); }
export async function f2(db, id, n, other) {
const { code: wanted } = invites;
return db.select().from(invites).where(and(eq(wanted, id), isNull(invites.slot))).limit(1); }
export async function f3(db, id, n, other) {
const { teamId, slot } = invites;
return db.select().from(invites).where(and(eq(teamId, id), eq(slot, n))).limit(1); }
export async function f4(db, id, n, other) {
const { email } = invites;
return db.select().from(invites).where(eq(email, id)).limit(1); }
export async function f5(db, id, n, other) {
const { email } = invites;
return db.select().from(invites).where(eq(invites.code, email)).limit(1); }
export async function f6(db, id, n, other) {
const { code } = teams;
return db.select().from(invites).where(eq(code, id)).limit(1); }
export async function f7(db, id, n, other) {
const { ...code } = invites;
return db.select().from(invites).where(eq(code, id)).limit(1); }
export async function f8(db, id, n, other) {
let code;
return db.select().from(invites).where(eq(code, id)).limit(1); }
export async function f9(db, id, n, other) { return db.query.invites.findMany({ where: ({ slug }, { eq }) => eq(slug, id), limit: 1 }); }
export async function f10(db, id, n, other) {
const { id: key } = other;
return db.query.invites.findMany({ where: eq(invites.slug, key), limit: 1 }); }
