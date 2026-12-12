export function f(rows: string[]) { for (const row of rows) { const url = new URL("https://example.com/api"); url.searchParams.set("id", row); send(url); } }
declare function send(url: URL): void;