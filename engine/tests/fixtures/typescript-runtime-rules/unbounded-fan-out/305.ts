const orders = await prisma.order.findMany({ where: { open: true }, take: 10 });
await Promise.all(orders.map((item) => fetch(item)));
