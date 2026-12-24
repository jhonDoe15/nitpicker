let last; for (let i = 0; i < ids.length; i = i + 1) { last = await repository.findById(ids[i]); }
export {};
