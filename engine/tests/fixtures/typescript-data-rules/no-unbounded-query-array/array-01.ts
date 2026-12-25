import { eq, inArray } from 'drizzle-orm';
import { customers, db, orders } from './db.ts';
export async function recent() {
  const rows = await db.select().from(orders).orderBy(orders.id).limit(100);
  const ids = rows.map((order) => order.customerId);
  return db.select().from(customers).where(inArray(customers.id, ids));
}
