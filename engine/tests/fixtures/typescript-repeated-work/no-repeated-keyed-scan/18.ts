export function f(xs: Row[], byKey: Map<string, Store[]>) { for (const x of xs.filter(Boolean)) { if (byKey.get(x.key)?.some((s) => s.changeable)) report(x); } }
declare function report(x: Row): void;