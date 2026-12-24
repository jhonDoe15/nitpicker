async function run(ids) { for (const id of ids) { if (id.open) { const row = await repository.findById(id); if (row) { return row; } else { return undefined; } } } }
export {};
