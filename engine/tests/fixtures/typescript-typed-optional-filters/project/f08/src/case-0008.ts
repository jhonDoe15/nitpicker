import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export function f(all: boolean, id: string) { let userId: string | undefined = id; if (all) userId = undefined; return db.post.deleteMany({ where: { userId } }); }
