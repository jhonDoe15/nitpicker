export const f = (xs: X[], rows: Row[]) => xs.map((x) => rows.filter((r) => r.a === x.a && r.b === x.b));
