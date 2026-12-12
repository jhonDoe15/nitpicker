const cache = new Map();
function build(base, variant, table) {
const key = `${base}:${variant}`; cache.set(key, merge(base, variant, table));
}