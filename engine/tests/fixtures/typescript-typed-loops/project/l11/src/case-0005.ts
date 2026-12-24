for (const id of ids) { const entity = repo.create({ id }); entity.name = id; if (entity) { return entity; } }
export {};
