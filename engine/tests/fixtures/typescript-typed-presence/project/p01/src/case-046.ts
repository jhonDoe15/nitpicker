type O = { a?: { n?: string } }; export const s: O["a"] = { n: "" }; export function f(o: O) { return o.a?.n ? o.a.n.trim() : ""; }
