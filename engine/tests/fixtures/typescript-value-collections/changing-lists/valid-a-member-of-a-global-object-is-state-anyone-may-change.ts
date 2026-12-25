export function all(ids: string[]) { for (const id of ids) { if (!new Set(window.items).has(id)) { use(id); } } }
