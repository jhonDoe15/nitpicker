export function f(args: number[], wanted: number[]) { const kept = args.filter((x) => x > 0); if (kept.length !== wanted.length) return; return zip(kept, wanted); }
