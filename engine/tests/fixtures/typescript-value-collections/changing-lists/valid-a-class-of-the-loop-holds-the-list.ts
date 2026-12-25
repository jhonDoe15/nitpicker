export function all(ids: string[]) { for (const id of ids) { class Local { static items = read(id); } use(new Set(Local.items).has(id)); } }
