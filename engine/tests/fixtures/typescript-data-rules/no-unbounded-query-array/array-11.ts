import { eq, inArray } from 'drizzle-orm';
import { customers, db, orders } from './db.ts';
export async function open() {
  const rows = await db.select().from(orders).where(eq(orders.state, 'open'));
  const ids = rows.map((order) => order.customerId);
  return db.select().from(customers).where(inArray(customers.id, ids));
}
