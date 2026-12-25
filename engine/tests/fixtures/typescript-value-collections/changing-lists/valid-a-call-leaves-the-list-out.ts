function known(id: string, users?: User[]) { return new Set(users).has(id); }
export function all(ids: string[]) { for (const id of ids) { known(id); } }
