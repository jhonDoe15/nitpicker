import DataLoader from 'dataloader';
new DataLoader(async (keys) => { const result = await Promise.all(keys.map((key) => fetchOne(key))); return result; });