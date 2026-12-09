import DataLoader from 'dataloader';
async function batchUsers(keys) { const byId = await load(keys); return keys.map((key) => byId.get(key) ?? null); }
new DataLoader(batchUsers);