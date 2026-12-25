export function run(xs: X[]) { let cur: X[] = []; const all: X[][] = []; xs.forEach((x) => { cur = [...cur, x]; all.push(cur); }); return all; }
