import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export async function f() { const { data: { user }, error } = await signedIn(); if (error) throw error; await db.post.deleteMany({ where: { userId: user?.id } }); }
