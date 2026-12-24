import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export class Posts { constructor(private store: { read(): string | undefined }) {} one() { return db.post.deleteMany({ where: { id: this.store.read() } }); } }
