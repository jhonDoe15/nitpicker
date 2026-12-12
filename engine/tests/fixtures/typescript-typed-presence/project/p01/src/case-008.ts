type O = { a?: boolean }; export function f(o: O, y: boolean) { return o.a || y ? 1 : 2; }
