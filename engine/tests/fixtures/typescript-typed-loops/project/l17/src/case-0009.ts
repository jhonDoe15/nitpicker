async function run(ids) { for (const id of ids) { if (id.open) { try { const row = await repository.findById(id); return row; } catch (error) { throw new Error('x', { cause: error }); } } } }
export {};
