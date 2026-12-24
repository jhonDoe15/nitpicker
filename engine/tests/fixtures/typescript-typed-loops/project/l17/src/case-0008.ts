async function run(ids) { for (const id of ids) { if (id.open) { const row = await repository.findById(id); for (const part of row.parts) { if (part) { continue; } } return row; } } }
export {};
