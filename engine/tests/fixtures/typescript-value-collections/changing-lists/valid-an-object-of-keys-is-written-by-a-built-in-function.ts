export function all(seen: Seen, ids: string[]) { for (const id of ids) { if (!new Set(Object.keys(seen)).has(id)) { Object.assign(seen, { [id]: 1 }); } } }
