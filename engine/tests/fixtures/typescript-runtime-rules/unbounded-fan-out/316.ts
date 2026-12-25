const orders = await prisma.order.findMany({ take: ids.length });
await Promise.all(orders.map((item) => fetch(item)));
