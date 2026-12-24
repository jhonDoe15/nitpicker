import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export async function f() { const { leave } = nav; const session = await getSession(); const userId = session?.user?.id; if (!userId) { leave({ href: '/' }); } await db.post.deleteMany({ where: { userId } }); }
