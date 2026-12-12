export function f(rows: string[]) { for (const row of rows) { send(new URL("https://example.com/api")); } }
declare function send(url: URL): void;