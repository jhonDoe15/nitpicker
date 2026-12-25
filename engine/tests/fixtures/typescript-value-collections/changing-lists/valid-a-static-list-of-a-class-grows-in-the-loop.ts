class Registry { static items: string[] = []; }
export function all(ids: string[]) { for (const id of ids) { if (!new Set(Registry.items).has(id)) { Registry.items.push(id); } } }
