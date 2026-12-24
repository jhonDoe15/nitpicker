import { store } from "./store.ts";
export async function f1(a: string, data: string) { const key = `item:${a}`; const known = await store.get("items", key); if (known?.closed) return known; await store.set("items", key, { ...known, data }); return known; }
export async function f2(a: string, b: string) { const space = `items:${a}`; const known = await store.get(space, b); if (known) return known; const made = await load(a, b); await store.set(space, b, made); return made; }
export async function f3(a: string, b: string) { const key = `item:${a}`; const known = await store.get(b, key); if (known) return known; const made = await load(a, b); await store.set(b, key, made, { ttl: 5 }); return made; }
export async function f4(a: string, b: string) { const key = `item:${a}`; const known = await store.get(b, key); if (known) return known; const made = await load(a, b); await store.set("other", key, made); return made; }
export async function f5(a: string, b: string) { const key = `item:${a}`; const known = await store.get(b, key); if (known) return known; await store.set(b, key); return b; }
export async function f6(a: string, b: string) { const key = `item:${a}`; const known = await store.get(key); if (known) return known; await store.set(key); return b; }
export async function f7(a: string, b: string, c: string) { const space = `items:${a}`; const key = `item:${b}`; const known = await store.get(space, key); if (known) return known; const made = await load(a, b, c); await store.set(space, key, made); return made; }
export async function f8(a: string, c: string) { const key = `item:${a}`; const known = await store.get(key, { raw: true }); if (known) return known; const made = await load(a, c); await store.set(key, made, 5); return made; }
export async function f9(a: string, c: string) { const key = `item:${a}`; const known = await store.get(key, c); if (known) return known; await store.set(key, c); return c; }
