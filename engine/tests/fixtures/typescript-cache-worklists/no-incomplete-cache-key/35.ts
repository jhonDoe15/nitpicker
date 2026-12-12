const cache = new Map();
function build(base, variant, table) {
const key = `${base}:${variant}`; const m = merge(base, variant); other.set(key, table); return cache.get(key) ?? m;
}