declare function run(): Promise<void>; declare function log(v: unknown): void;
export {};
type P = { error: unknown }; function f(p: P) { return !!!p.error; }
