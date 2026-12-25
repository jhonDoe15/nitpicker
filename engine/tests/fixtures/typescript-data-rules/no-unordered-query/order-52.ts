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
const byCode = (code = 1) => eq(invites.code, code);
return db.select().from(invites).where(byCode()).limit(1); }
export async function f2(db, id, n, other) {
const byCode = ({ code = 1 }) => eq(invites.code, code);
return db.select().from(invites).where(byCode({})).limit(1); }
export async function f3(db, id, n, other) {
const byCode = ({ code = 1 }) => eq(invites.code, code);
return db.select().from(invites).where(byCode(other)).limit(1); }
export async function f4(db, id, n, other) {
const byCode = ({ code = 1 } = {}) => eq(invites.code, code);
return db.select().from(invites).where(byCode()).limit(1); }
export async function f5(db, id, n, other) {
const byCode = ({ email }) => eq(invites.code, email);
return db.select().from(invites).where(byCode({ email: 1 })).limit(1); }
export async function f6(db, id, n, other) {
const byCode = ({ email, code }) => eq(invites.code, code);
return db.select().from(invites).where(byCode({ ...invites, code: id })).limit(1); }
export async function f7(db, id, n, other) {
const byCode = ({ input: { code } }) => eq(invites.code, code);
return db.select().from(invites).where(byCode({ input: { code: id } })).limit(1); }
export async function f8(db, id, n, other) {
const byCode = ({ input: { code } }) => eq(invites.code, code);
return db.select().from(invites).where(byCode(other)).limit(1); }
export async function f9(db, id, n, other) {
const byCode = ({ code: column }) => eq(column, 1);
return db.select().from(invites).where(byCode(invites)).limit(1); }
export async function f10(db, id, n, other) {
const byCode = ({ a, ...rest }) => eq(invites.code, rest.code);
return db.select().from(invites).where(byCode(other)).limit(1); }
export async function f11(db, id, n, other) {
const byCode = ([, code]) => eq(invites.code, code);
return db.select().from(invites).where(byCode([id, n])).limit(1); }
export async function f12(db, id, n, other) {
const byCode = (first, ...codes) => eq(invites.code, codes[0]);
return db.select().from(invites).where(byCode(invites, id)).limit(1); }
export async function f13(db, id, n, other) {
const byCode = (code) => eq(invites.code, code);
return db.select().from(invites).where(byCode(...n)).limit(1); }
export async function f14(db, id, n, other) {
const byCode = (code, email) => eq(invites.code, code);
return db.select().from(invites).where(byCode(id, ...[invites.email])).limit(1); }
export async function f15(db, id, n, other) {
const byCode = ([first, ...codes]) => eq(invites.code, codes[0]);
return db.select().from(invites).where(byCode(other)).limit(1); }
export async function f16(db, id, n, other) {
const KEY = makeKey(base);
return db.select().from(invites).where(eq(invites.code, hash(KEY, KEY))).limit(1); }
export async function f17(db, id, n, other) {
const wrap = (v) => sql`any(${v})`;
const emailOf = () => invites.email;
const same = (v) => v;
const both = (v) => [v, 1];
const hash = (v) => makeHash('x').update(v).digest('hex');
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(byCode(same(id))).limit(1); }
export async function f18(db, id, n, other) {
const wrap = (v) => sql`any(${v})`;
const emailOf = () => invites.email;
const same = (v) => v;
const both = (v) => [v, 1];
const hash = (v) => makeHash('x').update(v).digest('hex');
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(byCode(hash(id))).limit(1); }
export async function f19(db, id, n, other) {
const wrap = (v) => sql`any(${v})`;
const emailOf = () => invites.email;
const same = (v) => v;
const both = (v) => [v, 1];
const hash = (v) => makeHash('x').update(v).digest('hex');
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(eq(invites.code, hash(same(id)))).limit(1); }
export async function f20(db, id, n, other) {
const wrap = (v) => sql`any(${v})`;
const emailOf = () => invites.email;
const same = (v) => v;
const both = (v) => [v, 1];
const hash = (v) => makeHash('x').update(v).digest('hex');
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(eq(invites.code, unknown(id))).limit(1); }
export async function f21(db, id, n, other) {
const byCode = (code = invites.email) => eq(invites.code, code);
return db.select().from(invites).where(byCode()).limit(1); }
export async function f22(db, id, n, other) {
const byCode = ({ code = invites.email }) => eq(invites.code, code);
return db.select().from(invites).where(byCode({})).limit(1); }
export async function f23(db, id, n, other) {
const byCode = ({ code = invites.email }) => eq(invites.code, code);
return db.select().from(invites).where(byCode(other)).limit(1); }
export async function f24(db, id, n, other) {
const byCode = ({ email }) => eq(invites.code, email);
return db.select().from(invites).where(byCode(invites)).limit(1); }
export async function f25(db, id, n, other) {
const byCode = ({ email }) => eq(invites.code, email);
return db.select().from(invites).where(byCode({ ...invites })).limit(1); }
export async function f26(db, id, n, other) {
const byCode = ({ email }) => eq(invites.code, email);
return db.select().from(invites).where(byCode({ email: id, [n]: invites.email })).limit(1); }
export async function f27(db, id, n, other) {
const byCode = ({ a, ...rest }) => eq(invites.code, rest.email);
return db.select().from(invites).where(byCode(invites)).limit(1); }
export async function f28(db, id, n, other) {
const byCode = ({ all: { email } }) => eq(invites.code, email);
return db.select().from(invites).where(byCode({ all: invites })).limit(1); }
export async function f29(db, id, n, other) {
const byCode = ([code]) => eq(invites.code, code);
return db.select().from(invites).where(byCode([invites.email])).limit(1); }
export async function f30(db, id, n, other) {
const byCode = (...codes) => eq(invites.code, codes[0]);
return db.select().from(invites).where(byCode(invites.email)).limit(1); }
export async function f31(db, id, n, other) {
const byCode = (...[code]) => eq(invites.code, code);
return db.select().from(invites).where(byCode(invites.email)).limit(1); }
export async function f32(db, id, n, other) {
const byCode = (...all) => eq(invites.code, all[0].email);
return db.select().from(invites).where(byCode(invites)).limit(1); }
export async function f33(db, id, n, other) {
const byCode = (code) => eq(invites.code, code);
return db.select().from(invites).where(byCode(...[invites.email])).limit(1); }
export async function f34(db, id, n, other) {
const wrap = (v) => sql`any(${v})`;
const emailOf = () => invites.email;
const same = (v) => v;
const both = (v) => [v, 1];
const hash = (v) => makeHash('x').update(v).digest('hex');
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(byCode(wrap(id))).limit(1); }
export async function f35(db, id, n, other) {
const wrap = (v) => sql`any(${v})`;
const emailOf = () => invites.email;
const same = (v) => v;
const both = (v) => [v, 1];
const hash = (v) => makeHash('x').update(v).digest('hex');
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(byCode(emailOf())).limit(1); }
export async function f36(db, id, n, other) {
const wrap = (v) => sql`any(${v})`;
const emailOf = () => invites.email;
const same = (v) => v;
const both = (v) => [v, 1];
const hash = (v) => makeHash('x').update(v).digest('hex');
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(byCode(same(invites.email))).limit(1); }
export async function f37(db, id, n, other) {
const wrap = (v) => sql`any(${v})`;
const emailOf = () => invites.email;
const same = (v) => v;
const both = (v) => [v, 1];
const hash = (v) => makeHash('x').update(v).digest('hex');
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(byCode(both(id))).limit(1); }
export async function f38(db, id, n, other) {
const wrap = (v) => sql`any(${v})`;
const emailOf = () => invites.email;
const same = (v) => v;
const both = (v) => [v, 1];
const hash = (v) => makeHash('x').update(v).digest('hex');
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(byCode(hash(invites.email))).limit(1); }
export async function f39(db, id, n, other) {
const wrap = (v) => sql`any(${v})`;
const emailOf = () => invites.email;
const same = (v) => v;
const both = (v) => [v, 1];
const hash = (v) => makeHash('x').update(v).digest('hex');
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(eq(invites.code, wrap(id))).limit(1); }
export async function f40(db, id, n, other) {
const wrap = (v) => sql`any(${v})`;
const emailOf = () => invites.email;
const same = (v) => v;
const both = (v) => [v, 1];
const hash = (v) => makeHash('x').update(v).digest('hex');
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(eq(invites.code, emailOf())).limit(1); }
export async function f41(db, id, n, other) {
const wrap = (v) => sql`any(${v})`;
const emailOf = () => invites.email;
const same = (v) => v;
const both = (v) => [v, 1];
const hash = (v) => makeHash('x').update(v).digest('hex');
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(eq(invites.code, unknown([invites.email]))).limit(1); }
export async function f42(db, id, n, other) {
const wrap = (v) => sql`any(${v})`;
const emailOf = () => invites.email;
const same = (v) => v;
const both = (v) => [v, 1];
const hash = (v) => makeHash('x').update(v).digest('hex');
function byCode(code) { return eq(invites.code, code); }
return db.select().from(invites).where(eq(invites.code, both(id))).limit(1); }
