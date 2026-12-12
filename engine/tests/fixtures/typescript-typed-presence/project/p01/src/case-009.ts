type O = { a?: boolean; b?: boolean }; export function f(o: O) { if (!(o.a || o.b)) { return 0; } return 1; }
