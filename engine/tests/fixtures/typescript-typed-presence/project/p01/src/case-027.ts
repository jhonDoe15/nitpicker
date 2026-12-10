declare function show(s: string): void; export function f(cond: boolean) { let error: string | undefined = ""; if (cond) { error = "x"; } if (error) { show(error); } }
