for (let n = first; n; n = n.next, await tick()) { await repository.save(first.id); }
export {};
