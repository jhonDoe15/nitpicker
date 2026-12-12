const cache = new Map();
function build(options) {
const key = `${options.a}`; let m = cache.get(key); if (!m) { m = merge(options.b); cache.set(key, m); } return m;
}