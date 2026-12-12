export function f(rows: number[], enabled: boolean) { const doubled = rows.map((row) => audit(row)); if (!enabled) return []; return doubled; }
declare function audit(row: number): number;