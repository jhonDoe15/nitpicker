async function run(ids) { groups.forEach(async (ids) => { for (const id of ids) { if (id.open) { const row = await repository.findById(id); return row; } } }); }
export {};
