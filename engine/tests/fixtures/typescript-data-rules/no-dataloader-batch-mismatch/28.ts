const DataLoader = require('dataloader');
new DataLoader(async (keys) => { const rows = await db.user.findMany(); return rows; });