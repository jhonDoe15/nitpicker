const cache = new Map();
function build(base, variant, table) {
const key = `${base}:${variant}`; let m = cache.get(key); if (!m) { m = merge(base, variant); log.info("m", table); cache.set(key, m); } return m;
}