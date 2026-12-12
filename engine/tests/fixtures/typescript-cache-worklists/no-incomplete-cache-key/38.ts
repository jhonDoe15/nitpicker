const cache = new Map();
function build(base, token) {
const key = `${base}`; const hit = cache.get(key); if (hit) return hit; const m = merge(base, token); cache.set(key, m); return m;
}