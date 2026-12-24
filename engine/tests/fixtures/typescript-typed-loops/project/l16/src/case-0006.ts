for (let node = first; node; node = node.next) { await repository.save(node.id); }
export {};
