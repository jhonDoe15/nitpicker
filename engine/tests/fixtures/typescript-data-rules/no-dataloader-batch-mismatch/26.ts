import DataLoader from 'dataloader';
new DataLoader(async (keys) => { const rows = await load(keys); return Promise.all(keys.map(async (id) => rows.find((row) => row.id === id)!)); });