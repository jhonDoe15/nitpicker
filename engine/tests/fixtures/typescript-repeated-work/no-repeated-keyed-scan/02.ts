export function f(xs: Row[], byRow: Map<Row, string[]>) { for (const x of xs) {
  if (byRow.get(x)?.some((s) => s === "a")) use(x); } }
declare function use(x: Row): void;