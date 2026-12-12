const cache = new Map();
function build(base, table) { const key = `${base}`; const hit = cache.get(key); if (hit) return hit; const m = merge(base, table); cache.set(key, m); return m; }
export function reset() { cache.clear(); }