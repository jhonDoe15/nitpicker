for (const id of ids) { const entity = repo.create({ id }); if (entity) { return entity; } }
export {};
