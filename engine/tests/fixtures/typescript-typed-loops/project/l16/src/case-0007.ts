for (let node = first; node; node = parentOf(node)) { await repository.save(node.id); }
export {};
