let part; for (part of chunk(ids, 100)) await repository.findByIds(part);
export {};
