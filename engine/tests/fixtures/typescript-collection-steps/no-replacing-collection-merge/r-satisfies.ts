declare const maps: Map<string, string[]>[];
const a = new Map<string, string[]>() satisfies Map<string, string[]>;
for (const m of maps) for (const [k, v] of m) a.set(k, v);
const t = new Map<string, string[]>();
for (const m of maps) for (const [k, v] of m) (t satisfies unknown as typeof t).set(k, v);
for (const m of maps) for (const [k, v] of m) (t as typeof t).set(k, v);
const r: Record<string, string[]> = {};
for (const m of maps) (Object.assign satisfies unknown as ObjectConstructor['assign'])(r, m);
for (const m of maps) Object.assign(r, m);
