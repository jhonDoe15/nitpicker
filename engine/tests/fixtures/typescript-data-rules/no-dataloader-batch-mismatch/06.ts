import DataLoader from 'dataloader';
new DataLoader(async (keys) => { const rows = await db.user.findMany(); return keys.map((key) => rows.find((row) => row.id === key) ?? new Error('missing')); });