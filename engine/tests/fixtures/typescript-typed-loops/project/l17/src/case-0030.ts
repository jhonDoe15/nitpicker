async function run(ids) { for (const group of groups) { await other(async () => { for (const id of group) { if (id) { const row = await repository.findById(id); return; } } }); } }
export {};
