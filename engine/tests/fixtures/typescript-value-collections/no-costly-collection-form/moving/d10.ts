export const f = (xs: X[], rows: Row[]) => xs.map((x) => rows.find((r) => r.parent == x.parent));
