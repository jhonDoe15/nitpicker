import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export async function f() { const session = await getSession(); log(['a'].map((each) => (session?.user?.id ? each : ''))); await db.post.deleteMany({ where: { userId: session?.user?.id } }); }
