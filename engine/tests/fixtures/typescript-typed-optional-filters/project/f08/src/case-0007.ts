import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export function f(role: string, id: string) { return db.post.deleteMany({ where: { userId: role === "a" ? id : role === "b" ? id : undefined } }); }
