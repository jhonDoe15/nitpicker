async function run(ids) { for (const id of ids) { if (id.open) { switch (id.kind) { case 'a': const row = await repository.findById(id); break; } return id; } } }
export {};
