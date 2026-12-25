import { eq, inArray } from 'drizzle-orm';
import { customers, db, orders } from './db.ts';
export async function recent() {
  const rows = await db.query.orders.findMany({ limit: 100, orderBy: orders.id });
  return db.select().from(customers).where(inArray(customers.id, [...new Set(rows.map((order) => order.customerId))]));
}
