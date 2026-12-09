const cache = new Map();
function build(base, variant, c: AbortSignal) {
const key = `${base}:${variant}`; let m = cache.get(key); if (!m) { m = merge(base, variant, c); cache.set(key, m); } return m;
}