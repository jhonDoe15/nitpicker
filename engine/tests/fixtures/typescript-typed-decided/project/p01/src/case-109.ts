declare function load(): void;
declare function pick(): number;
export function f(kind: "a" | "b" | "c", n: number) { switch (kind) { case "a": if (kind === "a") return 1; break; case "b": case "c": if (kind === "b") return 2; return 3; } switch (n) { case 1: return 1; case 2: case 1: return 2; default: if (n === 1) return 3; if (n === 3) return 4; } return 0; }
