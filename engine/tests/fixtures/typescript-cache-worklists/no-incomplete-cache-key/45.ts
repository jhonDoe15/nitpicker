const cache = new Map();
function build(base, variant, table) {
const key = `${base}`; const hit = cache.get(key); if (hit) return hit; const prepared = prepare(variant); const m = merge(base, prepared); cache.set(key, m); return m;
}