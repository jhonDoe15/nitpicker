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
const inSlot = (team, slot) => and(eq(invites.teamId, team), eq(invites.slot, slot));
return db.select().from(invites).where(inSlot(id, n)).limit(1); }
export async function f2(db, id, n, other) {
const inSlot = (team, slot) => and(eq(invites.teamId, team), eq(invites.slot, slot));
return db.select().from(invites).where(and(inSlot(id, n), isNull(invites.email))).limit(1); }
export async function f3(db, id, n, other) {
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(byCode(id)).limit(1); }
export async function f4(db, id, n, other) {
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(byCode(String(other.code))).limit(1); }
export async function f5(db, id, n, other) {
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(byCode()).limit(1); }
export async function f6(db, id, n, other) {
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(byCode?.(id)).limit(1); }
export async function f7(db, id, n, other) {
const same = (column, value) => eq(column, value);
return db.select().from(invites).where(same(invites.code, id)).limit(1); }
export async function f8(db, id, n, other) {
const same = (column, value) => eq(column, value);
return db.select().from(invites).where(and(same(invites.teamId, id), same(invites.slot, n))).limit(1); }
export async function f9(db, id, n, other) {
const byCode = (table, code) => eq(table.code, code);
return db.select().from(invites).where(byCode(invites, id)).limit(1); }
export async function f10(db, id, n, other) {
const byCode = (table, code) => eq(table.code, code);
return db.select().from(invites).where(byCode(invites as any, id)).limit(1); }
export async function f11(db, id, n, other) {
const byCode = ({ code }) => eq(invites.code, code);
return db.select().from(invites).where(byCode({ code: id })).limit(1); }
export async function f12(db, id, n, other) {
const byCode = ({ code: text = "a" }) => eq(invites.code, text);
return db.select().from(invites).where(byCode({ code: id })).limit(1); }
export async function f13(db, id, n, other) {
const byCode = ({ code }) => eq(invites.code, code);
return db.select().from(invites).where(byCode(other)).limit(1); }
export async function f14(db, id, n, other) {
const byCode = ({ code }) => eq(invites.code, code);
return db.select().from(invites).where(byCode({ ...other, [n]: 1 })).limit(1); }
export async function f15(db, id, n, other) {
const byCode = (keys) => eq(invites.code, keys.code);
return db.select().from(invites).where(byCode({ code: id })).limit(1); }
export async function f16(db, id, n, other) {
const byCode = (keys) => eq(invites.code, keys.code);
return db.select().from(invites).where(byCode({ ...other })).limit(1); }
export async function f17(db, id, n, other) {
const byCode = (code = "a") => eq(invites.code, code);
return db.select().from(invites).where(byCode(id)).limit(1); }
export async function f18(db, id, n, other) {
const byCode = (...codes) => eq(invites.code, codes[0]);
return db.select().from(invites).where(byCode(id)).limit(1); }
export async function f19(db, id, n, other) {
const byCode = (code) => sql`${invites.code} = ${code}`;
return db.select().from(invites).where(byCode(id)).limit(1); }
export async function f20(db, id, n, other) {
function byCode(code) { return eq(invites.code, code); }
const a1 = (v) => byCode(v);
const a2 = (v) => a1(v);
const a3 = (v) => a2(v);
return db.select().from(invites).where(a3(id)).limit(1); }
export async function f21(db, id, n, other) {
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).innerJoin(teams, eq(teams.id, invites.teamId)).where(byCode(id)).limit(1); }
export async function f22(db, id, n, other) {
const own = (code, team) => and(eq(invites.code, code), eq(teams.id, team));
return db.select().from(invites).innerJoin(teams, eq(teams.id, invites.teamId)).where(own(id, n)).limit(1); }
export async function f23(db, id, n, other) {
const own = (id) => ({ id });
return db.query.invites.findMany({ where: own(id), limit: 1 }); }
export async function f24(db, id, n, other) {
const team = (id) => eq(invites.teamId, id);
return db.select().from(invites).where(team(id)).limit(1); }
export async function f25(db, id, n, other) {
const any = (id, slot) => or(eq(invites.code, id), eq(invites.slot, slot));
return db.select().from(invites).where(any(id, n)).limit(1); }
export async function f26(db, id, n, other) {
const byCode = (table, code) => eq(table.code, code);
return db.select().from(invites).where(byCode(teams, id)).limit(1); }
export async function f27(db, id, n, other) {
const loop = (id) => and(loop(id), eq(invites.slot, id));
return db.select().from(invites).where(loop(id)).limit(1); }
export async function f28(db, id, n, other) {
const mine = (id) => [eq(invites.code, id)];
return db.select().from(invites).where(and(...mine(id))).limit(1); }
export async function f29(db, id, n, other) {
const byCode = "code";
return db.select().from(invites).where(byCode(id)).limit(1); }
export async function f30(db, id, n, other) {
let byCode = (code) => eq(invites.code, code);
return db.select().from(invites).where(byCode(id)).limit(1); }
export async function f31(db, id, n, other) {
const own = { code: (code) => eq(invites.code, code) };
return db.select().from(invites).where(own.code(id)).limit(1); }
export async function f32(db, id, n, other) {
function byCode(code) { log(code); return eq(invites.code, code); }
return db.select().from(invites).where(byCode(id)).limit(1); }
export async function f33(db, id, n, other) {
function none() {}
return db.select().from(invites).where(none(id)).limit(1); }
export async function f34(db, id, n, other) {
function byCode(code) { return eq(invites.code, code); }
const a1 = (v) => byCode(v);
const a2 = (v) => a1(v);
const a3 = (v) => a2(v);
const a4 = (v) => a3(v);
return db.select().from(invites).where(a4(id)).limit(1); }
export async function f35(db, id, n, other) {
const same = (column, value) => eq(column, value);
return db.select().from(invites).where(same(invites.code, invites.email)).limit(1); }
export async function f36(db, id, n, other) {
const same = (column, value) => eq(column, value);
return db.select().from(invites).where(same("code", id)).limit(1); }
export async function f37(db, id, n, other) {
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(byCode(invites.email)).limit(1); }
export async function f38(db, id, n, other) {
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(byCode([id, n])).limit(1); }
export async function f39(db, id, n, other) {
const byCode = (code = "a") => eq(invites.code, code);
return db.select().from(invites).where(byCode(invites.email)).limit(1); }
export async function f40(db, id, n, other) {
const byCode = ({ code }) => eq(invites.code, code);
return db.select().from(invites).where(byCode({ code: invites.email })).limit(1); }
export async function f41(db, id, n, other) {
const byCode = ({ code = 1 }) => eq(invites.code, code);
return db.select().from(invites).where(byCode({ code: invites.email })).limit(1); }
export async function f42(db, id, n, other) {
const byCode = (keys) => eq(invites.code, keys.code);
return db.select().from(invites).where(byCode({ code: invites.email })).limit(1); }
export async function f43(db, id, n, other) {
const byCode = (code) => sql`${invites.code} = ${code}`;
return db.select().from(invites).where(byCode(invites.email)).limit(1); }
export async function f44(db, id, n, other) {
const mine = (code) => eq(invites.slot, code);
return db.select().from(invites).where(mine({ code: id })).limit(1); }
export async function f45(db, id, n, other) {
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).innerJoin(teams, eq(teams.id, invites.teamId)).where(byCode(teams.name)).limit(1); }
export async function f46(db, id, n, other) {
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).innerJoin(rowsOf(teams), eq(1, 1)).where(byCode(id)).limit(1); }
