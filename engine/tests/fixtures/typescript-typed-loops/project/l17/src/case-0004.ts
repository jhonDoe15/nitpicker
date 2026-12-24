async function run(ids) { for (const id of ids) { if (id.open) { const row = await repository.findById(id); log(row); break; } } }
export {};
