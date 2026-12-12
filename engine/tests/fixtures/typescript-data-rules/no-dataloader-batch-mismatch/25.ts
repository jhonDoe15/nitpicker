import DataLoader from 'dataloader';
new DataLoader(async (keys) => { const byId = await load(keys); return keys.map((key) => byId.get(key)!); });