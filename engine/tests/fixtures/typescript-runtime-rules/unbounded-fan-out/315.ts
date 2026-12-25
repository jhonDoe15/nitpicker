const orders = await prisma.order.findMany({ where: { open: true } });
await Promise.all(orders.map((item) => fetch(item)));
