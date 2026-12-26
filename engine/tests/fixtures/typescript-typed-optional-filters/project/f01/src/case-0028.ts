import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export class Posts { id?: string; one() { return db.post.findFirst({ where: { id: this.id, ref: "a" } }); } }
