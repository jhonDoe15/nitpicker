export function run(xs: X[]) { let all: X[] = []; for (const x of xs) { if (x.start) all = []; all = add(all, x); } return all; } const add = (l: X[], x: X) => [...l, x];
