import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export async function f() { const row = await load("a"); await db.post.deleteMany({ where: { id: (row as { ref?: string; aVeryLongAnnotationForThisRow?: string }).ref } }); }
