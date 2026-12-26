export async function f(rows: number[]) { const all: number[] = []; for await (const a of rows) { all.push(a); } return all; }
