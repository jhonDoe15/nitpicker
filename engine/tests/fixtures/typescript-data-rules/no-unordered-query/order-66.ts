import { eq } from 'drizzle-orm';
import { listing } from './listing';
import { invites } from './tables';
export async function f1(db, id, n, other) { return db.select().from(listing.invites).where(eq(listing.invites.code, id)).limit(1); }
export async function f2(db, id, n, other) { return db.select().from(listing.invites).where(eq(invites.code, id)).limit(1); }
export async function f3(db, id, n, other) { return db.select().from(listing.seats).where(eq(listing.seats.place, id)).limit(1); }
export async function f4(db, id, n, other) { return db.select().from(listing.teams).where(eq(listing.teams.slug, id)).limit(1); }
export async function f5(db, id, n, other) { return db.select().from(listing.invites).where(eq(listing.invites.email, id)).limit(1); }
export async function f6(db, id, n, other) { return db.select().from(listing.seats).where(eq(listing.seats.room, id)).limit(1); }
export async function f7(db, id, n, other) { return db.select().from(listing.none).where(eq(listing.none.code, id)).limit(1); }
