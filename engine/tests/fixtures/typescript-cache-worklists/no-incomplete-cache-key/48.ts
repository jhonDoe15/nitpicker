const cache = new Map();
function build(base, variant) {
const key = JSON.stringify({ base }); const hit = cache.get(key); if (hit) return hit; const m = merge(base, { variant }); cache.set(key, m); return m;
}