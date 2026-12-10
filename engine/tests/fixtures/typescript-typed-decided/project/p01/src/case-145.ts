declare function load(): void;
declare function pick(): number;
enum E { A, B }
export function f(e: E) { if (e === E.A) { if (e === E.B) return 1; } switch (e) { case E.A: return 2; case E.B: return 3; } return 0; }
