export function search(q: string) { return q; } export function f(req: { query?: string }) { const query = req.query; if (query) { search(query); } }
