import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export async function f(all: boolean, req: Request) { const session = await getSession(); const userId = all ? req.query.id : session?.user?.id; return db.post.findMany({ where: { userId } }); }
