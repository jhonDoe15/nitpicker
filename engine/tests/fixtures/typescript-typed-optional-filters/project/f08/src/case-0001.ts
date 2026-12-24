import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export async function f() { let rows: { ownerId?: string }[]; rows = await db.post.findMany(); for (const row of rows) await db.post.deleteMany({ where: { id: row.ownerId } }); }
