const cache = new Map();
function build(base, variant, table) {
const key = `${base}:${variant}`; let m = cache.get(key); if (!m) { logger.debug(table); m = merge(base, variant); cache.set(key, m); } return m;
}