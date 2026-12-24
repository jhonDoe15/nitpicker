import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export {}; const id = pinnedId; if (!id) { throw new Error("no id"); } export async function f() { await db.post.deleteMany({ where: { id } }); }
