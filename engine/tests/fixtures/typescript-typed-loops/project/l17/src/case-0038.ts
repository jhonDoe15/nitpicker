async function run(ids) { ids.map(async (id) => { if (id.open) { const row = await repository.findById(id); return row; } return id; }); }
export {};
