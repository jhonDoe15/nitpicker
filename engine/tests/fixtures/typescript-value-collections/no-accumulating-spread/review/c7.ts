export function run(xs: X[]) { let all: X[] = []; let i = 0; while (i < xs.length) { all = add(all, xs[i]); i += 1; } return all; } const add = (l: X[], x: X) => [...l, x];
