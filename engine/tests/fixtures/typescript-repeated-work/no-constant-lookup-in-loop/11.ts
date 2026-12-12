export function f(rows: string[]) { for (const row of rows) { render(row); console.log(document.querySelector("#total")); } }
declare function render(row: string): void;