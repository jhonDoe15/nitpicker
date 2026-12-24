import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export async function f() { const rows = await db.post.findMany(); const [first] = rows; if (!first) return; await db.post.deleteMany({ where: { id: first.ownerId } }); }
