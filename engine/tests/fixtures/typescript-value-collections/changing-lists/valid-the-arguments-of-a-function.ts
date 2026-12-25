function known(id: string) { return new Set(arguments).has(id); }
export function all(ids: string[]) { for (const id of ids) { known(id); } }
