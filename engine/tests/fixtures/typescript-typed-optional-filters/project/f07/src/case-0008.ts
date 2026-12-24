import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export async function f() { const session = await getSession(); const user = session?.user; const userId = user?.id; if (!session?.user?.id) return; await db.post.deleteMany({ where: { userId } }); }
