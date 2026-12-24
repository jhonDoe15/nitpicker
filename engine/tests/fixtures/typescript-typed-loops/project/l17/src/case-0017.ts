for (const id of ids) { if (id.open) { const row = await repository.findById(id); break; } }
export {};
