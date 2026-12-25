export function run(xs: X[]) { let all: X[] = base(); for (const x of xs) { if (x.ok) { all = add(all, x); break; } } return all; } const add = (l: X[], x: X) => [...l, x];
