import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export class Job { id?: string; run() { if (!this.id) throw new Error("no id"); return db.$transaction((tx) => tx.post.deleteMany({ where: { id: this.id } })); } }
