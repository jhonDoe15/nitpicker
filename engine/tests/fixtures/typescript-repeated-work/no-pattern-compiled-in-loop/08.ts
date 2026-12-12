import path from "node:path";
export function each(pairs: { file: string; glob: string }[]) { return pairs.filter((pair) => path.matchesGlob(pair.file, pair.glob)); }