Array.from(chunk(ids, 100), (part) => repository.find(part));
export {};
