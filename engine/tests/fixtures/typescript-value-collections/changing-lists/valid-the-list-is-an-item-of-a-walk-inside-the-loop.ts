export function all(rows: Row[][], ids: string[]) { for (const id of ids) { rows.forEach((row) => { use(new Set(row).has(id)); }); } }
