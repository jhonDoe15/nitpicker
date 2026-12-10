type O = { a?: boolean; b?: boolean }; export function f(o: O) { const r = o.a || o.b; return r; }
