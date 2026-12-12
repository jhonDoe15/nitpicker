export function f(rows: number[]) { const doubled = rows.map((row) => row * 2); if (!check()) return []; return doubled; }
declare function check(): boolean;