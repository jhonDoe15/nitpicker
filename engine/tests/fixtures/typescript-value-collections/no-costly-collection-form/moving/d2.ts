export const f = (xs: X[], rows: Row[]) => xs.map((x) => rows.findLast((r) => r.id === x.id));
