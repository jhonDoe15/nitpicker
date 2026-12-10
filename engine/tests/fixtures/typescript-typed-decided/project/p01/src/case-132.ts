declare function load(): void;
declare function pick(): number;
export function f(s: string) { if (s === "a") { return s === "a" || s === "b"; } if (s !== "a" && s !== "b") { if (s === "b") return 1; } return 0; }
