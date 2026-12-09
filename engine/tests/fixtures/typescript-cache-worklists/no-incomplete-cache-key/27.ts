const cache = new Map();
function build(base, variant, signal) {
const key = `${base}:${variant}`; let m = cache.get(key); if (!m) { m = merge(base, variant, signal); cache.set(key, m); } return m;
}