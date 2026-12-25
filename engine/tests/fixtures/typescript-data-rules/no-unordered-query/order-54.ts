import { and } from 'drizzle-orm';
import * as filters from './filters';
import byCode, { bySchema, hidden, inviteSlot, ofTeam, openInvites, teamOf } from './filters';
import * as schema from './schema';
import { invites, teams, teams as T } from './schema';
export async function f1(db, id, n, other) { return db.select().from(invites).where(inviteSlot(id, n)).limit(1); }
export async function f2(db, id, n, other) { return db.select().from(invites).where(filters.inviteSlot(id, n)).limit(1); }
export async function f3(db, id, n, other) { return db.select().from(invites).where(byCode(id)).limit(1); }
export async function f4(db, id, n, other) { return db.select().from(teams).where(teamOf(teams, id)).limit(1); }
export async function f5(db, id, n, other) { return db.select().from(teams).where(teamOf(T, id)).limit(1); }
export async function f6(db, id, n, other) { return db.select().from(invites).where(bySchema(id)).limit(1); }
export async function f7(db, id, n, other) { return db.select().from(schema.invites).where(byCode(id)).limit(1); }
export async function f8(db, id, n, other) { return db.select().from(schema.invites).where(eq(invites.code, id)).limit(1); }
export async function f9(db, id, n, other) { return db.select().from(invites).where(ofTeam()).limit(1); }
export async function f10(db, id, n, other) { return db.select().from(invites).where(openInvites(id)).limit(1); }
export async function f11(db, id, n, other) { return db.select().from(invites).where(inviteSlot(id, invites.key)).limit(1); }
export async function f12(db, id, n, other) { return db.select().from(invites).where(teamOf(invites, id)).limit(1); }
export async function f13(db, id, n, other) { return db.select().from(invites).where(hidden(id)).limit(1); }
export async function f14(db, id, n, other) { return db.select().from(invites).innerJoin(teams, eq(teams.slug, invites.code)).where(ofTeam()).limit(1); }
export async function f15(db, id, n, other) { return db.select().from(invites).innerJoin(T, eq(T.slug, invites.code)).where(ofTeam()).limit(1); }
export async function f16(db, id, n, other) { return db.select().from(invites).innerJoin(schema.teams, eq(schema.teams.slug, invites.code)).where(ofTeam()).limit(1); }
export async function f17(db, id, n, other) { return db.select().from(invites).where(bySchema(schema.invites.key)).limit(1); }
