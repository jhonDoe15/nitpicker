for (let i = 0; i < ids.length; i++, await repository.save(ids[i])) { use(i); }
export {};
