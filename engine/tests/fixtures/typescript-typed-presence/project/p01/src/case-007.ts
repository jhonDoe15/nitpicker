export function f(x: (string | undefined)[]) { return x.filter((v) => { return v !== undefined; }); }
