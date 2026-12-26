export const f = (xs: X[], rows: Row[]) => xs.map((x) => rows.find((r) => Object.is(r.id, x.id)));
