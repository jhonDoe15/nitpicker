import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export async function f() { const { ref } = await load("a"); const { email } = await load("b"); if (!email) return; await db.post.deleteMany({ where: { ref } }); }
