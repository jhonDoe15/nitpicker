type Al = { readonly n: string };
function isX(v: (unknown)): v is string { return true; }
function isA(v: unknown): v is (Al) { return true; }
export function g(s: string, al: Al) { return isX(s) && isA(al); }
