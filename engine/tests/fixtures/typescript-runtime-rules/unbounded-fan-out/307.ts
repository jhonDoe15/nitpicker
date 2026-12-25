const orders = await db.select().from(orderTable).limit(20);
await Promise.all(orders.map((item) => fetch(item)));
