export function f(y: boolean | undefined) { return y ? (y = undefined, Boolean(y)) : 0; }
