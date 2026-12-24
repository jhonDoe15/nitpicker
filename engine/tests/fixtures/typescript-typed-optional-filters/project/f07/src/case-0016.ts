import { db, search, users, events, getSession, currentUserId, load, ownerScope, ensureId, pinnedId } from './app';
import { redirectTo, nav, hasAccess, checkoutCart, log, signedIn } from './app';
import type { Client, Context, Request, Session } from './app';
export async function f() { const session = await getSession(); for (const id of ['a']) { if (!session?.user?.id) continue; await db.$transaction((tx) => tx.post.deleteMany({ where: { id, userId: session?.user?.id } })); } }
