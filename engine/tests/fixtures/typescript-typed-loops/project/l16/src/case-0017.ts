Array.from(chunk(ids, 100), (part) => repository.findById(other));
export {};
