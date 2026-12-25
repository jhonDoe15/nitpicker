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
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(sql`${t.kind} <> 'export'`)]);
return db.select().from(jobs).where(and(eq(jobs.key, id), eq(jobs.kind, 'delete'))).limit(1); }
export async function f2(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(sql`${t.kind} != 'export' AND ${t.state} = 'on'`)]);
return db.select().from(jobs).where(and(eq(jobs.key, id), eq(jobs.kind, 'a'), eq(jobs.state, 'on'))).limit(1); }
export async function f3(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(sql`${t.kind} NOT  IN ('a', 'b')`)]);
return db.select().from(jobs).where(and(eq(jobs.key, id), inArray(jobs.kind, ['c', 'd']))).limit(1); }
export async function f4(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(ne(t.kind, 'export'))]);
return db.select().from(jobs).where(and(eq(jobs.key, id), eq(jobs.kind, 'delete'))).limit(1); }
export async function f5(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(ne(t.kind, 'export'))]);
return db.select().from(jobs).where(and(eq(jobs.key, id), ne(jobs.kind, 'export'))).limit(1); }
export async function f6(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(ne(t.kind, 'export'))]);
return db.select().from(jobs).where(and(eq(jobs.key, id), notInArray(jobs.kind, ['a', 'export']))).limit(1); }
export async function f7(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(notInArray(t.kind, ['a', 'b']))]);
return db.select().from(jobs).where(and(eq(jobs.key, id), eq(jobs.kind, 'c'))).limit(1); }
export async function f8(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(isNotNull(t.kind))]);
return db.select().from(jobs).where(and(eq(jobs.key, id), ne(jobs.kind, 'a'))).limit(1); }
export async function f9(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(isNotNull(t.kind))]);
return db.select().from(jobs).where(and(eq(jobs.key, id), notInArray(jobs.kind, ['a', ...n]))).limit(1); }
export async function f10(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(sql`${t.kind} <> 'export'`)]);
return db.select().from(jobs).where(and(eq(jobs.key, id), eq(jobs.kind, 'export'))).limit(1); }
export async function f11(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(sql`${t.kind} <> 'export'`)]);
return db.select().from(jobs).where(and(eq(jobs.key, id), eq(jobs.kind, n))).limit(1); }
export async function f12(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(sql`${t.kind} <> 'export'`)]);
return db.select().from(jobs).where(and(eq(jobs.key, id), isNotNull(jobs.kind))).limit(1); }
export async function f13(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(sql`${t.kind} <> 'export'`)]);
return db.select().from(jobs).where(and(eq(jobs.key, id), isNull(jobs.kind))).limit(1); }
export async function f14(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(sql`${t.kind} not in ${n}`)]);
return db.select().from(jobs).where(and(eq(jobs.key, id), eq(jobs.kind, 'c'))).limit(1); }
export async function f15(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(sql`${t.kind} is null or 1`)]);
return db.select().from(jobs).where(and(eq(jobs.key, id), isNull(jobs.kind))).limit(1); }
export async function f16(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(sql`${t.kind} is null = true`)]);
return db.select().from(jobs).where(and(eq(jobs.key, id), isNull(jobs.kind))).limit(1); }
export async function f17(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(ne(t.kind, 'export'))]);
return db.select().from(jobs).where(and(eq(jobs.key, id), inArray(jobs.kind, ['a', 'export']))).limit(1); }
export async function f18(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(ne(t.kind, 'export'))]);
return db.select().from(jobs).where(and(eq(jobs.key, id), ne(jobs.kind, 'delete'))).limit(1); }
export async function f19(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(ne(t.kind, n))]);
return db.select().from(jobs).where(and(eq(jobs.key, id), eq(jobs.kind, 'c'))).limit(1); }
export async function f20(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(notInArray(t.kind, ['a', 'b']))]);
return db.select().from(jobs).where(and(eq(jobs.key, id), ne(jobs.kind, 'a'))).limit(1); }
export async function f21(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(eq(t.kind, 'a'))]);
return db.select().from(jobs).where(and(eq(jobs.key, id), ne(jobs.kind, 'a'))).limit(1); }
export async function f22(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(eq(t.kind, 'a'))]);
return db.select().from(jobs).where(and(eq(jobs.key, id), ne(jobs.kind, 'b'))).limit(1); }
export async function f23(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(isNotNull(t.kind))]);
return db.select().from(jobs).where(and(eq(jobs.key, id), notInArray(jobs.kind, []))).limit(1); }
export async function f24(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(isNotNull(t.kind))]);
return db.select().from(jobs).where(and(eq(jobs.key, id), notInArray(jobs.kind, [...n]))).limit(1); }
export async function f25(db, id, n, other) {
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(isNotNull(t.kind))]);
return db.select().from(jobs).where(and(eq(jobs.key, id), notInArray(jobs.kind, n))).limit(1); }
