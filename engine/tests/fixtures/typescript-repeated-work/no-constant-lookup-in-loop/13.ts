export async function f(rows: string[]) { for (const row of rows) { await tick(row); console.log(document.querySelector("#total")); } }
declare function tick(row: string): Promise<void>;