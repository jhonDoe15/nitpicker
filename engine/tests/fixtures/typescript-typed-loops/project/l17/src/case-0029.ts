async function run(ids) { for (const id of ids) { switch (id.kind) { case await repository.findById(id): return id; } } }
export {};
