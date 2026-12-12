import DataLoader from 'dataloader';
new DataLoader(async (keys) => { const rows = await repo.findByIds(keys); return rows.map((row) => toDto(row)); });