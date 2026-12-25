const bump = (o: O, k: string) => ({ ...o, [k]: fix(o[k]) }); export function all(o: O, ks: string[]) { let out = o; for (const k of ks) out = bump(out, k); return out; }
