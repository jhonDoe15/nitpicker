import DataLoader from 'dataloader';
new DataLoader(async (keys) => db.user.findMany({ where: { id: { in: keys } } }));