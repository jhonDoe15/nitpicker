declare function load(): void;
declare function pick(): number;
export function f(o: { kind: string }, n: number) { if (o.kind !== "x") return 0; switch (o.kind) { case "y": return 1; case "x": return 2; } switch (n) { case 1: load(); case 2: if (n === 1) return 3; break; default: break; } return 4; }
