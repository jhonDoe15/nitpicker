for (const id of ids) { try { use(await repository.findById(id)); } catch (error) { throw error; } }
export {};
