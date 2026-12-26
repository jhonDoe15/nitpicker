const rows = await prisma.order.findMany({ where: { id: { in: [] } } }); await prisma.order.deleteMany({ where: { id: { in: rows.map((row) => row.id) } } });
