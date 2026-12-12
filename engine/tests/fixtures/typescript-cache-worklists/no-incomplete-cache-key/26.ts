const cache = new Map();
function build(base, variant, logger) {
const key = `${base}:${variant}`; let m = cache.get(key); if (!m) { m = merge(base, variant, logger); cache.set(key, m); } return m;
}