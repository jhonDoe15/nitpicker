for (let n = first; n; n = parentOf(n)) { found[n.id] = await repository.findById(n.id); }
export {};
