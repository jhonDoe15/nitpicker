let next; for (let node = first; node; node = next) { next = node.next; await repository.save(node.id); }
export {};
