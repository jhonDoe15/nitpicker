const COLORS = ["red", "blue"];
export function f(series: Row[]) { return series.filter((s) => s.visible).map((s, i) => use(s, COLORS[i])); }
declare function use(...xs: unknown[]): void;