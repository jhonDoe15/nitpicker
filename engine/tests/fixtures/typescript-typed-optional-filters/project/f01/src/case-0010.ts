import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export async function f() { const session = await getSession(); await db.post.findFirst({ where: { OR: [{ userId: session?.user?.id }], NOT: { userId: session?.user?.id } } }); }
