type O = { n?: string }; export function f(o: O) { if (!o.n) { return 0; } return o.n.length; }
