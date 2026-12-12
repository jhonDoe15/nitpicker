const cache = new Map();
function build(base, variant, table) {
const key = base + ":" + variant; if (cache.has(key)) return cache.get(key); const m = merge(base, variant, table); cache.set(key, m); return m;
}