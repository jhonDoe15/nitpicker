import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export async function f() { const a = await load("a"); const b = a; const c = b; const d = c; const e = d; const last = e; if (!a.ref) return; await db.post.deleteMany({ where: { ref: last.ref } }); }
