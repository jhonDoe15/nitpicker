import { inArray } from 'drizzle-orm';
import { db, orders } from './db.ts';
import { LIVE_STATES } from './states.ts';
import { Kind, LEVELS, NAMES, type Filter, type Name, type State } from './kinds.ts';
import * as all from './kinds.ts';
enum Own { A, B }
type Role = 'admin' | 'owner' | null;
export async function f1(list: Own[]) { return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f2(list: readonly Role[]) { return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f3(list: ('draft' | 'sent')[]) { return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f4(list: Array<Role | State>) { return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f5(list: Kind[]) { return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f6(list: all.Kind[]) { return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f7(list: State[] | undefined) { return db.select().from(orders).where(inArray(orders.id, list ?? [])); }
export async function f8(list: Kind[]) { return db.select().from(orders).where(inArray(orders.id, [...new Set(list)])); }
export async function f9(list: Kind[]) { return db.select().from(orders).where(inArray(orders.id, list.filter((kind) => kind !== 'a'))); }
export async function f10(list: Kind[]) { const own = Array.from(new Set(list)); return db.select().from(orders).where(inArray(orders.id, own)); }
export async function f11(filter: Filter) { return db.select().from(orders).where(inArray(orders.id, filter.kinds)); }
export async function f12({ kinds }: Filter) { return db.select().from(orders).where(inArray(orders.id, kinds)); }
export async function f13(list: (typeof LEVELS)[number][]) { return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f14(list: (keyof typeof LEVELS)[]) { return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f15(list: boolean[]) { return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f16(given: string) { let list: Kind[]; list = load(given); return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f17(list: Name[]) { return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f18(list: string[]) { return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f19(list: (Role | string)[]) { return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f20(list: (typeof NAMES)[number][]) { return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f21(list: Filter['names']) { return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f22(list: Missing[]) { return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f23(filter: Filter) { return db.select().from(orders).where(inArray(orders.id, filter.names)); }
export async function f24(list: Kind[]) { return db.select().from(orders).where(inArray(orders.id, list.map((kind) => ids[kind]))); }
export async function f25(list: Filter['names'][number][]) { return db.select().from(orders).where(inArray(orders.id, list)); }
export async function f26(list: (typeof Kind)[number][]) { return db.select().from(orders).where(inArray(orders.id, list)); }
