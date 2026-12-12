import DataLoader from 'dataloader';
async function batchUsers(ids) { const byId = await load(ids); const out = ids.map((id) => byId.get(id)!); return out; }
new DataLoader(batchUsers);