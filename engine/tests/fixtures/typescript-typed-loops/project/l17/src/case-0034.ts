async function run(ids) { for (const id of ids) { switch (id.kind) { case 'a': const row = await repository.findById(id); break; } } }
export {};
