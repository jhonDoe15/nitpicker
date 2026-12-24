async function run(ids) { for (const id of ids) { if (id.open) { const row = await repository.findById(id); switch (row.kind) { case 'a': continue; } return row; } } }
export {};
