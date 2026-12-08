const isTs = (p: string) => /\.tsx?$/u.test(p);
export function f(xs: Finding[]) { return xs.filter((x) => isTs(x.message)); }