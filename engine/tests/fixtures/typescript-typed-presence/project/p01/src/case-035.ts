type O = { n?: string }; export const seed: O = { n: "" }; export function f(o: O) { return o.n || "none"; }
