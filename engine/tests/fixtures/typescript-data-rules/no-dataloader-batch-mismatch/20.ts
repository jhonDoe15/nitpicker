import DataLoader from 'dataloader';
function notFound(key) { throw new Error(key); }
new DataLoader(async (keys) => { const byId = await load(keys); return keys.map((key) => byId.get(key) ?? notFound(key)); });