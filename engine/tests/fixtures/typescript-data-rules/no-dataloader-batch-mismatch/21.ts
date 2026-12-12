import DataLoader from 'dataloader';
new DataLoader(async (keys) => { const rows = await db.user.findMany({ where: { id: { in: keys } } }); return rows; });