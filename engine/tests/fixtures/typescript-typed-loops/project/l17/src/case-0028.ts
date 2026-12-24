async function run(ids) { for (const id of ids) { if (id.open) { try { const row = await repository.findById(id); if (!row) { throw id; } break; } catch (error) { log(error); } } } }
export {};
