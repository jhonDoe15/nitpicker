async function run(ids) { try { for (const id of ids) { if (id.open) { const row = await repository.findById(id); throw row; } } } catch (error) { log(error); } }
export {};
