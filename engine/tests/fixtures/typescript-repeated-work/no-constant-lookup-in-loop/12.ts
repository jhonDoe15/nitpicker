export function f(rows: string[]) { for (const row of rows) { app.render(row); console.log(document.querySelector("#total")); } }
declare const app: { render(row: string): void };