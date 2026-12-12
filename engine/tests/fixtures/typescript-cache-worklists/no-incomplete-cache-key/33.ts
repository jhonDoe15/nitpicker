const cache = new Map();
function build(base, variant, table) {
const key = "fixed"; let m = cache.get(key); if (!m) { m = merge(base, table); cache.set(key, m); } return m;
}