declare const merge: any, x: any, other: any, mk: any, Cache: any;

function build(base, table) {
  const key = `${base}`;
  const hit = globalThis.cache.get(key);
  if (hit) return hit;
  const m = merge(base, table);
  globalThis.cache.set(key, m);
  return m;
}
