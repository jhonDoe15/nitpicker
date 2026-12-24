import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export {}; let id: string | undefined = pinnedId; export function clear() { id = undefined; } export function f() { return db.post.deleteMany({ where: { id } }); }
