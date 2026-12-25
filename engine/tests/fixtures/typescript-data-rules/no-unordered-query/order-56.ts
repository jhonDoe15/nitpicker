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
const plans = pgTable('plans', { team: text('team'), isMain: boolean('is_main') },
  (t) => [uniqueIndex('main_plan').on(t.team).where(sql`${t.isMain}`)]);
export async function f1(db, id, n, other) { return db.select().from(plans).where(and(eq(plans.team, id), plans.isMain)).limit(1); }
export async function f2(db, id, n, other) { return db.select().from(plans).where(plans.isMain).limit(1); }
export async function f3(db, id, n, other) { return db.select().from(plans).where(and(eq(plans.team, id), other.isMain)).limit(1); }
export async function f4(db, id, n, other) { return db.select().from(plans).where(and(eq(plans.team, id), plans[n])).limit(1); }
export async function f5(db, id, n, other) { return db.select().from(plans).where(and(eq(plans.team, id), not(plans.isMain))).limit(1); }
export async function f6(db, id, n, other) { return db.select().from(plans).where(and(eq(plans.team, id), isMain)).limit(1); }
