import DataLoader from 'dataloader';
new DataLoader(async (keys) => ordered(keys, await db.user.findMany()));