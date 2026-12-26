async function run(ids) { for (const id of ids) { if (await repository.findById(id)) { return id; } } }
export {};
