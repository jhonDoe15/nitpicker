import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export function f(id?: string) { return db.post.deleteMany({ where: { ref: { equals: id, mode: "insensitive" } } }); }
