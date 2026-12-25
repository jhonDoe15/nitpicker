export function f(rows: Row[]) { for (let i = 0; i < rows.length; i++) { for (let j = 0; j < i; j++) { if (rows[j].id === rows[i].id) use(rows[j]); } } }
