import { inArray } from 'drizzle-orm';
import { db, orders } from './db.ts';
export async function f1(ids: string[], id: string) {
  const all = new Set([id]);
  for (const each of ids) {
    all.add(each);
  }
  return db.select().from(orders).where(inArray(orders.id, [...all]));
}
export async function f2(id: string) {
  const all = new Set([id]);
  all.add('b');
  return db.select().from(orders).where(inArray(orders.id, [...all]));
}
