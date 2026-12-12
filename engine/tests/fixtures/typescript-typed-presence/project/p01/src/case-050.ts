import type { Options } from "./options";
export function f(req: { query?: string }, out: string[]) { const query = req.query; if (query) { out.push(query); } }
