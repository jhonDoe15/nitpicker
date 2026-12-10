type O = { n?: string }; export const s: O = { n: "" }; export function f(o: O) { if (!o.n) { return 0; } return o.n.length; }
