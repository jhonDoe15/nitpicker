import { and } from 'drizzle-orm';
import * as filters from './filters';
import byCode, { hidden, inviteSlot, openInvites, teamOf } from './filters';
import { invites, teams } from './schema';
export async function f1(db, id, n, other) { return db.select().from(invites).where(inviteSlot(id, n)).limit(1); }
export async function f2(db, id, n, other) { return db.select().from(invites).where(filters.inviteSlot(id, n)).limit(1); }
export async function f3(db, id, n, other) { return db.select().from(invites).where(byCode(id)).limit(1); }
export async function f4(db, id, n, other) { return db.select().from(teams).where(teamOf(teams, id)).limit(1); }
export async function f5(db, id, n, other) { return db.select().from(invites).where(openInvites(id)).limit(1); }
export async function f6(db, id, n, other) { return db.select().from(invites).where(inviteSlot(id, invites.key)).limit(1); }
export async function f7(db, id, n, other) { return db.select().from(invites).where(teamOf(invites, id)).limit(1); }
export async function f8(db, id, n, other) { return db.select().from(invites).where(hidden(id)).limit(1); }
