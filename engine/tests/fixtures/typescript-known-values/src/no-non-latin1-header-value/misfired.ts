declare const res: { setHeader(name: string, value: unknown): void };
export function f(username: number) { res.setHeader("x-path", username); }
