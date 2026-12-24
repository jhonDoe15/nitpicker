async function run(ids) { for (const id of ids) { const row = await repository.findById(id); if (row.open) { return row; } } }
export {};
