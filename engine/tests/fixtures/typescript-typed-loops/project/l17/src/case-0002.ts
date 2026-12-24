async function run(ids) { for (const id of ids) { if (id.open) { return repository.findById(id); } } }
export {};
