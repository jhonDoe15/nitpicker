export function f(args: number[], wanted: number[], strict: boolean) { const kept = args.filter((x) => x > 0); if (kept.length === wanted.length) return; return kept.map((x, i) => x + wanted[i]!); }
