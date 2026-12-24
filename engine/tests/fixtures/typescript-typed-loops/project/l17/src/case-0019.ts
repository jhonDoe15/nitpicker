async function run(ids) { await other(async () => { for (const id of ids) { if (id.open) { const row = await repository.findById(id); return row; } } }); }
export {};
