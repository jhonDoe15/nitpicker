declare const merge: any, x: any, f: any, k: any, logger: any, log: any, LOG: any, Logger: any;
const cache = new Map();
function build(base, table) {
  const key = `${base}`; const hit = cache.get(key); if (hit) return hit;
  let v; ({ a: v satisfies any } = table);
  const m = merge(v); cache.set(key, m); return m;
}
