const cache = new Map();
function build(base, variant, table) {
const key = [base, variant].join(":"); const hit = cache.get(key); if (hit) return hit; const m = merge(base, variant, table); cache.set(key, m); return m;
}