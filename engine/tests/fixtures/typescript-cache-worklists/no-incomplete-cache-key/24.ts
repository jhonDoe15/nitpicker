const cache = new Map();
function build(base, variant, table) {
const key = `${base}:${variant}:${table}`; let m = cache.get(key); if (!m) { m = merge(base, variant, table); cache.set(key, m); } return m;
}