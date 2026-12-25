import { z } from 'zod';
import { inArray } from 'drizzle-orm';
import { db, orders } from './db.ts';
import { LIVE_STATES } from './states.ts';
export async function f1(ids: string[], given: { ids?: string[] }, id: string) { const Ids = z.array(z.string()).max(100).transform((list) => list.map((each) => each.trim())); const all = Ids.parse(given); return db.select().from(orders).where(inArray(orders.id, all)); }
export async function f2(ids: string[], given: { ids?: string[] }, id: string) { const Ids = z.array(z.string()).max(100).transform((list) => [...new Set(list)].sort()); const all = Ids.parse(given); return db.select().from(orders).where(inArray(orders.id, all)); }
export async function f3(ids: string[], given: { ids?: string[] }, id: string) { const Ids = z.array(z.string()).max(100).transform((list) => list.flatMap((each) => children(each))); const all = Ids.parse(given); return db.select().from(orders).where(inArray(orders.id, all)); }
export async function f4(ids: string[], given: { ids?: string[] }, id: string) { const Ids = z.array(z.string()).max(100).transform((list) => expand(list)); const all = Ids.parse(given); return db.select().from(orders).where(inArray(orders.id, all)); }
export async function f5(ids: string[], given: { ids?: string[] }, id: string) { const Ids = z.array(z.string()).max(100).transform(expand); const all = Ids.parse(given); return db.select().from(orders).where(inArray(orders.id, all)); }
export async function f6(ids: string[], given: { ids?: string[] }, id: string) { const Ids = z.array(z.string()).max(100).transform(([first]) => ids); const all = Ids.parse(given); return db.select().from(orders).where(inArray(orders.id, all)); }
export async function f7(ids: string[], given: { ids?: string[] }, id: string) { const Ids = z.array(z.string()).max(100).pipe(Other); const all = Ids.parse(given); return db.select().from(orders).where(inArray(orders.id, all)); }
