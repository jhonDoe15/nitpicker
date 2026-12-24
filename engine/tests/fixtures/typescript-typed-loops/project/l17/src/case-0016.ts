async function run(ids) { for (const group of groups) { for (const id of group) { if (id) { const row = await repository.findById(id); break; } } break; } }
export {};
