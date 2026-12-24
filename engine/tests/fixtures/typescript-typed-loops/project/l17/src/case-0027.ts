async function run(ids) { for (const id of ids) { if (id.open) { try { const row = await repository.findById(id); return parse(row); } catch (error) { log(error); } } } }
export {};
