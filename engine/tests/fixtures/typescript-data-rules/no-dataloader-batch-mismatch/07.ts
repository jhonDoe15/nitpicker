import DataLoader from 'dataloader';
new DataLoader(async (keys) => { if (keys.length === 0) { return []; } const byId = await load(keys); return keys.map((key) => byId.get(key) ?? null); });